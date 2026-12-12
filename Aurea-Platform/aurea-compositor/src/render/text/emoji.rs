// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Color-glyph bitmap compositing for the compositor text pipeline.
//!
//! FreeType exposes embedded color glyphs as premultiplied BGRA bitmaps.
//! This module owns format conversion and clipping so the future FreeType
//! adapter does not leak bitmap details into ordinary text shaping.
//!
//! #ColoriVeri: un'emoji non è una lettera da dipingere di grigio.

/// Composites a premultiplied BGRA bitmap into a premultiplied RGBA canvas.
///
/// pitch is the signed byte distance between source rows. A negative pitch
/// means the source rows are stored bottom-up. left and top locate the first
/// visual source pixel on the destination canvas.
///
/// The function rejects malformed source layouts before touching the canvas.
#[expect(
    clippy::too_many_arguments,
    reason = "The bitmap compositor exposes source stride, dimensions and destination coordinates independently for exact clipping and validation without intermediate allocations."
)]
pub(super) fn blend_bgra_bitmap(
    destination: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    source: &[u8],
    source_width: usize,
    source_height: usize,
    pitch: isize,
    left: i32,
    top: i32,
) -> Result<(), String> {
    let canvas_len = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Emoji canvas dimensions overflow".to_owned())?;
    if canvas_width == 0
        || canvas_height == 0
        || canvas_width > i32::MAX as usize
        || canvas_height > i32::MAX as usize
        || destination.len() != canvas_len
    {
        return Err("Emoji canvas has invalid RGBA dimensions".to_owned());
    }
    if source_width == 0 || source_height == 0 {
        return Ok(());
    }

    let row_bytes = source_width
        .checked_mul(4)
        .ok_or_else(|| "Emoji bitmap row size overflow".to_owned())?;
    let stride = pitch
        .checked_abs()
        .ok_or_else(|| "Emoji bitmap pitch is invalid".to_owned())? as usize;
    if stride < row_bytes {
        return Err("Emoji bitmap pitch is smaller than its pixel row".to_owned());
    }
    let required_len = stride
        .checked_mul(source_height)
        .ok_or_else(|| "Emoji bitmap dimensions overflow".to_owned())?;
    if source.len() < required_len {
        return Err("Emoji bitmap buffer is truncated".to_owned());
    }

    for source_y in 0..source_height {
        let visual_y = if pitch < 0 {
            source_height - 1 - source_y
        } else {
            source_y
        };
        let target_y = top.saturating_add(visual_y as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        let source_row = source_y * stride;
        for source_x in 0..source_width {
            let target_x = left.saturating_add(source_x as i32);
            if !(0..canvas_width as i32).contains(&target_x) {
                continue;
            }

            let source_offset = source_row + source_x * 4;
            let blue = u16::from(source[source_offset]);
            let green = u16::from(source[source_offset + 1]);
            let red = u16::from(source[source_offset + 2]);
            let alpha = u16::from(source[source_offset + 3]);
            if alpha == 0 {
                continue;
            }

            let destination_offset = (target_y as usize * canvas_width + target_x as usize) * 4;
            let inverse_alpha = 255 - alpha;
            for (channel, source_channel) in [(0, red), (1, green), (2, blue)] {
                let destination_channel = u16::from(destination[destination_offset + channel]);
                destination[destination_offset + channel] =
                    (source_channel + destination_channel * inverse_alpha / 255).min(255) as u8;
            }
            let destination_alpha = u16::from(destination[destination_offset + 3]);
            destination[destination_offset + 3] =
                (alpha + destination_alpha * inverse_alpha / 255).min(255) as u8;
        }
    }

    Ok(())
}

use std::num::NonZeroU32;
use std::time::Duration;

/// Playback clock for a decoded animated media.
///
/// A loop count of zero means infinite playback, matching animated WebP.
/// Frame pixels and disposal/blend operations remain the decoder's concern;
/// this type only selects which fully composed frame is visible at a time.
pub(super) struct AnimationTimeline {
    frame_durations: Vec<Duration>,
    loop_duration_nanos: u128,
    total_loops: Option<NonZeroU32>,
}

impl AnimationTimeline {
    /// Builds a timeline from decoded frame delays and a total loop count.
    ///
    /// Very short or zero delays are clamped to 10 ms to avoid a busy frame
    /// scheduler when an asset contains malformed or impractically short
    /// timing values. A loop count of zero means repeat forever.
    pub(super) fn new(
        frame_durations: impl IntoIterator<Item = Duration>,
        loop_count: u32,
    ) -> Result<Self, String> {
        const MIN_FRAME_DELAY: Duration = Duration::from_millis(10);

        let frame_durations = frame_durations
            .into_iter()
            .map(|duration| duration.max(MIN_FRAME_DELAY))
            .collect::<Vec<_>>();
        if frame_durations.is_empty() {
            return Err("Animated media has no frames".to_owned());
        }

        let loop_duration_nanos = frame_durations.iter().fold(0_u128, |total, duration| {
            total.saturating_add(duration.as_nanos())
        });
        if loop_duration_nanos == 0 {
            return Err("Animated media has an invalid timeline".to_owned());
        }

        Ok(Self {
            frame_durations,
            loop_duration_nanos,
            total_loops: NonZeroU32::new(loop_count),
        })
    }

    /// Returns the frame visible after the supplied playback time.
    ///
    /// Once a finite animation completes, its final frame remains visible.
    /// The caller owns scheduling and should request another redraw at the
    /// next frame boundary; this clock deliberately creates no timer/thread.
    pub(super) fn frame_at(&self, elapsed: Duration) -> usize {
        let elapsed_nanos = elapsed.as_nanos();
        if let Some(total_loops) = self.total_loops {
            let total_duration = self
                .loop_duration_nanos
                .saturating_mul(u128::from(total_loops.get()));
            if elapsed_nanos >= total_duration {
                return self.frame_durations.len() - 1;
            }
        }

        let position = elapsed_nanos % self.loop_duration_nanos;
        let mut frame_end = 0_u128;
        for (index, duration) in self.frame_durations.iter().enumerate() {
            frame_end = frame_end.saturating_add(duration.as_nanos());
            if position < frame_end {
                return index;
            }
        }

        self.frame_durations.len() - 1
    }

    pub(super) fn next_frame_delay(&self, elapsed: Duration) -> Option<Duration> {
        if let Some(total_loops) = self.total_loops {
            let total_duration = self
                .loop_duration_nanos
                .saturating_mul(u128::from(total_loops.get()));
            if elapsed.as_nanos() >= total_duration {
                return None;
            }
        }

        let current = self.frame_at(elapsed);
        let frame_start = self.frame_durations[..current]
            .iter()
            .fold(0_u128, |total, duration| {
                total.saturating_add(duration.as_nanos())
            });
        let within_frame = elapsed.as_nanos() % self.loop_duration_nanos;
        let remaining = frame_start
            .saturating_add(self.frame_durations[current].as_nanos())
            .saturating_sub(within_frame);
        Some(Duration::from_nanos(
            remaining.min(u128::from(u64::MAX)) as u64
        ))
    }
}

/// Animated color emoji owned by the text renderer.
///
/// The media service performs decoding on its worker; this adapter keeps the
/// resulting frames and exposes only the frame selected by the playback clock.
pub(super) struct AnimatedMedia {
    animation: aurea_media::DecodedAnimation,
    timeline: AnimationTimeline,
}

impl AnimatedMedia {
    pub(super) fn from_decoded(animation: aurea_media::DecodedAnimation) -> Result<Self, String> {
        let loop_count = animation.total_plays().map_or(0, |count| count.get());
        let timeline = AnimationTimeline::new(
            animation.frames().iter().map(|frame| frame.delay()),
            loop_count,
        )?;
        Ok(Self {
            animation,
            timeline,
        })
    }

    /// Current fully composed frame, without copying its pixel buffer.
    pub(super) fn frame_at(&self, elapsed: Duration) -> &aurea_media::DecodedFrame {
        let index = self.timeline.frame_at(elapsed);
        &self.animation.frames()[index]
    }

    /// Delay until the next frame boundary; None means playback is complete.
    pub(super) fn next_frame_delay(&self, elapsed: Duration) -> Option<Duration> {
        self.timeline.next_frame_delay(elapsed)
    }
}

/// Draws a FreeType color-glyph bitmap using its baseline-relative bearings.
///
/// FreeType's bitmap_top is the distance from the baseline to the top edge;
/// bitmap_left is the horizontal bearing. The bitmap remains premultiplied
/// BGRA until the compositor's shared blending routine converts it to RGBA.
#[expect(
    clippy::too_many_arguments,
    reason = "FreeType bitmap bearings and baseline coordinates remain separate to preserve their distinct coordinate semantics."
)]
pub(super) fn draw_color_glyph(
    destination: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    source: &[u8],
    source_width: usize,
    source_height: usize,
    pitch: isize,
    bitmap_left: i32,
    bitmap_top: i32,
    baseline_x: i32,
    baseline_y: i32,
) -> Result<(), String> {
    let left = baseline_x.saturating_add(bitmap_left);
    let top = baseline_y.saturating_sub(bitmap_top);
    blend_bgra_bitmap(
        destination,
        canvas_width,
        canvas_height,
        source,
        source_width,
        source_height,
        pitch,
        left,
        top,
    )
}

