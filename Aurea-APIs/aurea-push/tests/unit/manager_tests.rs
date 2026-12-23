// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use crate::*;

type TransportEventHandler = Arc<dyn Fn(TransportEvent) + Send + Sync>;

#[derive(Default)]
struct FakeTransport {
    urls: Mutex<Vec<String>>,
    handlers: Mutex<Vec<TransportEventHandler>>,
}

struct NoopSubscription;
impl Subscription for NoopSubscription {
    fn stop(&mut self) {}
}

impl PushTransport for FakeTransport {
    fn subscribe(
        &self,
        url: String,
        on_event: Arc<dyn Fn(TransportEvent) + Send + Sync>,
    ) -> Box<dyn Subscription> {
        self.urls.lock().unwrap().push(url);
        self.handlers.lock().unwrap().push(on_event);
        Box::new(NoopSubscription)
    }
}

#[derive(Default)]
struct RecordingSink {
    delivered: Mutex<Vec<(String, PushMessage)>>,
    endpoints: Mutex<Vec<String>>,
}

impl DeliverySink for RecordingSink {
    fn deliver(&self, app: &AppId, message: PushMessage) {
        self.delivered
            .lock()
            .unwrap()
            .push((app.as_str().to_owned(), message));
    }
    fn endpoint_ready(&self, _app: &AppId, _token: &ConnectorToken, endpoint: &Endpoint) {
        self.endpoints.lock().unwrap().push(endpoint.0.clone());
    }
}

fn setup(
    name: &str,
) -> (
    PushManager,
    Arc<FakeTransport>,
    Arc<RecordingSink>,
    std::path::PathBuf,
) {
    let dir = std::env::temp_dir().join(format!("aurea-push-mgr-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let transport = Arc::new(FakeTransport::default());
    let sink = Arc::new(RecordingSink::default());
    let manager = PushManager::new(
        RegistrationStore::new(&dir),
        transport.clone(),
        sink.clone(),
    );
    (manager, transport, sink, dir)
}

fn app(name: &str) -> AppId {
    AppId::new(name).unwrap()
}
fn token(value: &str) -> ConnectorToken {
    ConnectorToken::new(value).unwrap()
}

#[test]
fn register_returns_endpoint_and_listens_on_its_topic() {
    let (manager, transport, _sink, dir) = setup("register");
    let outcome = manager.register(app("org.a"), token("t"), "A").unwrap();
    assert!(outcome.created);
    let topic = outcome.endpoint.0.rsplit('/').next().unwrap().to_owned();
    assert!(is_valid_topic(&topic));
    assert_eq!(
        transport.urls.lock().unwrap().as_slice(),
        [format!("https://ntfy.sh/{topic}/json")]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn registering_twice_keeps_the_same_endpoint() {
    let (manager, transport, _sink, dir) = setup("twice");
    let first = manager.register(app("org.a"), token("t"), "A").unwrap();
    let second = manager.register(app("org.a"), token("t"), "A").unwrap();
    assert_eq!(first.endpoint, second.endpoint);
    assert!(!second.created);
    assert_eq!(transport.urls.lock().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn another_app_cannot_take_or_remove_a_token() {
    let (manager, _transport, _sink, dir) = setup("hijack");
    manager.register(app("org.a"), token("t"), "A").unwrap();
    assert!(matches!(
        manager.register(app("org.b"), token("t"), "B"),
        Err(PushError::TokenInUse)
    ));
    assert!(!manager.unregister(&app("org.b"), &token("t")));
    assert!(manager.unregister(&app("org.a"), &token("t")));
    assert!(manager.registrations().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn messages_reach_the_owner_once_and_are_not_repeated() {
    let (manager, transport, sink, dir) = setup("deliver");
    manager.register(app("org.a"), token("t"), "A").unwrap();
    let handler = transport.handlers.lock().unwrap()[0].clone();
    let event = || TransportEvent::Message {
        id: "m1".into(),
        payload: b"hi".to_vec(),
    };
    handler(event());
    handler(event());
    let delivered = sink.delivered.lock().unwrap();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0, "org.a");
    assert_eq!(delivered[0].1.payload, b"hi");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn oversized_payloads_are_dropped() {
    let (manager, transport, sink, dir) = setup("big");
    manager.register(app("org.a"), token("t"), "A").unwrap();
    let handler = transport.handlers.lock().unwrap()[0].clone();
    handler(TransportEvent::Message {
        id: "m".into(),
        payload: vec![0; 64 * 1024 + 1],
    });
    assert!(sink.delivered.lock().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn restart_restores_registrations_and_resumes_after_last_message() {
    let (manager, transport, _sink, dir) = setup("restart");
    manager.register(app("org.a"), token("t"), "A").unwrap();
    let handler = transport.handlers.lock().unwrap()[0].clone();
    handler(TransportEvent::Message {
        id: "m7".into(),
        payload: vec![1],
    });
    drop(manager);

    let transport2 = Arc::new(FakeTransport::default());
    let sink2 = Arc::new(RecordingSink::default());
    let manager2 = PushManager::new(RegistrationStore::new(&dir), transport2.clone(), sink2);
    manager2.start();
    let urls = transport2.urls.lock().unwrap();
    assert_eq!(urls.len(), 1);
    assert!(urls[0].ends_with("/json?since=m7"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn changing_server_resubscribes_and_announces_new_endpoints() {
    let (manager, transport, sink, dir) = setup("server");
    manager.register(app("org.a"), token("t"), "A").unwrap();
    manager.set_server(PushServer::parse("https://push.example.org").unwrap());
    assert_eq!(sink.endpoints.lock().unwrap().len(), 1);
    assert!(sink.endpoints.lock().unwrap()[0].starts_with("https://push.example.org/aurea-"));
    assert!(transport.urls.lock().unwrap()[1].starts_with("https://push.example.org/"));
    let _ = std::fs::remove_dir_all(dir);
}
