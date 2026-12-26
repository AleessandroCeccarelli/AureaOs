// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Calloop source for the direct libinput context.

use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    sync::atomic::{AtomicU64, Ordering},
};

use aurea_desktop_api::input::{BackendInstanceId, InputEventEnvelope};
use calloop::{EventSource, Interest, Mode, Poll, PostAction, Readiness, Token, TokenFactory};
use input::Libinput;

use crate::{
    LinuxInputError, LinuxInputIngress, LinuxInputMessage, LinuxInputSession,
    session::{LinuxInputSessionHandle, create_context_from_handle},
};

static NEXT_BACKEND_INSTANCE: AtomicU64 = AtomicU64::new(1);

/// Failure to complete the explicit Input backend teardown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxInputShutdownError {
    /// Calloop still has this source registered; remove it before teardown.
    EventSourceStillRegistered,
    /// The session adapter could not prove all device registrations were closed.
    SessionDeviceRelease,
}

/// AureaOS-owned Calloop source for native libinput events.
///
/// Events are emitted as native `input` crate values. The consumer must
/// normalize each event into AureaOS contracts before passing it to compositor
/// policy.
pub struct LinuxInputBackend {
    context: Option<Libinput>,
    session: LinuxInputSessionHandle,
    ingress: LinuxInputIngress,
    token: Option<Token>,
}

impl LinuxInputBackend {
    /// Creates a native backend and assigns it to the active udev seat.
    pub fn new<S: LinuxInputSession + 'static>(
        session: S,
        seat: &str,
    ) -> Result<Self, LinuxInputError> {
        let session = LinuxInputSessionHandle::new(session);
        let context = create_context_from_handle(&session, seat)?;
        Ok(Self {
            context: Some(context),
            session,
            ingress: LinuxInputIngress::new(BackendInstanceId(
                NEXT_BACKEND_INSTANCE.fetch_add(1, Ordering::Relaxed),
            )),
            token: None,
        })
    }

    /// Returns the underlying libinput context for provider-specific device
    /// configuration and discovery while the backend is active.
    pub fn context(&self) -> Option<&Libinput> {
        self.context.as_ref()
    }

    /// Destroys libinput and then asks the session adapter to account for every
    /// close callback. Calloop must unregister this source before this method.
    ///
    /// A failed result is not a successful quiescence report. The backend
    /// remains without a libinput context after the destruction attempt, while
    /// AureaSession retains responsibility for any unresolved registrations.
    pub fn shutdown(&mut self) -> Result<(), LinuxInputShutdownError> {
        if self.token.is_some() {
            return Err(LinuxInputShutdownError::EventSourceStillRegistered);
        }

        drop(self.context.take());

        self.session
            .finish_close()
            .map_err(|_| LinuxInputShutdownError::SessionDeviceRelease)
    }

    fn context_ref(&self) -> &Libinput {
        self.context
            .as_ref()
            .expect("LinuxInputBackend used after shutdown")
    }
}

impl AsFd for LinuxInputBackend {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.context_ref().as_fd()
    }
}

impl EventSource for LinuxInputBackend {
    type Event = InputEventEnvelope<LinuxInputMessage>;
    type Metadata = ();
    type Ret = ();
    type Error = io::Error;

    fn process_events<F>(
        &mut self,
        _readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> io::Result<PostAction>
    where
        F: FnMut(Self::Event, &mut Self::Metadata) -> Self::Ret,
    {
        if self.token == Some(token) {
            let context = self.context.as_mut().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "Linux Input backend is shut down",
                )
            })?;
            context.dispatch()?;
            for event in context {
                if let Some(envelope) = self.ingress.ingest(event) {
                    callback(envelope, &mut ());
                }
            }
        }

        Ok(PostAction::Continue)
    }

    fn register(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        if self.context.is_none() {
            return Err(calloop::Error::InvalidToken);
        }
        let token = factory.token();
        // SAFETY: libinput's fd remains owned by this source. Calloop removes
        // the registration when this source is unregistered or dropped.
        unsafe { poll.register(self.as_fd(), Interest::READ, Mode::Level, token)? };
        self.token = Some(token);
        Ok(())
    }

    fn reregister(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        let token = factory.token();
        poll.reregister(self.as_fd(), Interest::READ, Mode::Level, token)?;
        self.token = Some(token);
        Ok(())
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        let result = poll.unregister(self.as_fd());
        if result.is_ok() {
            self.token = None;
        }
        result
    }
}
