// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal shared-memory buffer lifecycle
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-independent SHM buffer layout and reuse state machine.
//! The Wayland adapter maps these slots to wl_shm pools/buffers. This module
//! owns no file descriptors or Wayland proxies.

use crate::SoftwareFrame;

pub const MAX_BUFFER_SLOTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShmPixelFormat {
    /// Little-endian wl_shm ARGB8888; bytes in memory are BGRA.
    Argb8888,
    /// Little-endian wl_shm XRGB8888; bytes in memory are BGRX.
    Xrgb8888,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShmBufferLayout {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub byte_len: usize,
    pub format: ShmPixelFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferError {
    InvalidDimensions,
    StrideOverflow,
    AllocationLimitExceeded,
    PoolExhausted,
    UnknownBuffer,
    BufferNotBusy,
    StaleRelease,
}

impl ShmBufferLayout {
    pub fn new(width: u32, height: u32, format: ShmPixelFormat) -> Result<Self, BufferError> {
        if width == 0 || height == 0 {
            return Err(BufferError::InvalidDimensions);
        }
        let stride = width.checked_mul(4).ok_or(BufferError::StrideOverflow)?;
        let byte_len_u64 = u64::from(stride)
            .checked_mul(u64::from(height))
            .ok_or(BufferError::StrideOverflow)?;
        if byte_len_u64 > crate::software_renderer::MAX_RENDER_BYTES as u64 {
            return Err(BufferError::AllocationLimitExceeded);
        }
        let byte_len = usize::try_from(byte_len_u64).map_err(|_| BufferError::StrideOverflow)?;
        Ok(Self {
            width,
            height,
            stride,
            byte_len,
            format,
        })
    }

    pub fn matches_frame(self, frame: &SoftwareFrame) -> bool {
        self.width == frame.width && self.height == frame.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Available,
    Busy { generation: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BufferSlot {
    id: u8,
    state: SlotState,
}

#[derive(Debug, Clone)]
pub struct ShmBufferPool {
    layout: ShmBufferLayout,
    slots: [BufferSlot; MAX_BUFFER_SLOTS],
    next_generation: u64,
}

impl ShmBufferPool {
    pub fn new(layout: ShmBufferLayout) -> Self {
        Self {
            layout,
            slots: [
                BufferSlot {
                    id: 0,
                    state: SlotState::Available,
                },
                BufferSlot {
                    id: 1,
                    state: SlotState::Available,
                },
                BufferSlot {
                    id: 2,
                    state: SlotState::Available,
                },
            ],
            next_generation: 1,
        }
    }

    pub fn layout(&self) -> ShmBufferLayout {
        self.layout
    }

    /// Reserve an available buffer for one frame submission.
    pub fn acquire(&mut self) -> Result<BufferLease, BufferError> {
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.state == SlotState::Available)
            .ok_or(BufferError::PoolExhausted)?;
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        slot.state = SlotState::Busy { generation };
        Ok(BufferLease {
            id: slot.id,
            generation,
        })
    }

    /// A stale release callback can never free a later use of the same slot.
    pub fn release(&mut self, lease: BufferLease) -> Result<(), BufferError> {
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.id == lease.id)
            .ok_or(BufferError::UnknownBuffer)?;
        match slot.state {
            SlotState::Busy { generation } if generation == lease.generation => {
                slot.state = SlotState::Available;
                Ok(())
            }
            SlotState::Busy { .. } => Err(BufferError::StaleRelease),
            SlotState::Available => Err(BufferError::BufferNotBusy),
        }
    }

    pub fn available_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.state == SlotState::Available)
            .count()
    }

    pub fn busy_count(&self) -> usize {
        MAX_BUFFER_SLOTS - self.available_count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferLease {
    pub id: u8,
    generation: u64,
}

/// Coalesces redraw requests while a frame callback is outstanding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameScheduler {
    callback_pending: bool,
    redraw_pending: bool,
}

impl FrameScheduler {
    /// Returns true only when the caller should schedule a new frame callback.
    pub fn request_redraw(&mut self) -> bool {
        self.redraw_pending = true;
        if self.callback_pending {
            false
        } else {
            self.callback_pending = true;
            true
        }
    }

    /// Called when the compositor delivers the frame callback.
    pub fn frame_ready(&mut self) -> bool {
        self.callback_pending = false;
        std::mem::take(&mut self.redraw_pending)
    }

    pub fn submitted(&mut self) {
        self.redraw_pending = false;
    }
    pub fn callback_pending(&self) -> bool {
        self.callback_pending
    }
    pub fn redraw_pending(&self) -> bool {
        self.redraw_pending
    }
}

impl ShmBufferLayout {
    /// Convert the software renderer's RGBA bytes to the byte order required
    /// by little-endian wl_shm ARGB8888/XRGB8888 buffers.
    pub fn encode_frame(self, frame: &SoftwareFrame) -> Result<Vec<u8>, BufferError> {
        if !self.matches_frame(frame) {
            return Err(BufferError::InvalidDimensions);
        }
        let source = frame.pixels();
        if source.len() != self.byte_len {
            return Err(BufferError::InvalidDimensions);
        }
        let mut destination = vec![0_u8; self.byte_len];
        let (source_pixels, source_remainder) = source.as_chunks::<4>();
        let (destination_pixels, destination_remainder) = destination.as_chunks_mut::<4>();
        if !source_remainder.is_empty() || !destination_remainder.is_empty() {
            return Err(BufferError::InvalidDimensions);
        }
        for (rgba, pixel) in source_pixels.iter().zip(destination_pixels.iter_mut()) {
            pixel[0] = rgba[2]; // B
            pixel[1] = rgba[1]; // G
            pixel[2] = rgba[0]; // R
            pixel[3] = match self.format {
                ShmPixelFormat::Argb8888 => rgba[3],
                ShmPixelFormat::Xrgb8888 => 0xff,
            };
        }
        Ok(destination)
    }
}
