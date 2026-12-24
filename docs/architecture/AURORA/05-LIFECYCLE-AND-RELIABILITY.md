<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Lifecycle and Reliability

## Service lifecycle
Every service defines explicit transitions:
- **Created** — configuration and dependencies are known.
- **Starting** — required resources are being acquired.
- **Ready** — the public contract can be honored.
- **Degraded** — available with documented reduced capability.
- **Stopping** — new work is rejected and existing work is cancelled/drained.
- **Stopped** — resources and subscriptions are released.
- **Failed** — the service cannot safely continue.

Domains may specialize these states, but readiness, shutdown and failure
semantics remain observable.

## Resource lifecycle
Every resource has one authoritative owner, a documented transfer rule,
bounded lifetime, cleanup for success/failure/cancellation/hot-unplug, and
stale-event handling after reconnection. A reusable slot or handle is never a
durable identity.

## Hotplug and reconnection
Disconnect invalidates the current runtime instance. Pending events stamped
with the old instance are rejected. Reconnection creates a new generation
even when the physical device is unchanged. Device-specific cleanup must not
cancel unrelated devices.

## Failure containment
A failed optional adapter must not take down unrelated services. A required
dependency failure blocks only dependent services unless a safety invariant
requires a wider shutdown. Diagnostics identify service, lifecycle phase,
resource context and failure category without logging secrets or private data.

## Reliability requirements
Idempotent start/stop, bounded queues and background work, explicit timeout
and cancellation, no blocking on latency-critical paths, no stale callbacks
after teardown, no duplicate ownership after restart, and deterministic
lifecycle/failure tests.

These are architectural requirements, not proof that a complete generic
supervisor or automatic restart framework is already implemented.
