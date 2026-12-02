// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Asynchronous Xcursor decoding and renderer-local GLES cursor textures.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    thread,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                texture::{TextureBuffer, TextureRenderElement},
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{Logical, Size, Transform},
};

use crate::{
    desktop::DesktopTheme,
    input::xcursor_file::{XcursorFrame, decode_xcursor},
    render::{
        RenderScene,
        cursor::{
            DEFAULT_CURSOR_HEIGHT, DEFAULT_CURSOR_HOTSPOT, DEFAULT_CURSOR_WIDTH,
            default_cursor_snapshot,
        },
    },
    renderer::RenderTarget,
};

const MAX_CURSOR_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PENDING_DECODE_REQUESTS: usize = 4;
const MAX_CACHED_ASSETS: usize = 32;
const MAX_CACHED_BYTES: usize = 16 * 1024 * 1024;
const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
const CURSOR_DECODE_RETRY_DELAY: Duration = Duration::from_secs(2);
const CURSOR_QUEUE_RETRY_DELAY: Duration = Duration::from_millis(250);

struct CursorDecodeRequest {
    key: String,
    name: String,
    theme: DesktopTheme,
    requested_size: u32,
}

struct CursorDecodeResult {
    key: String,
    frames: Result<Vec<XcursorFrame>, String>,
}

struct GlesCursorFrame {
    buffer: TextureBuffer<GlesTexture>,
    width: u32,
    height: u32,
    hotspot_x: u32,
    hotspot_y: u32,
    delay_ms: u32,
}

struct GlesCursorAsset {
    frames: Vec<GlesCursorFrame>,
    byte_len: usize,
    animation_started_at: Instant,
    last_used_at: Instant,
}

impl GlesCursorAsset {
    fn frame_at(&self, now: Instant) -> &GlesCursorFrame {
        let elapsed = now
            .saturating_duration_since(self.animation_started_at)
            .as_millis() as u64;
        &self.frames[frame_index_for_delays(
            self.frames.iter().map(|frame| frame.delay_ms),
            self.frames.len(),
            elapsed,
        )]
    }
}

/// One cursor cache owned by exactly one GLES renderer/EGL context.
///
/// File reads and Xcursor parsing run on a bounded worker. GPU texture uploads
/// happen only on the renderer thread after decoded CPU frames are received.
pub struct GlesNativeCursorTexture {
    fallback: TextureBuffer<GlesTexture>,
    assets: HashMap<String, GlesCursorAsset>,
    pending_keys: HashSet<String>,
    retry_after: HashMap<String, Instant>,
    decode_tx: Option<SyncSender<CursorDecodeRequest>>,
    decode_rx: Receiver<CursorDecodeResult>,
    cached_bytes: usize,
    active_key: Option<String>,
}

