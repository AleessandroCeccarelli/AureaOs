<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Notification Service

**Status:** core implemented in source and unit-tested; not integrated with any producer, transport or Shell presentation  
**Reviewed:** 18 December 2026  
**Crate:** `Aurea-APIs/aurea-notifications`  
**Italian counterpart:** [Servizio notifiche AureaOS](../it/ARCHITETTURA-SERVIZIO-NOTIFICHE.md)

## Decision

System notifications are one shared service. Every application, first-party or third-party, publishes through the `NotificationProvider` contract in `aurea-desktop-api`; no application draws notification surfaces, keeps its own notification history or implements its own Do Not Disturb. This follows the platform rule that notifications, appearance, accessibility and permissions are shared platform experiences.

## Responsibilities

The contracts (request, urgency, category, lifetime, actions, delivery policy, lifecycle events, `NotificationProvider`, `NotificationCenterProvider`) live in `aurea-desktop-api`. The crate `aurea-notifications` is the trusted implementation behind them. One file, one responsibility, one manager:

| File | Responsibility |
|---|---|
| `manager.rs` | `NotificationManager`: the only place that combines identity, policy, rate limit, history, expiry, events and presentation |
| `scoped.rs` | `ScopedNotifier`: a provider bound to one producer identity; an application can publish and dismiss only as itself |
| `source.rs` | `NotificationSource`: producer id and category assigned by the trusted layer; the system identity cannot be claimed by an application |
| `record.rs` | `NotificationRecord` and its state (active, dismissed, expired, actioned) |
| `history.rs` | bounded in-memory history |
| `rate_limit.rs` | sliding-window limit per producer (the system principal is exempt) |
| `expiry.rs` | on-screen time by urgency and requested lifetime; critical notifications stay until dismissed |
| `ids.rs` | opaque, unique identifiers |
| `events.rs` | lifecycle event fan-out; events carry metadata only |
| `sink.rs` | `PresentationSink`: how Aurea System OSD in the Shell shows and withdraws notifications |
| `clock.rs` | injectable monotonic clock |

## Behavior

- **Policy.** `NotificationPolicy` from the API decides per notification: present, keep in the center only, or suppress. Critical notifications bypass Do Not Disturb. Only notifications the policy lets through reach the presentation sink; the others stay in the center history.
- **Ownership.** Only the producer or the system can dismiss a notification. Action identifiers are validated against the original notification; applications never supply a callback or command.
- **Locking.** State changes happen under one lock; the sink and event subscribers are called after it is released.
- **Authorization.** The permission broker adapter `AuthorizedNotificationProvider` already exists in `aurea-desktop-api`; binding an authenticated caller to a `ScopedNotifier` belongs to the future transport.

## Not implemented yet

D-Bus transport and caller authentication wiring, the Shell/OSD presentation sink, the notification center UI, durable history, quiet-hours scheduling, localization of notification text and grouping. The service is in-process and its history lives in memory only.

## First producer: Aurea Terminal

Aurea Terminal reports commands that ran 10 seconds or longer and ended while its window or tab was not being watched, through `NotificationProvider` only (it does not depend on this crate). The Terminal view accepts an optional provider; **none is connected yet**, so no notification appears today. See [Aurea Terminal](../apps/aurea-terminal/README.en.md).

## Roadmap

The Terminal block is completed first; the system notification block then resumes with the transport, authentication binding, Shell sink and notification center.
