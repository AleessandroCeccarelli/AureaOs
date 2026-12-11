// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Checked allocation policy for per-output GLES capture targets.
//!
//! This module owns only geometry and memory-budget decisions. Smithay
//! framebuffer allocation and GPU resource retirement belong to the target
//! pool, which must use these checks before allocating a real target.

use std::num::NonZeroUsize;

/// Dimensions and conservative byte estimate for one capture target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CaptureTargetSpec {
    width: u32,
    height: u32,
    bytes_per_pixel: NonZeroUsize,
    allocation_bytes: usize,
}

impl CaptureTargetSpec {
    /// Builds a target specification using checked arithmetic.
    pub fn new(
        width: u32,
        height: u32,
        bytes_per_pixel: NonZeroUsize,
    ) -> Result<Self, CaptureTargetBudgetError> {
        if width == 0 || height == 0 {
            return Err(CaptureTargetBudgetError::InvalidDimensions);
        }

        let allocation_bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(bytes_per_pixel.get()))
            .ok_or(CaptureTargetBudgetError::SizeOverflow)?;

        Ok(Self {
            width,
            height,
            bytes_per_pixel,
            allocation_bytes,
        })
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    pub const fn bytes_per_pixel(self) -> usize {
        self.bytes_per_pixel.get()
    }

    /// Conservative payload estimate; allocator alignment may increase it.
    pub const fn allocation_bytes(self) -> usize {
        self.allocation_bytes
    }
}

/// Fixed per-output allocation limits for capture-owned targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureTargetBudget {
    max_targets: NonZeroUsize,
    max_bytes: NonZeroUsize,
}

impl CaptureTargetBudget {
    pub const fn new(max_targets: NonZeroUsize, max_bytes: NonZeroUsize) -> Self {
        Self {
            max_targets,
            max_bytes,
        }
    }

    /// Checks whether one additional target fits without changing pool state.
    ///
    /// The caller must pass the number and estimated bytes of every target
    /// still allocated, including targets leased by in-flight GPU operations.
    pub fn permits(
        self,
        allocated_targets: usize,
        allocated_bytes: usize,
        requested: CaptureTargetSpec,
    ) -> Result<(), CaptureTargetBudgetError> {
        let next_count = allocated_targets
            .checked_add(1)
            .ok_or(CaptureTargetBudgetError::CountOverflow)?;
        if next_count > self.max_targets.get() {
            return Err(CaptureTargetBudgetError::TargetLimitReached);
        }

        let next_bytes = allocated_bytes
            .checked_add(requested.allocation_bytes())
            .ok_or(CaptureTargetBudgetError::SizeOverflow)?;
        if next_bytes > self.max_bytes.get() {
            return Err(CaptureTargetBudgetError::ByteLimitReached);
        }

        Ok(())
    }

    pub const fn max_targets(self) -> usize {
        self.max_targets.get()
    }

    pub const fn max_bytes(self) -> usize {
        self.max_bytes.get()
    }
}

/// Rejection reasons for capture-target sizing and budget admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTargetBudgetError {
    InvalidDimensions,
    SizeOverflow,
    CountOverflow,
    TargetLimitReached,
    ByteLimitReached,
}