impl GlesNativeCursorTexture {
    /// Uploads the built-in arrow immediately and starts the bounded decode worker.
    pub fn new(renderer: &mut GlesRenderer) -> Result<Self, String> {
        let fallback_snapshot = default_cursor_snapshot()
            .map_err(|error| format!("AureaOS fallback cursor rasterization failed: {error}"))?;
        let width = i32::try_from(fallback_snapshot.width())
            .map_err(|_| "Cursor width exceeds GLES texture limits")?;
        let height = i32::try_from(fallback_snapshot.height())
            .map_err(|_| "Cursor height exceeds GLES texture limits")?;
        let fallback = TextureBuffer::from_memory(
            renderer,
            fallback_snapshot.pixels(),
            Fourcc::Abgr8888,
            (width, height),
            false,
            1,
            Transform::Normal,
            None,
        )
        .map_err(|error| format!("GLES fallback cursor texture upload failed: {error}"))?;

        let (request_tx, request_rx) =
            mpsc::sync_channel::<CursorDecodeRequest>(MAX_PENDING_DECODE_REQUESTS);
        let (result_tx, result_rx) =
            mpsc::sync_channel::<CursorDecodeResult>(MAX_PENDING_DECODE_REQUESTS);
        let decode_tx = match thread::Builder::new()
            .name("aurea-gles-xcursor-decode".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let frames =
                        load_cursor_frames(&request.name, request.theme, request.requested_size)
                            .map_err(|error| error.to_string());
                    if result_tx
                        .send(CursorDecodeResult {
                            key: request.key,
                            frames,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }) {
            Ok(_worker) => Some(request_tx),
            Err(error) => {
                // Keep the already-uploaded fallback arrow visible, but make
                // the loss of themed cursor loading observable in diagnostics.
                tracing::warn!(%error, "AureaOS Xcursor decode worker unavailable; using built-in pointer");
                None
            }
        };

        Ok(Self {
            fallback,
            assets: HashMap::new(),
            pending_keys: HashSet::new(),
            retry_after: HashMap::new(),
            decode_tx,
            decode_rx: result_rx,
            cached_bytes: 0,
            active_key: None,
        })
    }

    /// Polls decoded assets, uploads completed CPU frames and renders the best
    /// available theme frame. The fallback remains visible while decoding.
    pub fn render_element(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        let Some(name) = scene.native_cursor_asset() else {
            // Do not keep scheduling frames for an animated named cursor after
            // the pointer switches to Hidden or to a client-provided surface.
            self.active_key = None;
            return None;
        };
        self.poll_decoded_frames(renderer);

        let requested_size = (32.0 * target.effective_scale()).round().clamp(16.0, 256.0) as u32;
        let key = cache_key(name, scene.context_menu_theme(), requested_size);
        self.active_key = Some(key.clone());
        self.request_asset(name, scene.context_menu_theme(), requested_size, &key);

        let now = Instant::now();
        if let Some(asset) = self.assets.get_mut(&key) {
            asset.last_used_at = now;
            let frame = asset.frame_at(now);
            let geometry = cursor_geometry(
                scene,
                target,
                frame.width,
                frame.height,
                (frame.hotspot_x, frame.hotspot_y),
            )?;
            return Some(TextureRenderElement::from_texture_buffer(
                geometry.0,
                &frame.buffer,
                None,
                None,
                Some(geometry.1),
                Kind::Cursor,
            ));
        }

        let geometry = cursor_geometry(
            scene,
            target,
            DEFAULT_CURSOR_WIDTH,
            DEFAULT_CURSOR_HEIGHT,
            (
                (DEFAULT_CURSOR_HOTSPOT.0 as f64 * target.effective_scale()).round() as u32,
                (DEFAULT_CURSOR_HOTSPOT.1 as f64 * target.effective_scale()).round() as u32,
            ),
        )?;
        Some(TextureRenderElement::from_texture_buffer(
            geometry.0,
            &self.fallback,
            None,
            None,
            Some(geometry.1),
            Kind::Cursor,
        ))
    }

    /// Keeps the event loop polling while a themed cursor is decoding or animating.
    pub fn has_pending_render_work(&self) -> bool {
        let now = Instant::now();
        let active_retry_pending = self
            .active_key
            .as_ref()
            .and_then(|key| self.retry_after.get(key))
            .is_some_and(|retry_at| now >= *retry_at);
        !self.pending_keys.is_empty()
            || active_retry_pending
            || self
                .active_key
                .as_ref()
                .and_then(|key| self.assets.get(key))
                .is_some_and(|asset| asset.frames.len() > 1)
    }

    fn request_asset(&mut self, name: &str, theme: DesktopTheme, requested_size: u32, key: &str) {
        if self.assets.contains_key(key) || self.pending_keys.contains(key) {
            return;
        }
        if self.retry_after.get(key).is_some_and(|retry| Instant::now() < *retry) {
            return;
        }
        self.retry_after.remove(key);
        let Some(sender) = &self.decode_tx else {
            return;
        };
        let request = CursorDecodeRequest {
            key: key.to_owned(),
            name: name.to_owned(),
            theme,
            requested_size,
        };
        match sender.try_send(request) {
            Ok(()) => {
                self.pending_keys.insert(key.to_owned());
            }
            Err(TrySendError::Full(_)) => {
                // A busy bounded worker is temporary backpressure, not a
                // permanent decode failure. Schedule a modest retry so an
                // otherwise idle desktop does not leave the cursor on fallback.
                self.retry_after.insert(
                    key.to_owned(),
                    Instant::now() + CURSOR_QUEUE_RETRY_DELAY,
                );
            }
            Err(TrySendError::Disconnected(_)) => {
                self.pending_keys.remove(key);
                self.decode_tx = None;
                tracing::warn!(
                    "AureaOS Xcursor decode worker disconnected while queuing a request"
                );
            }
        }
    }

    fn poll_decoded_frames(&mut self, renderer: &mut GlesRenderer) {
        loop {
            let result = match self.decode_rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // A worker panic or unexpected exit disconnects the result
                    // channel. Retaining pending keys would keep the event loop
                    // polling forever even though no decode can ever complete.
                    // The built-in GLES arrow remains available as a safe fallback.
                    self.pending_keys.clear();
                    self.decode_tx = None;
                    tracing::warn!(
                        "AureaOS Xcursor decode worker stopped; retaining built-in pointer"
                    );
                    break;
                }
            };
            self.pending_keys.remove(&result.key);
            // A missing or malformed theme asset should not be reopened and
            // reparsed on every frame. Retry after a short cooldown so a theme
            // installation or transient filesystem issue can recover naturally.
            let retry_key = result.key.clone();
            // The worker has already selected the raster nearest to this
            // request's output scale. Preserve that choice for HiDPI displays.
            let Ok(mut metadata) = result.frames else {
                self.retry_after.insert(
                    retry_key,
                    Instant::now() + CURSOR_DECODE_RETRY_DELAY,
                );
                continue;
            };
            let byte_len = metadata
                .iter()
                .try_fold(0usize, |total, frame| total.checked_add(frame.rgba8.len()));
            let Some(mut byte_len) = byte_len else {
                self.retry_after.insert(
                    retry_key,
                    Instant::now() + CURSOR_DECODE_RETRY_DELAY,
                );
                continue;
            };
            if byte_len > MAX_ASSET_BYTES {
                metadata.truncate(1);
                byte_len = metadata.first().map_or(0, |frame| frame.rgba8.len());
            }
            if metadata.is_empty() || byte_len > MAX_CACHED_BYTES {
                self.retry_after.insert(
                    retry_key,
                    Instant::now() + CURSOR_DECODE_RETRY_DELAY,
                );
                continue;
            }

            let mut frames = Vec::with_capacity(metadata.len());
            let mut upload_failed = false;
            for frame in metadata {
                let Ok(width) = i32::try_from(frame.width) else {
                    upload_failed = true;
                    break;
                };
                let Ok(height) = i32::try_from(frame.height) else {
                    upload_failed = true;
                    break;
                };
                let buffer = TextureBuffer::from_memory(
                    renderer,
                    &frame.rgba8,
                    Fourcc::Abgr8888,
                    (width, height),
                    false,
                    1,
                    Transform::Normal,
                    None,
                );
                let Ok(buffer) = buffer else {
                    upload_failed = true;
                    break;
                };
                frames.push(GlesCursorFrame {
                    buffer,
                    width: frame.width,
                    height: frame.height,
                    hotspot_x: frame.hotspot_x,
                    hotspot_y: frame.hotspot_y,
                    delay_ms: frame.delay_ms,
                });
            }
            if upload_failed || frames.is_empty() {
                self.retry_after.insert(
                    retry_key,
                    Instant::now() + CURSOR_DECODE_RETRY_DELAY,
                );
                continue;
            }

            // Evict the least recently used inactive assets until both cache
            // limits can accommodate the new texture set. HashMap iteration
            // order is arbitrary and must never be treated as recency.
            while self.assets.len() >= MAX_CACHED_ASSETS
                || self.cached_bytes.saturating_add(byte_len) > MAX_CACHED_BYTES
            {
                let eviction_key = self
                    .assets
                    .iter()
                    .filter(|(key, _)| {
                        key.as_str() != result.key
                            && self.active_key.as_deref() != Some(key.as_str())
                    })
                    .min_by_key(|(_, asset)| asset.last_used_at)
                    .map(|(key, _)| key.clone());
                let Some(eviction_key) = eviction_key else {
                    break;
                };
                if let Some(evicted) = self.assets.remove(&eviction_key) {
                    self.cached_bytes = self.cached_bytes.saturating_sub(evicted.byte_len);
                }
            }
            if self.assets.len() >= MAX_CACHED_ASSETS
                || self.cached_bytes.saturating_add(byte_len) > MAX_CACHED_BYTES
            {
                self.retry_after.insert(
                    retry_key,
                    Instant::now() + CURSOR_DECODE_RETRY_DELAY,
                );
                continue;
            }
            self.retry_after.remove(&retry_key);
            let now = Instant::now();
            self.cached_bytes = self.cached_bytes.saturating_add(byte_len);
            self.assets.insert(
                result.key,
                GlesCursorAsset {
                    frames,
                    byte_len,
                    animation_started_at: now,
                    last_used_at: now,
                },
            );
        }
    }
}

