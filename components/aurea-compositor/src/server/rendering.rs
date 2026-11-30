// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches requested output frames to the DRM/Vulkan scanout backend.

use std::{
    io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static RENDERED_OUTPUT_FRAMES: AtomicU64 = AtomicU64::new(0);

use crate::{
    drm::smithay_output::SmithayDrmOutput,
    drm::{
        cpu_scanout_renderer::VulkanCpuOutputBackend, scanout_renderer::VulkanOutputScanoutBackend,
    },
    presentation_selector::{
        NoCompatiblePresentationPath, PresentationBackendSupport, PresentationPath,
        PresentationSelector,
    },
    renderer::RenderTarget,
    server::state::WaylandState,
};

/// Adapts one Smithay GLES presenter to AureaOS's backend-independent renderer contract.
struct SmithayGlesOutputBackend<'a> {
    presenter: &'a mut SmithayDrmOutput,
    renderer: &'a mut smithay::backend::renderer::gles::GlesRenderer,
}

impl crate::renderer::RenderBackend for SmithayGlesOutputBackend<'_> {
    type Error = io::Error;

    fn render_frame(
        &mut self,
        target: &RenderTarget,
        scene: &crate::render::RenderScene<'_>,
    ) -> Result<(), Self::Error> {
        self.presenter
            .ensure_mode(target.width(), target.height(), target.refresh_millihz())
            .map_err(io::Error::other)?;
        match self.presenter.render_wayland_surfaces(
            self.renderer,
            scene,
            target.effective_scale(),
            target.logical_origin(),
        ) {
            Ok(_) => Ok(()),
            Err(error) => {
                // A rendering/fence/submission failure before queue_frame
                // acceptance must not leave the logical output on a staged mode.
                let rollback = self.presenter.abort_staged_mode();
                match rollback {
                    Ok(()) => Err(io::Error::other(error)),
                    Err(rollback_error) => Err(io::Error::other(format!(
                        "{error}; previous output mode could not be restored: {rollback_error}"
                    ))),
                }
            }
        }
    }
}

