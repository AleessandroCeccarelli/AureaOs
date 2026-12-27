// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Mutable protocol values for one live xdg_positioner resource.

use super::{
    AnchorRectangle, ConstraintAdjustments, ParentGeometryHint, PositionerAnchor, PositionerError,
    PositionerGravity, PositionerOffset, PositionerSize, PositionerSnapshot,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct PositionerState {
    size: Option<PositionerSize>,
    anchor_rect: Option<AnchorRectangle>,
    anchor: PositionerAnchor,
    gravity: PositionerGravity,
    adjustments: ConstraintAdjustments,
    offset: PositionerOffset,
    reactive: bool,
    parent_geometry: Option<ParentGeometryHint>,
    parent_configure: Option<u32>,
}

impl PositionerState {
    pub fn set_size(&mut self, width: i32, height: i32) -> Result<(), PositionerError> {
        if width <= 0 || height <= 0 {
            return Err(PositionerError::InvalidSize);
        }
        self.size = Some(PositionerSize { width, height });
        Ok(())
    }

    pub fn set_anchor_rect(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<(), PositionerError> {
        if width < 0 || height < 0 {
            return Err(PositionerError::NegativeAnchorRectangleSize);
        }
        self.anchor_rect = Some(AnchorRectangle {
            x,
            y,
            width,
            height,
        });
        Ok(())
    }

    pub fn set_anchor(&mut self, anchor: PositionerAnchor) {
        self.anchor = anchor;
    }

    pub fn set_gravity(&mut self, gravity: PositionerGravity) {
        self.gravity = gravity;
    }

    pub fn set_adjustments(&mut self, bits: u32) -> Result<(), PositionerError> {
        self.adjustments = ConstraintAdjustments::from_bits(bits)
            .ok_or(PositionerError::InvalidConstraintAdjustment)?;
        Ok(())
    }

    pub fn set_offset(&mut self, x: i32, y: i32) {
        self.offset = PositionerOffset { x, y };
    }

    pub fn set_reactive(&mut self) {
        self.reactive = true;
    }

    pub fn set_parent_geometry(&mut self, width: i32, height: i32) {
        self.parent_geometry = Some(ParentGeometryHint { width, height });
    }

    pub fn set_parent_configure(&mut self, serial: u32) {
        self.parent_configure = Some(serial);
    }

    pub fn snapshot(&self) -> Result<PositionerSnapshot, PositionerError> {
        let size = self.size.ok_or(PositionerError::IncompletePositioner)?;
        let anchor_rect = self
            .anchor_rect
            .ok_or(PositionerError::IncompletePositioner)?;

        Ok(PositionerSnapshot {
            size,
            anchor_rect,
            anchor: self.anchor,
            gravity: self.gravity,
            adjustments: self.adjustments,
            offset: self.offset,
            reactive: self.reactive,
            parent_geometry: self.parent_geometry,
            parent_configure: self.parent_configure,
        })
    }
}
