// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Input-method availability projection.

/// Compatibility name for the shared text-services availability contract.
pub use crate::text_services::TextInputAvailability as InputMethodAvailability;

/// Shared Shell-to-compositor input-method availability projection.
#[derive(Debug, Clone, Default)]
pub struct InputMethodAvailabilityController {
    availability: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

impl InputMethodAvailabilityController {
    pub fn set(&self, availability: InputMethodAvailability) {
        let value = match availability {
            InputMethodAvailability::Unavailable => 0,
            InputMethodAvailability::Inactive => 1,
            InputMethodAvailability::Active => 2,
        };
        self.availability
            .store(value, std::sync::atomic::Ordering::Release);
    }

    pub fn snapshot(&self) -> InputMethodAvailability {
        match self.availability.load(std::sync::atomic::Ordering::Acquire) {
            2 => InputMethodAvailability::Active,
            1 => InputMethodAvailability::Inactive,
            _ => InputMethodAvailability::Unavailable,
        }
    }
}
