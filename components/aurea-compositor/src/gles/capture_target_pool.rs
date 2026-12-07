// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, renderer-local ownership of reusable GLES capture targets.

use std::num::NonZeroUsize;

use smithay::backend::renderer::gles::GlesRenderer;

use super::{
    capture_budget::{CaptureTargetBudget, CaptureTargetBudgetError, CaptureTargetSpec},
    capture_target::{GlesCaptureTarget, GlesCaptureTargetError},
};

const CAPTURE_BYTES_PER_PIXEL: usize = 4;

/// A stable index into one output's capture-target collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CaptureTargetId(usize);

/// Owns a bounded set of offscreen targets for one DRM output.
///
/// The pool is intentionally not synchronized: it and every target must stay
/// on the Calloop thread that owns the associated Smithay GLES renderer.
/// Targets are retained until the pool is dropped; this avoids recycling GPU
/// storage while a future readback path may still have outstanding work.
pub struct GlesCaptureTargetPool {
    budget: CaptureTargetBudget,
    targets: Vec<GlesCaptureTarget>,
    allocated_bytes: usize,
}

impl GlesCaptureTargetPool {
    pub fn new(budget: CaptureTargetBudget) -> Self {
        Self {
            budget,
            targets: Vec::new(),
            allocated_bytes: 0,
        }
    }

    /// Reuses an exact-size target or allocates one within the pool budget.
    ///
    /// No existing target is evicted implicitly. A resolution change may
    /// therefore be rejected when the pool is full; callers must first
    /// retire the pool at a safe lifecycle boundary and recreate it.
    pub fn get_or_create(
        &mut self,
        renderer: &mut GlesRenderer,
        width: u32,
        height: u32,
    ) -> Result<CaptureTargetId, GlesCaptureTargetError> {
        let spec = CaptureTargetSpec::new(
            width,
            height,
            NonZeroUsize::new(CAPTURE_BYTES_PER_PIXEL)
                .expect("four-byte pixel size is non-zero"),
        )?;

        if let Some(index) = self.targets.iter().position(|target| target.spec() == spec) {
            return Ok(CaptureTargetId(index));
        }

        self.budget.permits(self.targets.len(), self.allocated_bytes, spec)?;
        let target = GlesCaptureTarget::new(renderer, width, height)?;
        self.allocated_bytes = self
            .allocated_bytes
            .checked_add(spec.allocation_bytes())
            .ok_or(GlesCaptureTargetError::Budget(CaptureTargetBudgetError::SizeOverflow))?;
        let id = CaptureTargetId(self.targets.len());
        self.targets.push(target);
        Ok(id)
    }

    pub fn get(&self, id: CaptureTargetId) -> Option<&GlesCaptureTarget> {
        self.targets.get(id.0)
    }

    pub fn get_mut(&mut self, id: CaptureTargetId) -> Option<&mut GlesCaptureTarget> {
        self.targets.get_mut(id.0)
    }

    pub fn allocated_targets(&self) -> usize {
        self.targets.len()
    }

    pub const fn allocated_bytes(&self) -> usize {
        self.allocated_bytes
    }

    pub const fn budget(&self) -> CaptureTargetBudget {
        self.budget
    }
}

/// Invalid target identifier returned to a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCaptureTargetId;
