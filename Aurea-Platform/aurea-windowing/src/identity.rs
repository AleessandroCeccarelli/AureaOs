// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable window identity allocation and initial registration.

use crate::{
    WindowGeometry, WindowId, WindowRecord, WindowState, WindowingService,
    WindowingServiceError,
};

impl WindowingService {
    /// Reserves a stable identity before the Wayland adapter receives the
    /// first committed geometry. Reservation does not create a visible window.
    pub fn reserve_window_id(&mut self) -> Result<WindowId, WindowingServiceError> {
        let id = WindowId::new(self.next_window_id)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        self.next_window_id = self.next_window_id.checked_add(1)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        self.reserved.insert(id);
        Ok(id)
    }

    /// Releases an identity when its protocol resource is abandoned before registration.
    pub fn cancel_window_reservation(
        &mut self,
        id: WindowId,
    ) -> Result<(), WindowingServiceError> {
        self.reserved
            .remove(&id)
            .then_some(())
            .ok_or(WindowingServiceError::UnknownReservation)
    }

    /// Registers the first authoritative geometry for a previously reserved identity.
    pub fn register_reserved_window(
        &mut self,
        id: WindowId,
        geometry: WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        if self.windows.contains_key(&id) {
            return Err(WindowingServiceError::IdentityExhausted);
        }
        if !self.reserved.remove(&id) {
            return Err(WindowingServiceError::UnknownReservation);
        }
        let stacking_order = self.next_stacking_order;
        self.next_stacking_order = self.next_stacking_order.checked_add(1)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        self.windows.insert(id, WindowRecord {
            id,
            workspace: self.workspaces.active(),
            geometry,
            state: WindowState::Normal,
            floating: false,
            mapped: false,
            stacking_order,
        });
        self.stacking.push(id);
        Ok(())
    }

    pub fn register_window(&mut self, geometry: WindowGeometry) -> Result<WindowId, WindowingServiceError> {
        if !geometry.is_valid() { return Err(WindowingServiceError::InvalidGeometry); }
        let id = WindowId::new(self.next_window_id).ok_or(WindowingServiceError::IdentityExhausted)?;
        self.next_window_id = self.next_window_id.checked_add(1).ok_or(WindowingServiceError::IdentityExhausted)?;
        let stacking_order = self.next_stacking_order;
        self.next_stacking_order = self.next_stacking_order.checked_add(1).ok_or(WindowingServiceError::IdentityExhausted)?;
        let record = WindowRecord {
            id, workspace: self.workspaces.active(), geometry, state: WindowState::Normal,
            floating: false, mapped: false, stacking_order,
        };
        self.windows.insert(id, record);
        self.stacking.push(id);
        Ok(id)
    }
}
