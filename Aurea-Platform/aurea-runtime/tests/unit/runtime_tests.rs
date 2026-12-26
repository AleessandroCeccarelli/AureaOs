// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — AURORA Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use super::{
    AuroraRuntime, RuntimeError, ServiceId, ServiceLifecycle, ServiceRegistration, ServiceState,
};

#[derive(Clone)]
struct MockService {
    name: &'static str,
    events: Arc<Mutex<Vec<String>>>,
    fail_start: bool,
}

impl ServiceLifecycle for MockService {
    fn start(&self) -> Result<(), String> {
        self.events
            .lock()
            .unwrap()
            .push(format!("start:{}", self.name));
        if self.fail_start {
            Err("injected startup failure".to_owned())
        } else {
            Ok(())
        }
    }

    fn stop(&self) -> Result<(), String> {
        self.events
            .lock()
            .unwrap()
            .push(format!("stop:{}", self.name));
        Ok(())
    }
}

fn id(value: &str) -> ServiceId {
    ServiceId::new(value).unwrap()
}

fn service(
    name: &'static str,
    events: &Arc<Mutex<Vec<String>>>,
    fail_start: bool,
) -> Arc<dyn ServiceLifecycle> {
    Arc::new(MockService {
        name,
        events: Arc::clone(events),
        fail_start,
    })
}

#[test]
fn starts_in_dependency_order_and_stops_in_reverse_order() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();

    runtime
        .register(ServiceRegistration::new(
            id("desktop"),
            vec![id("input"), id("display")],
            vec![],
            service("desktop", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("display"),
            vec![id("platform")],
            vec![],
            service("display", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![id("platform")],
            vec![],
            service("input", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("platform"),
            vec![],
            vec![],
            service("platform", &events, false),
        ))
        .unwrap();

    let order = runtime.startup_order().unwrap();
    assert_eq!(
        order,
        vec![id("platform"), id("display"), id("input"), id("desktop")]
    );
    runtime.start_all().unwrap();
    assert!(runtime.is_ready());
    assert_eq!(runtime.state(&id("desktop")), Some(ServiceState::Ready));

    runtime.stop_all().unwrap();
    runtime.stop_all().unwrap();
    assert!(!runtime.is_ready());
    assert_eq!(
        *events.lock().unwrap(),
        vec![
            "start:platform",
            "start:display",
            "start:input",
            "start:desktop",
            "stop:desktop",
            "stop:input",
            "stop:display",
            "stop:platform",
        ]
    );
    assert_eq!(runtime.state(&id("platform")), Some(ServiceState::Stopped));
}

#[test]
fn rejects_missing_required_dependency() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("desktop"),
            vec![id("input")],
            vec![],
            service("desktop", &events, false),
        ))
        .unwrap();

    assert_eq!(
        runtime.startup_order(),
        Err(RuntimeError::MissingRequiredDependency {
            service: id("desktop"),
            dependency: id("input"),
        })
    );
}

#[test]
fn rejects_dependency_cycles() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![id("display")],
            vec![],
            service("input", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("display"),
            vec![id("input")],
            vec![],
            service("display", &events, false),
        ))
        .unwrap();

    assert!(matches!(
        runtime.startup_order(),
        Err(RuntimeError::DependencyCycle(_))
    ));
}

#[test]
fn missing_optional_dependency_does_not_block_startup() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("shell"),
            vec![],
            vec![id("notifications")],
            service("shell", &events, false),
        ))
        .unwrap();

    runtime.start_all().unwrap();
    assert!(runtime.is_ready());
}

#[test]
fn failed_start_cleans_partial_service_then_rolls_back_dependencies() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("platform"),
            vec![],
            vec![],
            service("platform", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![id("platform")],
            vec![],
            service("input", &events, true),
        ))
        .unwrap();

    assert!(matches!(
        runtime.start_all(),
        Err(RuntimeError::StartFailed { .. })
    ));
    assert_eq!(
        *events.lock().unwrap(),
        vec![
            "start:platform",
            "start:input",
            "stop:input",
            "stop:platform"
        ]
    );
    assert_eq!(runtime.state(&id("input")), Some(ServiceState::Failed));
    assert_eq!(runtime.state(&id("platform")), Some(ServiceState::Stopped));
    assert!(!runtime.is_ready());
}

#[test]
fn duplicate_service_registration_is_rejected() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![],
            vec![],
            service("input", &events, false),
        ))
        .unwrap();
    let result = runtime.register(ServiceRegistration::new(
        id("input"),
        vec![],
        vec![],
        service("duplicate", &events, false),
    ));
    assert_eq!(result, Err(RuntimeError::DuplicateService(id("input"))));
}

#[test]
fn optional_dependency_orders_service_when_present() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("shell"),
            vec![],
            vec![id("notifications")],
            service("shell", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("notifications"),
            vec![],
            vec![],
            service("notifications", &events, false),
        ))
        .unwrap();

    assert_eq!(
        runtime.startup_order().unwrap(),
        vec![id("notifications"), id("shell")]
    );
}

#[test]
fn runtime_cannot_be_restarted_after_shutdown_or_failed_startup() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![],
            vec![],
            service("input", &events, false),
        ))
        .unwrap();
    runtime.start_all().unwrap();
    runtime.stop_all().unwrap();

    assert!(matches!(
        runtime.start_all(),
        Err(RuntimeError::InvalidLifecycleOperation { service, state: ServiceState::Stopped })
            if service == id("input")
    ));
}

#[test]
fn duplicate_dependency_declarations_do_not_corrupt_topological_order() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = AuroraRuntime::new();
    runtime
        .register(ServiceRegistration::new(
            id("shell"),
            vec![id("input"), id("input")],
            vec![id("input")],
            service("shell", &events, false),
        ))
        .unwrap();
    runtime
        .register(ServiceRegistration::new(
            id("input"),
            vec![],
            vec![],
            service("input", &events, false),
        ))
        .unwrap();

    assert_eq!(
        runtime.startup_order().unwrap(),
        vec![id("input"), id("shell")]
    );
}

#[test]
fn service_ids_reject_surrounding_whitespace() {
    assert_eq!(
        ServiceId::new(" input "),
        Err(RuntimeError::InvalidServiceId)
    );
}

#[test]
fn empty_runtime_is_not_ready() {
    let runtime = AuroraRuntime::new();
    assert_eq!(runtime.service_count(), 0);
    assert!(!runtime.is_ready());
}

#[test]
fn empty_runtime_cannot_start() {
    let mut runtime = AuroraRuntime::new();
    assert_eq!(runtime.start_all(), Err(RuntimeError::NoServicesRegistered));
    assert!(!runtime.is_ready());
}
