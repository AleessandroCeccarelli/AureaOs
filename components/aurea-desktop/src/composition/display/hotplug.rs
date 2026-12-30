// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread Calloop registration and event queue for DRM udev hotplug.

use std::{
    cell::RefCell,
    collections::VecDeque,
    io,
    os::fd::AsFd,
    rc::Rc,
};

use aurea_compositor::service::{CompositorSourceControl, CompositorSourceId};
use aurea_drm_linux::{DrmCardHotplugEvent, DrmCardMonitor};
use calloop::{Interest, Mode, PostAction, generic::Generic};

const MAX_PENDING_HOTPLUG_EVENTS: usize = 1024;

#[derive(Default)]
struct PendingHotplug {
    events: VecDeque<DrmCardHotplugEvent>,
    rescan_required: bool,
}

pub(crate) struct DrmHotplugBatch {
    pub(crate) events: Vec<DrmCardHotplugEvent>,
    pub(crate) rescan_required: bool,
}

/// Owns the udev monitor and its exact Calloop registration on the compositor
/// thread. The readiness callback only appends observations; device lifecycle
/// changes are performed later by the composition post-dispatch coordinator.
pub(crate) struct DrmHotplugOwner {
    monitor: Option<Rc<RefCell<DrmCardMonitor>>>,
    pending: Rc<RefCell<PendingHotplug>>,
    source_id: Option<CompositorSourceId>,
}

impl DrmHotplugOwner {
    pub(crate) fn register<State: 'static>(
        seat: impl Into<String>,
        control: &CompositorSourceControl<State>,
    ) -> io::Result<Self> {
        let monitor = Rc::new(RefCell::new(DrmCardMonitor::new(seat).map_err(
            |error| {
                io::Error::other(format!(
                    "unable to create DRM hotplug monitor: {error}"
                ))
            },
        )?));
        let descriptor = monitor
            .try_borrow()
            .map_err(|_| io::Error::other("DRM hotplug monitor is already borrowed"))?
            .as_fd()
            .try_clone_to_owned()?;
        let source = Generic::new(descriptor, Interest::READ, Mode::Level);
        let callback_monitor = Rc::clone(&monitor);
        let pending = Rc::new(RefCell::new(PendingHotplug::default()));
        let callback_pending = Rc::clone(&pending);

        let source_id = control
            .register_source(source, move |_, _, _| {
                let events = callback_monitor
                    .try_borrow()
                    .map_err(|_| {
                        io::Error::other(
                            "DRM hotplug monitor is already borrowed during readiness",
                        )
                    })?
                    .drain_events();
                let mut pending = callback_pending.try_borrow_mut().map_err(|_| {
                    io::Error::other("DRM hotplug queue is already borrowed during readiness")
                })?;
                for event in events {
                    if pending.events.len() == MAX_PENDING_HOTPLUG_EVENTS {
                        // Event detail is no longer complete. Discard the partial
                        // queue and force an authoritative inventory reconciliation.
                        pending.events.clear();
                        pending.rescan_required = true;
                        break;
                    }
                    pending.events.push_back(event);
                }
                Ok(PostAction::Continue)
            })
            .map_err(|error| {
                io::Error::other(format!("unable to register DRM hotplug source: {error}"))
            })?;

        Ok(Self {
            monitor: Some(monitor),
            pending,
            source_id: Some(source_id),
        })
    }

    /// Drains observations after Calloop has returned from all source callbacks.
    pub(crate) fn take_pending_events(&self) -> io::Result<DrmHotplugBatch> {
        let mut pending = self.pending.try_borrow_mut().map_err(|_| {
            io::Error::other("DRM hotplug queue is already borrowed while draining")
        })?;
        Ok(DrmHotplugBatch {
            events: pending.events.drain(..).collect(),
            rescan_required: std::mem::take(&mut pending.rescan_required),
        })
    }

    /// Removes the exact readiness source before releasing the udev socket.
    pub(crate) fn shutdown<State: 'static>(
        &mut self,
        control: &CompositorSourceControl<State>,
    ) -> io::Result<()> {
        if let Some(source_id) = self.source_id {
            control.unregister_source(source_id).map_err(|error| {
                io::Error::other(format!("unable to unregister DRM hotplug source: {error}"))
            })?;
            self.source_id = None;
        }
        // The duplicated Calloop descriptor is gone; now release the udev
        // socket itself. On unregister failure both owners remain retained.
        drop(self.monitor.take());
        Ok(())
    }
}
