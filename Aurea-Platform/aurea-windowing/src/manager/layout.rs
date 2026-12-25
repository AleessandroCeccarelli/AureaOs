// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window placement-mode policy independent of protocol and rendering.

use super::*;

impl WindowingService {
    /// Selects whether the window participates in automatic placement.
    pub fn set_floating(
        &mut self,
        id: WindowId,
        floating: bool,
    ) -> Result<(), WindowingServiceError> {
        self.windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .floating = floating;
        Ok(())
    }
}
