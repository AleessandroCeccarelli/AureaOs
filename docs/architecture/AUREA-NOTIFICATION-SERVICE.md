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

## Transport (implemented)

The Shell owns one `NotificationManager` per session and exposes it on the session D-Bus as the standard `org.freedesktop.Notifications` (spec 1.2), so every application, Flatpak included, notifies through the usual Linux channel. Module: `aurea-shell/src/notification_bus/`.

- **Mapping.** `Notify` is translated into a `NotificationRequest`: markup stripped, title ≤ 256 and body ≤ 2048 characters, at most 4 labeled actions, `urgency=2` downgraded to Normal for apps, category hint mapped only to Communication/Download/General, timeout mapped to a lifetime.
- **Identity.** The sender is resolved from the bus connection through the Linux session-bus caller resolver of `aurea-security`; if it cannot be verified the call is served under a shared "unverified" identity with its own rate limit.
- **Ids.** Numeric freedesktop ids are bound to their owner: only the owner can replace or close a notification.
- **Signals.** `NotificationClosed` (1 expired, 2 dismissed) and `ActionInvoked` are emitted from lifecycle events.
- **Capabilities.** `body` and `actions` only.

## Not implemented yet

The Shell/OSD presentation sink, the notification center UI, durable history, quiet-hours scheduling, localization of notification text and grouping. Notifications are received and stored but **not displayed yet**: the presentation sink is still a null sink. History lives in memory only.

## First producer: Aurea Terminal

Aurea Terminal reports commands that ran 10 seconds or longer and ended while its window or tab was not being watched, through `NotificationProvider` only (it does not depend on this crate). The Terminal view accepts an optional provider; **none is connected yet**, so no notification appears today. See [Aurea Terminal](../apps/aurea-terminal/README.en.md).

## Roadmap

The Terminal block is completed first; the system notification block then resumes: the transport is done; the presentation sink (toasts/OSD) and the notification center are next.
