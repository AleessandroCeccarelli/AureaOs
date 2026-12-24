// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Direct DRM event decoding and readiness-source construction.

use std::{
    io,
    os::fd::{AsFd, OwnedFd},
    time::Duration,
};

use calloop::{generic::Generic, Interest, Mode};
use drm::control::{Device as ControlDevice, Event};

/// Kernel event decoded from the DRM descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsKernelEvent {
    PageFlip {
        crtc_id: u32,
        frame_sequence: u32,
        timestamp: Duration,
    },
    Vblank {
        crtc_id: u32,
        frame_sequence: u32,
        timestamp: Duration,
        user_data: usize,
    },
    Unknown {
        payload: Vec<u8>,
    },
}

/// Creates a Calloop readiness source for a session-owned DRM descriptor.
///
/// The source owns a duplicate descriptor used only for readiness polling.
/// The caller must retain the original device and call
/// [`receive_kernel_events`] only inside the readable callback. The duplicate
/// shares the underlying open-file description and does not replace Aurea
/// Session's authoritative device registration or close operation.
pub fn create_event_source<D: AsFd>(
    device: &D,
) -> io::Result<Generic<OwnedFd>> {
    let descriptor = device.as_fd().try_clone_to_owned()?;
    Ok(Generic::new(descriptor, Interest::READ, Mode::Level))
}

/// Reads all currently queued DRM events from a readable descriptor.
///
/// Call only after the descriptor has been reported readable by Calloop. The
/// underlying read is not a polling operation and may block if the descriptor
/// is not ready. Ownership and registration of the descriptor remain with
/// Aurea Session and the caller's event loop.
pub fn receive_kernel_events<D: ControlDevice>(
    device: &D,
) -> Result<Vec<KmsKernelEvent>, String> {
    let events = device.receive_events().map_err(|error| error.to_string())?;
    let mut decoded = Vec::new();
    for event in events {
        match event {
            Event::PageFlip(page_flip) => decoded.push(KmsKernelEvent::PageFlip {
                crtc_id: page_flip.crtc.into(),
                frame_sequence: page_flip.frame,
                timestamp: page_flip.duration,
            }),
            Event::Vblank(vblank) => decoded.push(KmsKernelEvent::Vblank {
                crtc_id: vblank.crtc.into(),
                frame_sequence: vblank.frame,
                timestamp: vblank.time,
                user_data: vblank.user_data,
            }),
            Event::Unknown(payload) => decoded.push(KmsKernelEvent::Unknown { payload }),
        }
    }
    Ok(decoded)
}
