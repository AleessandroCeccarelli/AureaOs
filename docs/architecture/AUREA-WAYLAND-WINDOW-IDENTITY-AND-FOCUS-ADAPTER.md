<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wayland Window Identity and Focus Adapter

**Status:** normative implementation contract; adapter not yet implemented.

## 1. Ownership

- aurea-wayland owns Wayland clients, protocol resources, surface identity, role objects and their destruction lifecycle.
- aurea-windowing owns WindowId, mapping/visibility, workspace membership, stacking and the authoritative focused-window identity plus generation.
- The compositor owner thread owns the adapter that correlates the two domains and sequences their transitions.
- Neither Wayland nor Windowing may retain a duplicate owner for the other domain's state. No Wayland resource type may enter the aurea-windowing crate.

## 2. Eligible window identity

A bare wl_surface is not a window. A surface becomes eligible for a WindowId only after a valid supported toplevel role has been assigned and the role-specific lifecycle has reached the point where Windowing registration is permitted.

The adapter must not allocate a WindowId for an unroled surface, popup or subsurface, a surface whose role assignment failed, a surface belonging to a client that is already disconnecting, or a role whose initial configure/acknowledgement lifecycle has not reached the defined registration boundary.

The exact registration boundary must follow the pinned xdg-shell XML semantics. It must not be inferred from wl_surface.commit alone.

## 3. Identity registry

The compositor adapter maintains a private registry with one record per eligible toplevel:

- exact Wayland client identity;
- exact wl_surface resource identity;
- exact xdg_surface and xdg_toplevel role-resource identities;
- the registered WindowId;
- a monotonically increasing adapter-side lifecycle generation;
- the current lifecycle phase (pending configure, mapped, unmapping, destroying).

Resource identities are opaque and scoped to their owning Wayland client. Numeric object IDs must never be treated as globally unique. A lookup must validate both client identity and resource identity.

The registry is the only protocol-to-window identity mapping. It is not a second window manager: it stores correlation and lifecycle phase only, not workspace, stacking, geometry policy or authoritative focus.

## 4. Lifecycle ordering

All operations run on the single compositor owner thread.

1. Client creates wl_surface and xdg role resources: Wayland records protocol ownership; no WindowId is exposed prematurely.
2. A valid toplevel reaches the documented registration boundary: compositor reserves/registers one WindowId and inserts the exact protocol-resource correlation.
3. First map: adapter commits Windowing visibility and publishes the role-to-window association as mapped only after the operation succeeds.
4. Unmap: adapter removes Windowing visibility and focus through Windowing lifecycle operations; protocol resources remain associated while the role remains alive.
5. Toplevel or surface destruction: adapter removes the Windowing record before deleting the correlation record, unless the record was never registered.
6. Client disconnect: all that client's role records are reconciled through the same removal path before client-owned registry entries are discarded.

Every operation must be idempotent for duplicate protocol destruction/disconnect observations. A failed Windowing transition must leave enough registry state to retry or report an explicit teardown failure; it must not silently erase the only correlation record.

## 5. Focus projection

WindowingService::focus_snapshot() is the sole source of policy focus identity and generation. The adapter resolves the focused WindowId through the registry to a currently live, mapped toplevel surface owned by a connected client.

- If resolution succeeds, the Wayland seat adapter applies keyboard focus to that exact surface.
- If the snapshot has no focused window, or the identity cannot be resolved to a live eligible surface, protocol keyboard focus is cleared.
- The adapter must never choose a fallback surface independently of Windowing.
- The adapter tracks the last applied WindowFocusSnapshot and applies only changed generations; it must still reconcile if the associated protocol resource is destroyed or the client disconnects.
- A stale callback may not restore focus: before applying it, compare its captured generation with the current Windowing snapshot on the owner thread.

Protocol seat focus and Windowing policy focus are distinct states. The former is a projection of the latter, not an independent policy authority.

## 6. Failure and disconnect

A client disconnect invalidates every protocol resource identity belonging to that client. The adapter must stop resolving those resources immediately, unmap/remove every registered WindowId through Windowing, clear protocol seat focus if it targeted one of those resources, invalidate any pending focus projection captured against the disconnected client, and retain diagnostic failure information if Windowing cleanup fails.

No peer credentials, client-provided app IDs, surface object numbers or Shell metadata may substitute for server-assigned client/resource identity.

## 7. Text-input separation

This adapter does not authorize text insertion. A WindowFocusSnapshot generation is only one component of a future text target token. The active text-input-v3 resource identity and generation remain separately owned by Wayland and must be revalidated on the compositor owner thread at delivery time.

## 8. Implementation prerequisites and sequence

The current WaylandCoreState only creates wl_surface/wl_region scaffolding and counts commits. The current wl_seat advertises no capabilities. The production compositor runtime does not yet compose WindowingService.

Implementation order:
1. Implement and document the supported xdg-shell role/configure/map/unmap/destroy lifecycle in aurea-wayland.
2. Add server-assigned client lifecycle identity and deterministic per-client resource teardown.
3. Introduce the compositor-owned correlation registry described above.
4. Compose one WindowingService on the compositor owner thread; keep it outside aurea-wayland.
5. Route role lifecycle operations through Windowing and project WindowFocusSnapshot to the Wayland seat.
6. Only after keyboard protocol resources and input delivery are implemented, connect actual seat keyboard focus events.

Do not add a direct dependency from aurea-windowing to Wayland. Do not put WindowingService inside WaylandCoreState. Do not advertise keyboard capability until a complete event path exists.

No build, tests, CI, ISO or hardware verification is authorized during this architecture phase.
