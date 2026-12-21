// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! `PushManager`: the single entry point of the push system.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::model::{AppId, ConnectorToken, Endpoint, PushMessage, Registration};
use crate::registration_store::RegistrationStore;
use crate::registrations::Registrations;
use crate::server::PushServer;
use crate::sink::DeliverySink;
use crate::topic::new_topic;
use crate::transport::{PushTransport, Subscription, TransportEvent};

/// Largest payload delivered; bigger ones are dropped, never truncated.
pub const MAX_PAYLOAD: usize = 64 * 1024;

#[derive(Debug)]
pub enum PushError {
    /// The token already belongs to another application.
    TokenInUse,
    /// The device keeps too many registrations.
    TooMany,
    /// No source of randomness for a secret topic.
    Entropy(std::io::Error),
}

impl fmt::Display for PushError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TokenInUse => f.write_str("connector token belongs to another application"),
            Self::TooMany => f.write_str("too many push registrations"),
            Self::Entropy(e) => write!(f, "cannot create a secret topic: {e}"),
        }
    }
}

impl std::error::Error for PushError {}

/// Result of a successful registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOutcome {
    pub endpoint: Endpoint,
    /// `false` when the application re-registered an existing token.
    pub created: bool,
}

struct State {
    registrations: Registrations,
    server: PushServer,
    subscriptions: HashMap<ConnectorToken, Box<dyn Subscription>>,
}

pub struct PushManager {
    state: Arc<Mutex<State>>,
    store: RegistrationStore,
    transport: Arc<dyn PushTransport>,
    sink: Arc<dyn DeliverySink>,
}

impl PushManager {
    pub fn new(
        store: RegistrationStore,
        transport: Arc<dyn PushTransport>,
        sink: Arc<dyn DeliverySink>,
    ) -> Self {
        let state = State {
            registrations: store.load(),
            server: store.load_server(),
            subscriptions: HashMap::new(),
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            store,
            transport,
            sink,
        }
    }

    /// Starts listening for every stored registration.
    pub fn start(&self) {
        let tokens: Vec<ConnectorToken> = lock(&self.state)
            .registrations
            .iter()
            .map(|r| r.token.clone())
            .collect();
        for token in tokens {
            self.subscribe(&token);
        }
    }

    pub fn server(&self) -> PushServer {
        lock(&self.state).server.clone()
    }

    pub fn registrations(&self) -> Registrations {
        lock(&self.state).registrations.clone()
    }

    pub fn register(
        &self,
        app: AppId,
        token: ConnectorToken,
        description: &str,
    ) -> Result<RegisterOutcome, PushError> {
        let outcome = {
            let mut state = lock(&self.state);
            let server = state.server.clone();
            if let Some(existing) = state.registrations.get(&token) {
                if existing.app != app {
                    return Err(PushError::TokenInUse);
                }
                return Ok(RegisterOutcome {
                    endpoint: server.endpoint(&existing.topic),
                    created: false,
                });
            }
            let topic = new_topic().map_err(PushError::Entropy)?;
            let endpoint = server.endpoint(&topic);
            let added = state.registrations.insert(Registration {
                token: token.clone(),
                app,
                description: description.chars().take(80).collect(),
                topic,
                last_message_id: None,
            });
            if !added {
                return Err(PushError::TooMany);
            }
            RegisterOutcome {
                endpoint,
                created: true,
            }
        };
        self.persist();
        self.subscribe(&token);
        Ok(outcome)
    }

    /// Removes a registration; only its owner may. `true` when removed.
    pub fn unregister(&self, app: &AppId, token: &ConnectorToken) -> bool {
        let removed = {
            let mut state = lock(&self.state);
            if state.registrations.get(token).is_none_or(|r| &r.app != app) {
                return false;
            }
            state.registrations.remove(token);
            if let Some(mut subscription) = state.subscriptions.remove(token) {
                subscription.stop();
            }
            true
        };
        self.persist();
        removed
    }

    /// Switches server. Every endpoint changes, so each application is told
    /// its new one through the sink.
    pub fn set_server(&self, server: PushServer) {
        let _ = self.store.save_server(&server);
        let tokens: Vec<ConnectorToken> = {
            let mut state = lock(&self.state);
            state.server = server;
            for (_, mut subscription) in state.subscriptions.drain() {
                subscription.stop();
            }
            state
                .registrations
                .iter()
                .map(|r| r.token.clone())
                .collect()
        };
        for token in tokens {
            self.subscribe(&token);
            let announcement = {
                let state = lock(&self.state);
                state
                    .registrations
                    .get(&token)
                    .map(|r| (r.app.clone(), state.server.endpoint(&r.topic)))
            };
            if let Some((app, endpoint)) = announcement {
                self.sink.endpoint_ready(&app, &token, &endpoint);
            }
        }
    }

    fn subscribe(&self, token: &ConnectorToken) {
        let (url, weak) = {
            let state = lock(&self.state);
            let Some(registration) = state.registrations.get(token) else {
                return;
            };
            (
                state
                    .server
                    .stream_url(&registration.topic, registration.last_message_id.as_deref()),
                Arc::downgrade(&self.state),
            )
        };
        let handler = {
            let token = token.clone();
            let sink = Arc::clone(&self.sink);
            let store = self.store.clone();
            Arc::new(move |event: TransportEvent| {
                handle_event(&weak, &store, sink.as_ref(), &token, event);
            })
        };
        let subscription = self.transport.subscribe(url, handler);
        let mut state = lock(&self.state);
        if let Some(mut old) = state.subscriptions.insert(token.clone(), subscription) {
            old.stop();
        }
    }

    fn persist(&self) {
        let snapshot = lock(&self.state).registrations.clone();
        let _ = self.store.save(&snapshot);
    }
}

fn handle_event(
    weak: &Weak<Mutex<State>>,
    store: &RegistrationStore,
    sink: &dyn DeliverySink,
    token: &ConnectorToken,
    event: TransportEvent,
) {
    let TransportEvent::Message { id, payload } = event;
    let Some(state) = weak.upgrade() else { return };
    if payload.len() > MAX_PAYLOAD {
        return;
    }
    let (app, snapshot) = {
        let mut state = lock(&state);
        let Some(registration) = state.registrations.get_mut(token) else {
            return;
        };
        if registration.last_message_id.as_deref() == Some(id.as_str()) {
            return;
        }
        registration.last_message_id = Some(id.clone());
        let app = registration.app.clone();
        (app, state.registrations.clone())
    };
    let _ = store.save(&snapshot);
    sink.deliver(
        &app,
        PushMessage {
            token: token.clone(),
            id,
            payload,
        },
    );
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
