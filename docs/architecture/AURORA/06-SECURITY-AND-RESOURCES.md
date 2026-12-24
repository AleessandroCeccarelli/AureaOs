<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Security and Resource Ownership

## Security model
AURORA uses least privilege and domain ownership. A service receives only the
resources and authority required for its responsibility. The service that
owns a protected operation checks the request at the point of use.

The Shell, settings UI and application menus are presentation surfaces.
Hiding a button is not authorization.

## Capability-oriented access
A capability describes an operation or resource a component may use. Grants
are explicit, scoped, revocable and auditable. A service validates caller and
grant at use time. A device ID or public API handle is not proof of authority.

## Resource ownership
Resources include device handles, file descriptors, display objects, buffers,
sockets, subscriptions, timers and worker tasks. For each define acquisition
authority, owner, borrow/share/transfer semantics, permitted operations,
cleanup/revocation and behavior on disconnect, crash and shutdown.

Shared resources use explicit ownership or reference semantics. Avoid hidden
global mutable state and implicit lifetime extension.

## Data handling
Persistent settings use validated schemas and atomic writes. Persistent device
identity is privacy-conscious and stable for its intended scope. Runtime IDs
and event sequence numbers are not persistent hardware identities.

Logs contain operational metadata, not passwords, private clipboard contents,
authentication tokens or sensitive payloads.

## Privileged operations
Power actions, device access, credential operations, capture and other
privileged capabilities require explicit authorization at the owning service.
Shared authorization infrastructure may assist, but the domain service
remains responsible for enforcement.

## Fail closed
On authorization uncertainty, reject the operation. On resource ownership
uncertainty, do not release a resource owned by another component. On stale
identity, reject the event. On missing capability, report it unavailable.
