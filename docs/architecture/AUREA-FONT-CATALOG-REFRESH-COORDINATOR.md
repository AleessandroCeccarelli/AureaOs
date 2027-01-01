<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Font Catalog Refresh Coordinator

**Status:** session-owned Linux polling worker integrated; focused verification pending  
**Date:** 30 December 2026

## Ownership

The shared `aurea-font-services` crate now provides
`FontCatalogRefreshCoordinator`. It owns only the state machine that
coalesces inventory invalidations and controls refresh-attempt sequencing.

It deliberately does not own:
- filesystem or Fontconfig watches;
- timers, polling loops, threads or executors;
- platform discovery or font file I/O;
- catalog construction or publication;
- cross-process notification.

The Shell session owns a Linux polling worker under
`runtime/font_catalog`. It samples the bounded Fontconfig user-font inventory
every two seconds, submits changes to this coordinator, waits through the
450 ms quiet period, and invokes `FontServices::refresh_with_source` away
from the render/event path. The monitor is stopped and joined when its
session-owned runtime field is dropped. User font roots are rediscovered for
each inventory sample, including roots created after session startup.

## State and guarantees

- Every invalidation increments a checked request sequence and moves the
  quiet-period deadline forward.
- A worker can claim a due request only when no other refresh ticket is
  in flight.
- A ticket identifies the exact request sequence covered by that attempt.
- An invalidation received while a refresh is running remains pending after
  the older ticket succeeds.
- A failed attempt remains pending and is deferred by one configured debounce
  interval; it is not silently marked complete. If a newer invalidation already
  established a later quiet-period deadline while the attempt was in flight,
  failure cannot shorten that deadline.
- A stale, reused or mismatched ticket is rejected.
- Lock poisoning, deadline overflow and request-sequence exhaustion are
  surfaced as typed errors.
- The debounce interval is supplied by the service composition root. No
  production interval is hard-coded by the shared crate.

The coordinator uses monotonic `Instant` values supplied by its caller. The
worker owns waiting/scheduling and must not block a Wayland frame or event
callback. The existing `FontCatalogStore` remains responsible for serialized
generation allocation and atomic publication of a complete immutable catalog.

## Integration sequence

1. Construct one coordinator with a reviewed service-level debounce interval.
2. On each relevant platform invalidation, call `request_refresh(now)`.
3. The bounded worker reads `next_deadline()`, waits until that monotonic
   deadline, then re-reads the deadline and calls `begin_due_refresh(now)`.
   Re-reading is required because a later notification can move the deadline.
4. If a ticket is returned, the worker performs
   `FontCatalogStore::refresh_with_source`.
5. Call `complete_refresh(ticket, succeeded, now)` with the actual outcome.
6. If a newer invalidation arrived during the attempt, the coordinator leaves
   it pending for a subsequent refresh.

The Shell worker and Fontconfig refresh call are wired into the session.
Before each inventory query, the Linux adapter calls Fontconfig's
`FcInitBringUptoDate`, which asks the library to reload configuration and
font-directory state when its configured rescan interval has elapsed. It does
not force a full rebuild on every poll. Snapshots include canonical path,
face index, file size, modification time, device, inode and change time. This
detects ordinary additions, removals, atomic replacement and in-place updates
even when size and modification time are preserved. It remains metadata-based,
not a cryptographic content identity. Actual detection latency is bounded by
the polling interval plus Fontconfig's configured rescan interval. Native
filesystem notifications remain a possible later optimization.

The platform source validates the opened file descriptor against the path
metadata and checks device, inode, size, change time and modification time
again after the bounded read. A file replaced or modified during ingestion is
rejected rather than published as a potentially inconsistent face. Repeated
identical inventory-scan errors are logged only on transition, preventing a
persistent unavailable directory from flooding the session log.

## Verification status

Focused external unit tests were added for burst coalescing, invalidation
during an active refresh, failed-refresh deferral, single in-flight ownership
and stale-ticket rejection. They have not been executed. No build, rustfmt,
CI, ISO or hardware validation is claimed.


## Current implementation boundary

The Linux worker is integrated into the Shell session and owns one shared
`FontServices` handle plus the single injected `FontconfigCatalogSource`.
It does not create another catalog store or identity registry. Polling,
discovery, font reads and catalog construction occur on the worker thread.
The catalog store remains the sole authority for generation allocation and
atomic publication. Verification has not yet been run; no build or runtime
success is claimed.
