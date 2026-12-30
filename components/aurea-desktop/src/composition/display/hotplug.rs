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

/// Owns the udev monitor and its exact Calloop registration on the compositor
/// thread. The readiness callback only appends observations; device lifecycle
/// changes are performed later by the composition post-dispatch coordinator.
pub(crate) struct DrmHotplugOwner {
    monitor: Rc<RefCell<DrmCardMonitor>>,
    pending: Rc<RefCell<VecDeque<DrmCardHotplugEvent>>>,
    source_id: Option<CompositorSourceId>,
}

impl DrmHotplugOwner {
    pub(crate) fn register<State: 'static>(
        seat: impl Into<String>,
        control: &CompositorSourceControl<State>,
    ) -> io::Result<Self> {
        let monitor = Rc::new(RefCell::new(
            DrmCardMonitor::new(seat)
                .map_err(|error| io::Error::other(format!("unable to create DRM hotplug monitor: {error}")))?,
        ));
        let descriptor = monitor
            .try_borrow()
            .map_err(|_| io::Error::other("DRM hotplug monitor is already borrowed"))?
            .as_fd()
            .try_clone_to_owned()?;
        let source = Generic::new(descriptor, Interest::READ, Mode::Level);
        let callback_monitor = Rc::clone(&monitor);
        let pending = Rc::new(RefCell::new(VecDeque::new()));
        let callback_pending = Rc::clone(&pending);

        let source_id = control.register_source(source, move |_, _, _| {
            let events = callback_monitor
                .try_borrow()
                .map_err(|_| io::Error::other("DRM hotplug monitor is already borrowed during readiness"))?
                .drain_events();
            callback_pending
                .try_borrow_mut()
                .map_err(|_| io::Error::other("DRM hotplug queue is already borrowed during readiness"))?
                .extend(events);
            Ok(PostAction::Continue)
        }).map_err(|error| {
            io::Error::other(format!("unable to register DRM hotplug source: {error}"))
        })?;

        Ok(Self {
            monitor,
            pending,
            source_id: Some(source_id),
        })
    }

    /// Drains observations after Calloop has returned from all source callbacks.
    pub(crate) fn take_pending_events(&self) -> io::Result<Vec<DrmCardHotplugEvent>> {
        let mut pending = self.pending.try_borrow_mut().map_err(|_| {
            io::Error::other("DRM hotplug queue is already borrowed while draining")
        })?;
        Ok(pending.drain(..).collect())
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
        // Keep the socket owner alive until its duplicate has been unregistered.
        let _ = &self.monitor;
        Ok(())
    }
}
