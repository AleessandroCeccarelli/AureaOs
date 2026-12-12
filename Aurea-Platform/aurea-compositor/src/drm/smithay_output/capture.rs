// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authorized one-shot screenshot integration for a physical Smithay output.

use aurea_desktop_api::{
    application::{
        AuthenticatedApplication, AuthorizedCaptureProvider, CaptureFrame, CaptureKind,
        CaptureRequest, CaptureTarget, CaptureTimestamp,
    },
    display::DisplayColorAdjustment,
};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Physical, Size},
};

use crate::{gles::capture_output::GlesCaptureOutput, render::RenderScene, renderer::RenderTarget};

use super::SmithayDrmOutput;

impl SmithayDrmOutput {
    /// Captures the already-composed desktop scene after checking the caller's
    /// current screen-capture grant.
    ///
    /// The caller must route a display capture request to the output identified
    /// by that request before invoking this method. Window and region requests
    /// are rejected here because they require a separate crop and ownership
    /// policy. Authorization is checked immediately before scene preparation;
    /// no permission result is cached by the output.
    ///
    /// Smithay's current pixel-pack mapping is synchronous and may block. This
    /// method is therefore for explicit screenshots only, never a frame-loop
    /// callback or continuous recording path. The returned frame is owned CPU
    /// memory and can be submitted to the matching session inbox by the caller.
    #[expect(
        dead_code,
        reason = "The authorized screenshot adapter is intentionally prepared for the capture router; routing and session-inbox publication are a separate integration boundary."
    )]
    #[allow(clippy::too_many_arguments)]
    pub fn capture_screenshot(
        &mut self,
        renderer: &mut GlesRenderer,
        capture_output: &mut GlesCaptureOutput,
        authorization: &AuthorizedCaptureProvider,
        caller: &AuthenticatedApplication,
        request: CaptureRequest,
        timestamp: CaptureTimestamp,
        scene: &RenderScene<'_>,
        scale: f64,
        output_origin: (i32, i32),
        target: &RenderTarget,
        color_adjustment: DisplayColorAdjustment,
    ) -> Result<CaptureFrame, String> {
        if request.kind() != CaptureKind::Screenshot {
            return Err(
                "Smithay output screenshot path accepts screenshot requests only".to_owned(),
            );
        }
        if !matches!(request.target(), CaptureTarget::Display(_)) {
            return Err(
                "Smithay output screenshot path requires a display capture target".to_owned(),
            );
        }
        if !request.includes_cursor() {
            return Err(
                "Smithay output screenshot path currently requires cursor inclusion".to_owned(),
            );
        }

        let grant = authorization
            .authorize_for(caller, request)
            .map_err(|error| format!("AureaOS screenshot authorization failed: {error}"))?;
        if !grant.allows_screen() {
            return Err("AureaOS screenshot permission was not granted".to_owned());
        }

        let (width, height) = self.compositor.current_mode().size();
        let output_size = (u32::from(width), u32::from(height));
        let (elements, _) = self.prepare_scene_elements(
            renderer,
            scene,
            scale,
            output_origin,
            target,
            output_size,
            color_adjustment,
        )?;

        let physical_size = Size::<i32, Physical>::from((i32::from(width), i32::from(height)));
        let clear_color = scene.desktop().surface().background_color();

        capture_output.capture_frame(
            renderer,
            &elements,
            physical_size,
            scale,
            clear_color.into(),
            timestamp,
        )
    }
}
