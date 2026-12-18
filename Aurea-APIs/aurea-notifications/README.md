<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# aurea-notifications

Service core of the AureaOS system notifications. Every application publishes through the
`NotificationProvider` contract of `aurea-desktop-api`; this crate is the trusted side that
owns identity, policy, history, lifecycle and presentation hand-off.

One file, one responsibility, one manager:

| File | Responsibility |
| --- | --- |
| `manager.rs` | `NotificationManager`: the only place that ties the parts together |
| `scoped.rs` | `ScopedNotifier`: a provider bound to one producer identity |
| `source.rs` | `NotificationSource`: producer identity and category, assigned by the trusted layer |
| `record.rs` | `NotificationRecord` and its state |
| `history.rs` | bounded history and lookup |
| `rate_limit.rs` | per-producer sliding-window limiter |
| `expiry.rs` | lifetime of a presented notification |
| `ids.rs` | identifier allocation |
| `events.rs` | lifecycle event fan-out |
| `sink.rs` | `PresentationSink`: how Shell/OSD shows and withdraws notifications |
| `clock.rs` | injectable monotonic clock |

## Not here yet

D-Bus transport, caller authentication (the permission broker in `aurea-desktop-api` already has
`AuthorizedNotificationProvider`), the Shell/OSD sink, durable history and quiet-hours scheduling.
The service is in-process and holds history in memory only.