fn cache_key(name: &str, theme: DesktopTheme, requested_size: u32) -> String {
    let theme_name = match theme {
        DesktopTheme::Light => "AureaOS-Light",
        DesktopTheme::Dark => "AureaOS-Dark",
    };
    format!("{theme_name}/{name}/{requested_size}")
}

fn validate_cursor_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || Path::new(name)
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("cursor name is not a safe Xcursor filename".to_owned());
    }
    Ok(())
}

fn read_bounded_cursor_file(reader: impl Read, max_bytes: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("unable to read Xcursor asset: {error}"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "Xcursor asset exceeds the {} byte limit",
            max_bytes
        ));
    }
    Ok(bytes)
}

fn load_cursor_frames(
    name: &str,
    theme: DesktopTheme,
    requested_size: u32,
) -> Result<Vec<XcursorFrame>, String> {
    validate_cursor_name(name)?;
    let root = std::env::var_os("AUREA_CURSOR_THEME_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/icons"));
    let theme_name = match theme {
        DesktopTheme::Light => "AureaOS-Light",
        DesktopTheme::Dark => "AureaOS-Dark",
    };
    let canonical_root =
        fs::canonicalize(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let candidate = canonical_root.join(theme_name).join("cursors").join(name);
    let path = fs::canonicalize(&candidate)
        .map_err(|error| format!("{}: {error}", candidate.display()))?;
    if !path.starts_with(&canonical_root) {
        return Err(format!(
            "{} resolves outside the cursor theme root",
            candidate.display()
        ));
    }
    let metadata = fs::metadata(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !metadata.is_file() || metadata.len() > MAX_CURSOR_FILE_BYTES {
        return Err(format!(
            "{} is not a regular Xcursor file within the 16 MiB limit",
            path.display()
        ));
    }
    let file = fs::File::open(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let bytes = read_bounded_cursor_file(file, MAX_CURSOR_FILE_BYTES)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let frames = decode_xcursor(&bytes).map_err(|error| error.to_string())?;
    let selected_size = frames
        .iter()
        .map(|frame| frame.width.max(frame.height))
        .min_by_key(|size| size.abs_diff(requested_size))
        .ok_or_else(|| "Xcursor file contains no usable frames".to_owned())?;
    Ok(frames
        .into_iter()
        .filter(|frame| frame.width.max(frame.height) == selected_size)
        .collect())
}

fn frame_index_for_delays(
    delays_ms: impl Iterator<Item = u32> + Clone,
    frame_count: usize,
    elapsed_ms: u64,
) -> usize {
    if frame_count <= 1 {
        return 0;
    }
    let total_ms = delays_ms
        .clone()
        .map(|delay| u64::from(delay.max(1)))
        .sum::<u64>()
        .max(1);
    let mut position_ms = elapsed_ms % total_ms;
    for (index, delay) in delays_ms.enumerate() {
        let duration = u64::from(delay.max(1));
        if position_ms < duration {
            return index;
        }
        position_ms -= duration;
    }
    0
}

/// Resolves pointer anchoring, user scale and output scale without GPU access.
fn cursor_geometry(
    scene: &RenderScene<'_>,
    target: &RenderTarget,
    frame_width: u32,
    frame_height: u32,
    hotspot: (u32, u32),
) -> Option<((f64, f64), Size<i32, Logical>)> {
    let pointer = scene.native_cursor_pointer_location()?;
    let output_scale = target.effective_scale();
    if !output_scale.is_finite() || output_scale <= 0.0 {
        return None;
    }
    let cursor_scale = scene.native_cursor_scale();
    if !cursor_scale.is_finite() || cursor_scale <= 0.0 {
        return None;
    }

    let origin = target.logical_origin();
    // Xcursor hotspots are stored in the selected raster's pixel space.
    // Convert them back to logical units before applying the user's cursor scale.
    let logical_x = pointer.x - (hotspot.0 as f64 / output_scale) * cursor_scale;
    let logical_y = pointer.y - (hotspot.1 as f64 / output_scale) * cursor_scale;
    // Smithay's TextureRenderElement takes both location and size in
    // output-local logical coordinates. Output scaling is applied later by
    // the renderer, so do not pre-scale the location or raster dimensions.
    let location = (
        logical_x - f64::from(origin.0),
        logical_y - f64::from(origin.1),
    );
    let size: Size<i32, Logical> = (
        (f64::from(frame_width) / output_scale * cursor_scale).round() as i32,
        (f64::from(frame_height) / output_scale * cursor_scale).round() as i32,
    )
        .into();

    if !location.0.is_finite() || !location.1.is_finite() || size.w <= 0 || size.h <= 0 {
        return None;
    }
    Some((location, size))
}

#[cfg(test)]
mod tests {
    use super::{cache_key, cursor_geometry, frame_index_for_delays};
    use crate::{
        desktop::DesktopTheme,
        output::{DisplayOutput, OutputMode},
        render::RenderScene,
        renderer::RenderTarget,
        window_manager::WindowManager,
    };
    use smithay::{
        input::pointer::CursorImageStatus,
        utils::{Logical, Point},
    };

    fn scene(windows: &WindowManager) -> RenderScene<'_> {
        RenderScene::from_window_manager(windows).with_cursor(
            &CursorImageStatus::default_named(),
            Some(Point::<f64, Logical>::from((100.0, 80.0))),
            1.0,
        )
    }

    fn target(scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, (0, 0)).unwrap()
    }

    #[test]
    fn cursor_names_cannot_escape_the_selected_theme_directory() {
        assert!(super::validate_cursor_name("left_ptr_watch").is_ok());
        assert!(super::validate_cursor_name("not-allowed").is_ok());
        assert!(super::validate_cursor_name("../outside").is_err());
        assert!(super::validate_cursor_name("nested/cursor").is_err());
        assert!(super::validate_cursor_name("").is_err());
        assert!(super::validate_cursor_name(&"a".repeat(129)).is_err());
    }

    #[test]
    fn cursor_file_reader_rejects_payloads_over_its_limit() {
        let oversized = std::io::Cursor::new(vec![0_u8; 9]);
        assert!(super::read_bounded_cursor_file(oversized, 8).is_err());

        let exact = std::io::Cursor::new(vec![0_u8; 8]);
        assert_eq!(super::read_bounded_cursor_file(exact, 8).unwrap().len(), 8);
    }

    #[test]
    fn cursor_animation_uses_xcursor_delays_and_wraps() {
        let delays = [100, 200, 300];
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 0),
            0
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 99),
            0
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 100),
            1
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 299),
            1
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 300),
            2
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 599),
            2
        );
        assert_eq!(
            frame_index_for_delays(delays.iter().copied(), delays.len(), 600),
            0
        );
    }

    #[test]
    fn cursor_theme_and_raster_size_are_part_of_the_cache_key() {
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("default", DesktopTheme::Dark, 32)
        );
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("default", DesktopTheme::Light, 64)
        );
        assert_ne!(
            cache_key("default", DesktopTheme::Light, 32),
            cache_key("pointer", DesktopTheme::Light, 32)
        );
    }

    #[test]
    fn themed_cursor_uses_its_xcursor_hotspot() {
        let windows = WindowManager::new();
        let scene = scene(&windows);
        let (location, size) = cursor_geometry(&scene, &target(1), 64, 48, (12, 7)).unwrap();

        assert_eq!(location, (88.0, 73.0));
        assert_eq!((size.w, size.h), (64, 48));
    }

    #[test]
    fn hidpi_cursor_hotspot_is_converted_back_to_logical_coordinates() {
        let windows = WindowManager::new();
        let scene = scene(&windows);
        let (location, _) = cursor_geometry(&scene, &target(2), 64, 64, (20, 12)).unwrap();

        assert_eq!(location, (90.0, 74.0));
    }
}