/// Composites a straight-alpha RGBA animation frame into the premultiplied
/// compositor canvas. Decoded media frames are not FreeType BGRA bitmaps.
#[expect(
    clippy::too_many_arguments,
    reason = "The animation compositor validates source and destination dimensions independently and keeps the frame origin explicit for bounded clipping."
)]
pub(super) fn blend_rgba_frame(
    destination: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    source: &[u8],
    source_width: usize,
    source_height: usize,
    left: i32,
    top: i32,
) -> Result<(), String> {
    let destination_len = canvas_width
        .checked_mul(canvas_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Emoji canvas dimensions overflow".to_owned())?;
    let source_len = source_width
        .checked_mul(source_height)
        .and_then(|area| area.checked_mul(4))
        .ok_or_else(|| "Emoji frame dimensions overflow".to_owned())?;
    if canvas_width == 0
        || canvas_height == 0
        || canvas_width > i32::MAX as usize
        || canvas_height > i32::MAX as usize
        || destination.len() != destination_len
        || source.len() != source_len
    {
        return Err("Emoji frame or canvas has invalid RGBA dimensions".to_owned());
    }

    for source_y in 0..source_height {
        let target_y = top.saturating_add(source_y as i32);
        if !(0..canvas_height as i32).contains(&target_y) {
            continue;
        }
        for source_x in 0..source_width {
            let target_x = left.saturating_add(source_x as i32);
            if !(0..canvas_width as i32).contains(&target_x) {
                continue;
            }

            let source_offset = (source_y * source_width + source_x) * 4;
            let alpha = u16::from(source[source_offset + 3]);
            if alpha == 0 {
                continue;
            }

            let target_offset = (target_y as usize * canvas_width + target_x as usize) * 4;
            let inverse_alpha = 255 - alpha;
            for channel in 0..3 {
                let straight = u16::from(source[source_offset + channel]);
                let premultiplied = straight * alpha / 255;
                let existing = u16::from(destination[target_offset + channel]);
                destination[target_offset + channel] =
                    (premultiplied + existing * inverse_alpha / 255).min(255) as u8;
            }
            let existing_alpha = u16::from(destination[target_offset + 3]);
            destination[target_offset + 3] =
                (alpha + existing_alpha * inverse_alpha / 255).min(255) as u8;
        }
    }

    Ok(())
}

impl AnimatedMedia {
    /// Composites the frame selected at elapsed time into the UI canvas.
    ///
    /// The decoded frame is borrowed; no per-frame pixel clone is performed.
    pub(super) fn draw_at(
        &self,
        destination: &mut [u8],
        canvas_width: usize,
        canvas_height: usize,
        elapsed: Duration,
        left: i32,
        top: i32,
    ) -> Result<(), String> {
        let frame = self.frame_at(elapsed);
        blend_rgba_frame(
            destination,
            canvas_width,
            canvas_height,
            frame.pixels(),
            frame.width() as usize,
            frame.height() as usize,
            left,
            top,
        )
    }
}

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Bounded owner for decoded animated media used by compositor artwork.
///
/// The cache deliberately has a small fixed entry budget. The media worker
/// owns decoding; this type only receives completed sequences and schedules
/// their frame boundaries when the caller asks for a draw.
pub(super) struct AnimatedMediaCache {
    worker: aurea_media::AnimationDecodeWorker,
    pending:
        HashMap<String, Receiver<Result<aurea_media::DecodedAnimation, aurea_media::DecodeError>>>,
    active: HashMap<String, AnimatedMedia>,
}

impl AnimatedMediaCache {
    const MAX_ENTRIES: usize = 16;

    pub(super) fn new() -> std::io::Result<Self> {
        Ok(Self {
            worker: aurea_media::AnimationDecodeWorker::new()?,
            pending: HashMap::new(),
            active: HashMap::new(),
        })
    }

    /// Requests one animation once; repeated requests reuse pending or cached data.
    pub(super) fn request(
        &mut self,
        key: impl Into<String>,
        format: aurea_media::AnimationFormat,
        encoded: Vec<u8>,
        limits: aurea_media::DecodeLimits,
    ) -> Result<(), String> {
        let key = key.into();
        if self.active.contains_key(&key) || self.pending.contains_key(&key) {
            return Ok(());
        }
        if self.active.len() + self.pending.len() >= Self::MAX_ENTRIES {
            return Err("Animated media cache is full".to_owned());
        }

        let receiver = self
            .worker
            .try_submit(format, encoded, limits)
            .map_err(|error| error.to_string())?;
        self.pending.insert(key, receiver);
        Ok(())
    }

    /// Moves completed decodes into the active cache without blocking.
    pub(super) fn collect_ready(&mut self) {
        let mut completed = Vec::new();
        let mut disconnected = Vec::new();

        for (key, receiver) in &self.pending {
            match receiver.try_recv() {
                Ok(result) => completed.push((key.clone(), result)),
                Err(TryRecvError::Disconnected) => disconnected.push(key.clone()),
                Err(TryRecvError::Empty) => {}
            }
        }

        for key in disconnected {
            self.pending.remove(&key);
        }
        for (key, result) in completed {
            self.pending.remove(&key);
            match result {
                Ok(decoded) => match AnimatedMedia::from_decoded(decoded) {
                    Ok(animation) => {
                        self.active.insert(key, animation);
                    }
                    Err(error) => {
                        tracing::warn!(media_key = %key, %error, "Animated media timeline rejected");
                    }
                },
                Err(error) => {
                    tracing::warn!(media_key = %key, %error, "Animated media decode failed");
                }
            }
        }
    }

    /// Draws a cached animation, returning its next frame delay when present.
    #[expect(
        clippy::too_many_arguments,
        reason = "The cache forwards explicit canvas geometry and frame origin to the allocation-free bitmap compositor."
    )]
    pub(super) fn draw(
        &self,
        key: &str,
        destination: &mut [u8],
        canvas_width: usize,
        canvas_height: usize,
        elapsed: Duration,
        left: i32,
        top: i32,
    ) -> Result<Option<Duration>, String> {
        let Some(animation) = self.active.get(key) else {
            return Ok(None);
        };
        animation.draw_at(destination, canvas_width, canvas_height, elapsed, left, top)?;
        Ok(animation.next_frame_delay(elapsed))
    }

    /// Drops an entry and releases all decoded frame memory.
    pub(super) fn remove(&mut self, key: &str) {
        self.active.remove(key);
        self.pending.remove(key);
    }

    pub(super) fn active_len(&self) -> usize {
        self.active.len()
    }
}
