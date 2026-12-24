<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Runtime Workflow

This document defines the intended runtime workflow. It does not claim that
every stage is already integrated.

## Composition root
The desktop composition root creates the runtime environment. It declares
service registrations, dependencies, configuration sources and lifecycle
policy. It wires services; it does not own their domain state.

A registration should describe service identity and contract version,
required/optional dependencies, configuration and resource needs, startup and
shutdown hooks, readiness/health reporting, and a declared failure policy.

## Startup phases
1. **Platform bootstrap:** establish process environment, logging, config
   paths, system identity and access to required platform facilities.
2. **Runtime composition:** validate service registrations and dependencies;
   reject missing required dependencies and cycles before startup.
3. **Platform acquisition:** start required adapters, acquire resources and
   report observed capabilities.
4. **Domain initialization:** initialize services in dependency order, load
   permitted durable state and register subscriptions.
5. **Readiness:** publish readiness only after mandatory dependencies and
   resources are valid.
6. **Desktop availability:** Shell and applications connect through public
   contracts; presentation never bypasses authorization.

## Request and event path
1. A physical/software event enters through an adapter or public endpoint.
2. The adapter validates and normalizes it into an AureaOS type.
3. The owning service receives the event or request.
4. The service validates identity, lifecycle, capability, policy and authority.
5. The service updates authoritative state or performs the operation.
6. A typed result is returned and relevant state changes are published.
7. Subscribers update read-only projections; they do not become co-owners.

Not every event needs a global router. High-frequency input and rendering may
use bounded direct channels or scoped in-process calls. Ordering and
cancellation semantics remain explicit.

## Shutdown
1. Stop accepting new external work.
2. Notify dependent services and subscribers.
3. Cancel timers, tasks and pending operations.
4. Stop producers and detach subscriptions.
5. Release device, graphics, session and other acquired resources.
6. Persist only state explicitly designated as durable.
7. Mark stopped and release runtime registration.

Shutdown must be idempotent.

## Failure handling
Classify failures as operation, device, adapter, service or runtime failures.
Contain each failure to the smallest safe scope. Restart only when explicitly
safe and when resources can be reacquired without duplicate ownership.

## Current implementation boundary
The repository now includes the first technology-neutral runtime core in
Aurea-Platform/aurea-runtime. It validates service dependencies, calculates a
deterministic startup order, tracks readiness, rolls back partial startup and
stops services in reverse order. Production composition with the existing
desktop service graph, health monitoring, process supervision and restart
policy remain future integration work. The core is deliberately one-shot:
restart is not allowed until services declare safe resource reacquisition.
