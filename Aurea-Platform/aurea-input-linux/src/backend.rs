// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Calloop source for the direct libinput context.

use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
};

use calloop::{
    EventSource, Interest, Mode, Poll, PostAction, Readiness, Token, TokenFactory,
};
use input::{Event, Libinput};

use crate::{LinuxInputError, LinuxInputSession, create_context};

/// AureaOS-owned Calloop source for native libinput events.
///
/// Events are emitted as native `input` crate values. No Smithay backend
/// traits or event wrappers cross this boundary. The consumer must normalize
/// each event into AureaOS contracts before passing it to compositor policy.
pub struct LinuxInputBackend {
    context: Libinput,
    token: Option<Token>,
}

impl LinuxInputBackend {
    /// Creates a native backend and assigns it to the active udev seat.
    pub fn new<S: LinuxInputSession + 'static>(
        session: S,
        seat: &str,
    ) -> Result<Self, LinuxInputError> {
        Ok(Self {
            context: create_context(session, seat)?,
            token: None,
        })
    }

    /// Returns the underlying libinput context for provider-specific device
    /// configuration and discovery.
    pub fn context(&self) -> &Libinput {
        &self.context
    }
}

impl AsFd for LinuxInputBackend {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.context.as_fd()
    }
}

impl EventSource for LinuxInputBackend {
    type Event = Event;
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
            self.context.dispatch()?;
            for event in &mut self.context {
                callback(event, &mut ());
            }
        }

        Ok(PostAction::Continue)
    }

    fn register(
        &mut self,
        poll: &mut Poll,
        factory: &mut TokenFactory,
    ) -> calloop::Result<()> {
        let token = factory.token();
        self.token = Some(token);
        // SAFETY: libinput's fd remains owned by this source. Calloop removes
        // the registration when this source is unregistered or dropped.
        unsafe { poll.register(self.as_fd(), Interest::READ, Mode::Level, token) }
    }

    fn reregister(
        &mut self,
        poll: &mut Poll,
        factory: &mut TokenFactory,
    ) -> calloop::Result<()> {
        let token = factory.token();
        self.token = Some(token);
        poll.reregister(self.as_fd(), Interest::READ, Mode::Level, token)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.token = None;
        poll.unregister(self.as_fd())
    }
}