pub(super) fn render_pending_outputs(state: &mut WaylandState) -> io::Result<()> {
    // Smithay presenters are rendered through the same immutable scene and
    // output-target contract as every AureaOS backend. Their swapchain and KMS
    // submission remain entirely owned by Smithay.
    let smithay_pending = state
        .smithay_outputs
        .iter()
        .filter_map(|(output_id, _)| {
            state
                .compositor
                .has_pending_output_frame(*output_id)
                .then_some(*output_id)
        })
        .collect::<Vec<_>>();

    for output_id in smithay_pending {
        let node = smithay::backend::drm::DrmNode::from_dev_id((output_id >> 32) as u64)
            .map_err(io::Error::other)?;
        let (compositor, presenters, renderers) = (
            &mut state.compositor,
            &mut state.smithay_outputs,
            &mut state.gles_backends,
        );
        let presenter = presenters.get_mut(output_id).ok_or_else(|| {
            io::Error::other(format!(
                "Smithay presenter disappeared for output {output_id}"
            ))
        })?;
        // A new mode or frame must never replace buffers still owned by KMS.
        // Wait for the matching CRTC VBlank before advancing this output.
        if presenter.has_pending_frame() {
            continue;
        }
        let renderer = renderers.get_mut(&node).ok_or_else(|| {
            io::Error::other(format!(
                "GLES2/EGL renderer disappeared for output {output_id}"
            ))
        })?;
        let mut backend = SmithayGlesOutputBackend {
            presenter,
            renderer: renderer.renderer(),
        };
        compositor
            .render_output(&mut backend, output_id)
            .map_err(|error| {
                io::Error::other(format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}"
                ))
            })?;
    }

    let WaylandState {
        compositor,
        drm_devices,
        drm_surfaces,
        gbm_devices,
        vulkan_backends,
        gpu_manager,
        drm_device_registry,
        display_color,
        ..
    } = state;

    let mut pending_outputs = Vec::new();
    for (node, surfaces) in drm_surfaces.iter() {
        for (output_id, _) in surfaces.iter() {
            if compositor.has_pending_output_frame(*output_id) {
                pending_outputs.push((*node, *output_id));
            }
        }
    }

    for (presentation_node, output_id) in pending_outputs {
        let Some(device) = drm_devices.get(presentation_node) else {
            return Err(io::Error::other(format!(
                "AureaOS: DRM device {presentation_node} disappeared while output {output_id} had a pending frame"
            )));
        };
        let render_path: PathBuf = gpu_manager
            .selected_render_device_for_output_if(device.device_path(), |candidate| {
                drm_device_registry
                    .node_for_path(candidate.path())
                    .map(|node| vulkan_backends.contains_key(&node))
                    .unwrap_or(false)
            })
            .map(|selected| selected.path().to_path_buf())
            .ok_or_else(|| {
                io::Error::other(format!(
                    "AureaOS: no available GPU has an initialized Vulkan renderer for output {output_id}"
                ))
            })?;
        let rendering_node = drm_device_registry
            .node_for_path(&render_path)
            .ok_or_else(|| {
                io::Error::other(format!(
                    "AureaOS: selected rendering GPU {} has no registered DRM identity",
                    render_path.display()
                ))
            })?;

        // Both current presentation backends require atomic KMS. Check this
        // before routing so legacy surfaces are rejected during capability
        // selection, rather than failing after a frame has been requested.
        let supports_atomic_kms = drm_surfaces
            .get(&presentation_node)
            .and_then(|manager| manager.get(output_id))
            .map(|output| !output.surface().is_legacy())
            .unwrap_or(false);

        // Direct Vulkan scanout additionally requires the same DRM device and
        // the full DMA-BUF/foreign-ownership capability set. The compatibility
        // route composes on the render GPU and uploads host-readback pixels via GBM/KMS.
        let support = [PresentationBackendSupport {
            rendering_gpu: rendering_node,
            presentation_gpu: presentation_node,
            direct_vulkan: supports_atomic_kms
                && drm_surfaces
                    .get(&presentation_node)
                    .and_then(|manager| manager.get(output_id))
                    .map(|output| !output.direct_scanout_disabled())
                    .unwrap_or(false)
                && rendering_node == presentation_node
                && vulkan_backends
                    .get(&rendering_node)
                    .map(|backend| backend.supports_direct_presentation())
                    .unwrap_or(false),
            // The compatibility backend requires atomic KMS, GBM on the
            // presentation GPU, and Vulkan on the selected rendering GPU.
            compatibility: supports_atomic_kms
                && gbm_devices.contains(presentation_node)
                && vulkan_backends.contains_key(&rendering_node),
        }];
        let selected_path = PresentationSelector::select(
            &rendering_node,
            &presentation_node,
            &support,
        )
        .map_err(|NoCompatiblePresentationPath| {
            io::Error::other(format!(
                "AureaOS: no presentation backend supports rendering GPU {rendering_node} and output GPU {presentation_node} for output {output_id}"
            ))
        })?;

        if !gbm_devices.contains(presentation_node) {
            return Err(io::Error::other(format!(
                "AureaOS: GBM is unavailable for DRM device {presentation_node} while output {output_id} had a pending frame"
            )));
        }
        let Some(vulkan) = vulkan_backends.get(&rendering_node) else {
            return Err(io::Error::other(format!(
                "AureaOS: Vulkan rendering backend is unavailable for {rendering_node}"
            )));
        };
        let Some(surface_manager) = drm_surfaces.get_mut(&presentation_node) else {
            return Err(io::Error::other(format!(
                "AureaOS: DRM surface manager disappeared for output {output_id}"
            )));
        };
        let Some(output) = surface_manager.get_mut(output_id) else {
            return Err(io::Error::other(format!(
                "AureaOS: DRM surface disappeared for output {output_id}"
            )));
        };

        // Resolve the logical request against the retained native timings before
        // allocating the frame. The scanout renderer below allocates its Vulkan
        // image/GBM framebuffer from RenderTarget dimensions, then TEST_ONLY and
        // commit apply the staged KMS mode together with that matching framebuffer.
        let requested_mode = output
            .staged_output_mode()
            .or_else(|| {
                compositor
                    .output_manager()
                    .registry()
                    .get(output_id)
                    .map(|logical| logical.current_mode())
            })
            .ok_or_else(|| {
                io::Error::other(format!(
                    "AureaOS: logical output {output_id} disappeared before modeset"
                ))
            })?;
        output
            .stage_native_mode(requested_mode)
            .map_err(io::Error::other)?;

        let path_name = if matches!(&selected_path, PresentationPath::DirectVulkan) {
            "direct-vulkan"
        } else {
            "cpu-compatibility"
        };
        eprintln!(
            "AureaOS render: pending output={} render_gpu={} presentation_gpu={} path={}",
            output_id, rendering_node, presentation_node, path_name
        );

        match selected_path {
            PresentationPath::DirectVulkan => {
                if output.presentation().pending().is_some() {
                    continue;
                }
                let warmth_percent = display_color.adjustment().warmth_percent();
                let mut display_color_manager = vulkan
                    .display_color_manager()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut surface_pipeline_cache = vulkan
                    .surface_pipeline_cache()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut backend = VulkanOutputScanoutBackend::new(
                    device,
                    gbm_devices,
                    output,
                    vulkan,
                    &mut display_color_manager,
                    &mut surface_pipeline_cache,
                    warmth_percent,
                );
                let direct_result = compositor.render_output(&mut backend, output_id);
                drop(backend);

                if let Err(error) = direct_result {
                    // Device-loss state belongs to the Vulkan backend error; the
                    // compositor wrapper also represents lifecycle and routing failures.
                    if matches!(
                        &error,
                        crate::compositor::CompositorRenderError::Backend(backend_error)
                            if backend_error.is_device_lost()
                    ) {
                        return Err(io::Error::other(format!(
                            "AureaOS: Vulkan device was lost while rendering output {output_id}; refusing cleanup and CPU fallback because GPU completion is uncertain: {error}"
                        )));
                    }
                    if output.presentation().pending().is_some() {
                        return Err(io::Error::other(format!(
                            "AureaOS: direct Vulkan presentation for output {output_id} failed after KMS submission; refusing an unsafe CPU retry: {error}"
                        )));
                    }
                    output.disable_direct_scanout();
                    // Extension support alone does not guarantee that this
                    // connector accepts a Vulkan scanout format/modifier.
                    // Retry through host readback + GBM upload instead of
                    // terminating the entire Wayland session.
                    eprintln!(
                        "AureaOS: direct Vulkan presentation failed for output {output_id}: {error}; retrying with CPU-upload compatibility"
                    );
                    compositor
                        .request_output_frame(output_id)
                        .map_err(io::Error::other)?;

                    if output.cpu_presentation_pending() {
                        continue;
                    }

                    let mut compatibility_backend = VulkanCpuOutputBackend::new(
                        device,
                        gbm_devices,
                        output,
                        vulkan,
                        &mut surface_pipeline_cache,
                        &mut display_color_manager,
                        warmth_percent,
                    );
                    if let Err(error) =
                        compositor.render_output(&mut compatibility_backend, output_id)
                    {
                        if output.presentation().pending().is_none()
                            && !output.cpu_presentation_pending()
                        {
                            output.abort_staged_mode().map_err(io::Error::other)?;
                        }
                        return Err(io::Error::other(format!(
                            "AureaOS: direct Vulkan and CPU compatibility presentation both failed for output {output_id}: {error}"
                        )));
                    }
                }
            }
            PresentationPath::Compatibility => {
                // Keep the compositor's frame pending until the CPU-upload
                // framebuffer is released by its KMS page-flip event.
                if output.cpu_presentation_pending() {
                    continue;
                }
                let warmth_percent = display_color.adjustment().warmth_percent();
                let mut display_color_manager = vulkan
                    .display_color_manager()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut surface_pipeline_cache = vulkan
                    .surface_pipeline_cache()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut backend = VulkanCpuOutputBackend::new(
                    device,
                    gbm_devices,
                    output,
                    vulkan,
                    &mut surface_pipeline_cache,
                    &mut display_color_manager,
                    warmth_percent,
                );
                if let Err(error) = compositor.render_output(&mut backend, output_id) {
                    if output.presentation().pending().is_none()
                        && !output.cpu_presentation_pending()
                    {
                        output.abort_staged_mode().map_err(io::Error::other)?;
                    }
                    return Err(io::Error::other(format!(
                        "AureaOS: CPU compatibility output {output_id} failed: {error}"
                    )));
                }
            }
        }

        let frame_count = RENDERED_OUTPUT_FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
        if frame_count <= 4 || frame_count % 120 == 0 {
            eprintln!(
                "AureaOS render: render_output completed count={} output={} path={}",
                frame_count, output_id, path_name
            );
        }
    }

    Ok(())
}
