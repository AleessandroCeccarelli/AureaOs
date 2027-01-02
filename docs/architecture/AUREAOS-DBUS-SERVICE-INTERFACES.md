<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS D-Bus Service Interfaces

- Status: partial session implementation; the Shell composes FontCatalog1 and Appearance1 on one Desktop1 connection. This is not yet a complete system-wide service deployment.
- Bus: user session bus.
- Bus name: `org.aureaos.Desktop1`.
- Object path: `/org/aureaos/Desktop1`.
- API version: major 1.
- Transport implementation: partial; the Shell now composes FontCatalog1 and Appearance1 on one Desktop1 session-bus connection.

## 1. Why the session bus

The desktop session bus is the application-to-desktop service boundary. It is available in the Fedora user session and supports asynchronous requests, signals and service activation without creating one custom socket protocol per feature.

The D-Bus connection authenticates the peer at the bus level. AureaOS services must obtain the unique sender name and query trusted bus/OS credentials (UID and PID) before authorizing a request. The service must resolve the installed application identity from trusted system metadata, such as the process' systemd scope or Flatpak application metadata. It must never accept a caller-supplied application ID as proof of identity.

A bus name or UID alone is not a sufficient application identity for persistent grants when multiple applications run under the same user. The runtime identity resolver must bind the caller to the executable/package identity and the active application instance. If the resolver cannot establish that binding, privileged requests fail closed.

## 2. Common rules

- All interfaces are versioned with a major suffix (for example `Notifications1`).
- Every method is asynchronous from the client's perspective.
- Service errors use the `org.aureaos.Error.*` namespace.
- The service derives caller identity from the D-Bus message sender and trusted OS metadata.
- Applications cannot choose their own permission state, notification source identity, timestamps or grant lifetime.
- Sensitive operations require a current capability grant and, where specified, explicit user mediation.
- Revocation takes effect for subsequent operations; long-running operations must re-check authorization at safe boundaries.
- Unknown methods and unsupported required options fail explicitly.
- Service restart and owner changes must be observable; clients must reconnect and refresh state.

## 3. Notification service

Interface: `org.aureaos.Notifications1`.

| Method | Input | Output | Capability |
|---|---|---|---|
| `Publish` | title, optional body, urgency, bounded action list | notification ID | `notifications` |
| `Dismiss` | notification ID | none | owner of notification or trusted shell |
| `SetDoNotDisturb` | mode | none | user settings UI only |
| `GetDoNotDisturb` | none | current mode | none |
| `ClearHistory` | none | none | user settings UI only |

The service assigns producer identity, creation time, grouping and presentation policy. Critical notifications bypass ordinary suppression only according to a system-owned policy; applications cannot mark arbitrary notifications as trusted system alerts.

## 4. Appearance service

Interface: `org.aureaos.Appearance1`.

| Method / signal | Input | Output | Capability |
|---|---|---|---|
| `GetSnapshot` | none | theme, color scheme, palette, form, accessibility flags, resolved typography preference, canonical family and typography generation | none |
| `AppearanceChanged` signal | none | same typed snapshot fields | none |
| `SetUserPreference` | preference key and validated value | accepted/rejected | user settings UI only |

The checked-in introspection mapping is
`Aurea-APIs/aurea-desktop-api/dbus/org.aureaos.Appearance1.xml`.
Typography is carried in this existing interface: preference kind
(`system_default` or `family`), canonical resolved family name and a
monotonically increasing typography generation. Family names are not paths.
`SetUserPreference` uses three input strings: `preference_key`,
`preference_kind` and `family_name`.

For `theme_preference`, the value is exactly `system`, `light` or `dark`
and `family_name` must be empty. For `typography_preference`, the adapter
decodes the latter two fields with the shared
`font_family_preference_from_wire` mapping; `system_default` requires an
empty family name and `family` requires a non-empty family name. Unknown
keys and malformed combinations are rejected. Both mutations require the
shared `AppearanceControl` grant and are persisted by the Shell-owned
AppearanceManager before the canonical snapshot is published. The separate
`appearance.conf` and `typography.conf` stores keep theme and font-family
preferences independently versionable. Palette and form profile remain
read-only while AureaOS ships only one canonical value for each.

The Shell now registers Appearance1 and FontCatalog1 on one Desktop1
session-bus connection. Appearance1 reads are gated by `AppearanceRead`;
preference writes are gated by `AppearanceControl`. This is a composed
session endpoint, not a claim that every application has a completed SDK
bridge or that all system services run behind one cross-process broker.

The installed font inventory is deliberately separate from Appearance.
`org.aureaos.Desktop1.FontCatalog1` is defined in
`Aurea-APIs/aurea-desktop-api/dbus/org.aureaos.Desktop1.FontCatalog1.xml`.
It provides generation-scoped face pages (bounded to 64 records per page), stable face metadata,
`OpenFace` via Unix FD, and catalog-generation invalidation. It must not
expose host font paths or send font bytes as ordinary D-Bus arrays. The Linux
implementation is required to pass a read-only immutable descriptor (sealed
memfd) and enforce bounded requests, response sizes and descriptor quotas.
Neither the catalog authority nor this transport is currently a shipped
runtime service.

Applications may read appearance, typography and catalog state. Ordinary
applications cannot globally change another user's theme, contrast, motion,
transparency or font-family preference.

## 5. Window-management service

Interface: `org.aureaos.WindowManager1`.

| Method | Input | Output | Capability |
|---|---|---|---|
| `RequestWindowCommand` | opaque window handle, command | accepted/rejected | `window-management` |
| `RequestWorkspaceMove` | own window handle, workspace index | accepted/rejected | `window-management` |
| `GetOwnWindows` | none | handles and public state for caller-owned windows | none |

The service resolves window ownership from the compositor's authenticated surface-to-client mapping. A caller cannot operate on another application's windows by guessing a handle. Focus-stealing prevention and activation policy remain shell-owned.

## 6. Credential broker

Interface: `org.aureaos.Credentials1`.

| Method | Input | Output | Capability |
|---|---|---|---|
| `GetPasskeyAssertion` | RP ID, challenge, user-verification policy, mediation | WebAuthn assertion or cancelled/no-credential result | `credential-broker` |

This interface is callable only by trusted WebAuthn clients (initially the approved browser integration), not by arbitrary applications. The trusted client supplies origin context through an authenticated integration channel; the broker verifies the origin/RP relationship and challenge freshness. The broker owns authenticator selection and private key material. It returns only the WebAuthn assertion response required by the relying-party ceremony. Private keys, raw credential databases and unrestricted authenticator access are never exposed.

## 7. Permission broker

Interface: `org.aureaos.PermissionBroker1` on the existing
`org.aureaos.Desktop1` session-bus name and `/org/aureaos/Desktop1`
object path. The introspection contract is
`Aurea-APIs/aurea-desktop-api/dbus/org.aureaos.PermissionBroker1.xml`.

| Method | Input | Output | Authorization |
|---|---|---|---|
| `RequestCapability` | canonical capability ID, `session` or `persistent` scope, bounded purpose | `granted`, `denied` or `requires_user_consent` | authenticated caller; installed manifest declaration and canonical policy |
| `ListOwnGrants` | none | own grant records (opaque decimal ID, capability, scope, session binding and timestamps) | authenticated caller; records filtered by authenticated application ID |
| `RevokeGrant` | opaque decimal grant ID | revoked/not-found | authenticated owner of the grant; user settings uses a separate privileged administration path |

Canonical wire identifiers are provided by
`aurea_desktop_api::application::wire`; unknown capability, scope or
decision identifiers are rejected. A decision response is not an
authorization token: every protected service must independently authenticate
the actual D-Bus sender and re-check the current grant. The XML and mapping contract are implemented, and the Shell now registers
an authenticated PermissionBroker1 adapter on the existing Desktop1
connection. The adapter lives in the dedicated
`Aurea-Shell/aurea-shell/src/runtime/permission_bus/` domain and is composed
by the existing Desktop1 session. It derives identity from the actual unique
D-Bus sender, uses the pidfd-backed resolver, exposes only caller-owned grant
operations, bounds the serialized grant response to the repository ceiling of 4096 records, and delegates
all grant ownership checks to the single session broker. The
application SDK client and production deployment validation remain work.

The permission broker is the only authority for grant creation and revocation. An authenticated notification adapter now demonstrates the intended enforcement pattern: it receives the opaque verified caller context, checks the current `notifications` grant at operation time, and only then delegates to the notification backend. The backend must still enforce notification ownership, producer scoping and rate limits. The same pattern is now represented for window management: the adapter checks the current `window-management` grant before delegation, while the compositor remains responsible for window ownership and focus policy. The shared Rust API now defines `CapabilityRequest`, `PermissionDecision`, `PermissionGrantRecord` and the `PermissionBroker` provider boundary, including an operation-time active-grant check that re-evaluates policy and authoritative storage. The caller context is represented by `AuthenticatedApplication`, whose constructor is restricted to the API crate so ordinary application code cannot manufacture an authenticated identity. The OS-backed bus credential provider, installed-application resolver and Shell consent queue are implemented and composed into the session-wide broker. The notification and appearance adapters already use this identity foundation. The dedicated PermissionBroker1 D-Bus interface and typed application client are implemented; production identity-catalog and lifecycle validation remain outstanding. A caller cannot create a grant by constructing a `PermissionGrant` value locally or by editing its manifest. Persistent grants are bound to an application identity and user profile; session grants expire at logout. The application-facing broker contract retains an app-scoped `end_session` operation, while the separate trusted `PermissionBrokerAdministration` contract now exposes whole-session cleanup across all application IDs. `StorageGrantRepository` performs that cleanup in one bounded transaction, deleting only session-scoped grants bound to the supplied session ID; persistent grants are preserved. `SystemPermissionManager` retains the administration handle and attaches it only to trusted Shell runtime code, not to application-facing D-Bus. `SystemPermissionManager` now resolves the Shell process's own logind session using kernel-derived PID/UID/GID, corroborated process start time and `GetSessionByPID`, and retains that verified session ID. During orderly `ShellRuntime::stop_desktop_session`, the trusted administration handle removes all session-bound grants before being dropped; failure is surfaced. A direct logind `SessionRemoved` subscription is still not implemented, so abrupt/external session termination that bypasses orderly Shell teardown remains a recovery gap. Grant records carry creation, optional expiry and revocation timestamps. Session-scoped records are bound to their originating session; persistent records have no session binding. The shared API defines an application-scoped `GrantRepository` boundary, and the Shell composes `StorageGrantRepository`, `LocalStorageBackend`, `SystemPermissionClock`, `RandomPermissionGrantIdGenerator` and the Shell-owned consent adapter into one session-wide `PermissionBrokerService`. The PermissionBroker1 D-Bus adapter is implemented and registered on the Shell's existing Desktop1 connection. The application SDK is implemented in `Aurea-APIs/aurea-permission-client/`; the broker is currently hosted by the Shell process rather than a separate system daemon. Sensitive grants require an AureaOS-owned consent surface. The `purpose` input is untrusted app-supplied explanatory text and must be visibly labelled as such; it is not a manifest-verified statement. The Shell consent UI must not imply that this text has been validated by AureaOS. Current source provides a bounded Shell consent queue, compositor snapshot publication and typed approve/deny interactions, but no compositor renderer for `permission_consent()` has been found; the end-user prompt is therefore not yet an implemented production surface. Consent entries carry the broker's 120-second deadline and expired entries are removed before the Shell publishes or advances the visible prompt, so a late UI action cannot authorize a timed-out request. During orderly Shell teardown, the runtime uses the verified logind session ID retained at startup to remove all matching session-scoped grants across applications while preserving persistent grants. A direct logind `SessionRemoved` subscription for abrupt or externally initiated session termination remains outstanding.



## 8. Aurea Intelligence application API

Public application interface: `org.aureaos.Intelligence1`.

Bus name: `org.aureaos.Intelligence1`.

Object path: `/org/aureaos/Intelligence1`.

This is an ordinary application-to-service session-bus interface. It is not the privileged host-to-system broker and must not expose system-control methods.

| Method / signal | Input | Output | Capability |
|---|---|---|---|
| `GetCapabilities` | none | supported task IDs, limits and provider availability metadata | authenticated app identity |
| `SubmitRequest` | request ID, task, purpose, typed input, optional provider preference, timeout and output limit | accepted, consent-required (with provider, processing location, retention/training disclosure and data categories) or typed error | `ai-inference` |
| `CancelRequest` | request ID | cancelled/not-found | owner of request |
| `RequestEvent` signal | request ID, event kind, bounded text chunk or typed error | none | owner of request |

The service derives the application identity from the D-Bus message sender and trusted OS installation/process metadata. It ignores any application ID supplied inside the payload for authorization. Every request is checked against the installed manifest, current `ai-inference` grant, user/session binding, policy, rate limits and payload bounds. Remote-provider processing is a separate authorization decision; a local provider must remain usable without a remote-processing grant. User-visible disclosure must identify the provider and remote destination before personal data is transmitted.

### App-owned action and context interface

An application that declares `AiActionProvider` exposes `org.aureaos.AI.Application1` on its own authenticated application bus connection at the documented AI object path. The system resolves that app endpoint from the verified installed application identity; it never trusts a bus name or object path supplied by another application.

| Method | Input | Output | Capability / rule |
|---|---|---|---|
| `InvokeAction` | invocation ID, action ID, typed bounded arguments | completed, interaction-required or rejected | app-owned action; app revalidates user intent and its own permissions |
| `QueryContext` | provider ID, entity type, bounded query, result limit | typed entity records | app-owned context provider; exact user-authorized scope required |

The AI host validates all method arguments against the manifest schema before dispatch. The application validates them again before execution. High-impact actions require confirmation in the owning app/system flow; model output is never a confirmation. The app cannot register new capabilities or alter its installed manifest at runtime. Descriptor changes require a validated manifest update and renewed permission review where the data flow or risk changes.

### Privileged host-to-system boundary

The public `org.aureaos.Intelligence1` interface is deliberately distinct from the host's privileged system-control channel. The host-to-broker interface must use a separately protected local endpoint with dedicated service identity, kernel peer authentication and SELinux allow-listing as defined in [Aurea AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md). Do not expose the privileged broker on the ordinary application session bus and do not reuse `org.aureaos.Desktop1` as a privileged shortcut.

The public application interface must not provide arbitrary shell execution, raw screen capture, ambient microphone access, Wallet/credential access, provider credentials or direct OS-control methods. System control remains a separate capability flow with its own broker authorization and user consent.

## 8.1 Desktop context-menu request and reply

Interface: `org.aureaos.Desktop1.ContextMenus1`.

Bus name and object path: `org.aureaos.Desktop1` and
`/org/aureaos/Desktop1`, respectively.

This interface presents an application-owned context menu through the
AureaOS shared menu presentation path. It is not a desktop-background menu
request and must not cause the compositor to inspect application surfaces,
text selections, file paths or private application state.

| Method / signal | Input | Output | Capability / rule |
|---|---|---|---|
| `PresentContextMenu` | global logical anchor (signed x/y), ordered primary command IDs, ordered section records (section kind plus ordered command IDs and enabled flags) | opaque request token, accepted/rejected | authenticated caller; no additional capability grant for presentation |
| `DismissContextMenu` | opaque request token | dismissed/not-found | owner of request |
| `ContextMenuCommandSelected` unicast signal | opaque request token, selected command ID | none | sent only to the unique D-Bus sender that created the request |
| `ContextMenuDismissed` unicast signal | opaque request token, dismissal reason | none | sent only to the unique D-Bus sender that created the request |

The service derives the application identity from the incoming D-Bus message
sender and trusted OS metadata. There is no caller-supplied application ID
field. The service validates the model before presentation: the menu must
contain 1–15 commands in total, command IDs must be unique, section kinds and
command IDs must be recognized, coordinates must fit the supported logical
coordinate range, and all strings/arrays must be bounded. A disabled command
must never be emitted as selected.

The service stores the request owner as the unique D-Bus sender plus the
resolved application identity and active session. Request tokens are opaque,
unpredictable, short-lived correlation identifiers; they are not authorization
credentials. The service allows only one active context-menu request per
application instance unless a future version explicitly defines concurrent
menus. A new request replaces the previous request from that same owner.
Disconnect, owner loss, session end or explicit dismissal invalidates the
request and releases its presentation state.

Command selection is delivered as a unicast signal addressed to the exact
unique sender that submitted the request; it must not be broadcast to the
session bus. Before delivery, the service verifies that the request remains
active, the selected command belongs to its model and its state is Enabled.
The receiving application must still revalidate its current selection,
target identity, permissions and service availability before acting. Menu
visibility and the enabled bit are presentation hints, never authorization.

The checked-in introspection contract is
`Aurea-APIs/aurea-desktop-api/dbus/org.aureaos.Desktop1.ContextMenus1.xml`.
Its concrete method signature is:

- `PresentContextMenu(i anchor_x, i anchor_y, a(sb) primary_items, a(sa(sb)) sections) -> s request_token`.
- `DismissContextMenu(s request_token) -> b dismissed`.
- `ContextMenuCommandSelected(s request_token, s command_id)` signal.
- `ContextMenuDismissed(s request_token, s reason)` signal.

The canonical exhaustive Rust mapping is exposed by `aurea_desktop_api::menu_wire` through `menu_command_wire_id`, `menu_command_from_wire_id`, `context_menu_section_wire_id` and `context_menu_section_from_wire_id`. D-Bus adapters must use these functions rather than maintaining a second mapping table.

Each command tuple contains a stable wire command ID and an enabled boolean.
Each section tuple contains a stable section-kind ID and an ordered array of
command tuples. Wire IDs are lowercase snake_case derived from the semantic
Rust variants (for example `delete_to_trash`, `open_terminal_here`,
`surface_actions`, `text_editing`); they are protocol identifiers, not
localized labels. The XML signature does not encode the unicast destination:
the service implementation must set the signal destination to the exact
unique sender recorded with the request. The service must reject malformed
UTF-8, unknown IDs, duplicate command IDs across the entire model, empty
models, more than 15 commands, unbounded arrays/strings and coordinates
outside the supported range before allocating presentation state.

The wire representation is a versioned D-Bus mapping of the shared Rust
`ContextMenuModel`, `MenuCommand` and `ContextMenuSectionKind`
contracts. It must not serialize Rust memory layout or expose compositor
internal structs. Unknown required command IDs or section kinds fail with
`org.aureaos.Error.InvalidRequest`; incompatible major versions fail with
`org.aureaos.Error.IncompatibleVersion`. The concrete D-Bus signature,
request-token generator, service implementation, unique-sender unicast
delivery, compositor presentation adapter and application SDK binding remain
implementation work. This proposal does not claim that context menus are
available over D-Bus today.

## 9. Error names

The first implementation should provide stable errors:

- `org.aureaos.Error.AccessDenied`
- `org.aureaos.Error.InvalidRequest`
- `org.aureaos.Error.NotFound`
- `org.aureaos.Error.NotAvailable`
- `org.aureaos.Error.RateLimited`
- `org.aureaos.Error.UserCancelled`
- `org.aureaos.Error.IncompatibleVersion`

Error messages must not disclose secrets, private credential metadata or another application's identity.

## 10. Implementation sequence

1. Implement and harden the shared D-Bus service bootstrap and interface registration; the first Shell composition now hosts FontCatalog1 and Appearance1 on one connection.
2. Implement trusted caller identity resolution from bus credentials and OS application metadata.
3. Implement the permission broker before exposing privileged service methods.
4. Implement Notifications and Appearance read APIs.
5. Connect Window Manager requests to compositor-owned window state.
6. Implement the Desktop context-menu request/reply flow, including request ownership, unicast command delivery and compositor presentation.
7. Implement browser-only passkey mediation after the browser trust channel and origin validation are defined.
8. Implement the public Aurea Intelligence application API separately from its privileged host-to-system broker.
9. Add service activation, lifecycle recovery, audit events and conformance tests.

This document defines the first interface contract. It does not claim that any D-Bus name, object, method or service is currently available at runtime.

## 11. Linux session-bus credential adapter — implementation status

The trusted Linux adapter
`Aurea-Platform/aurea-security/src/linux/session_bus_credentials.rs`
implements `BusCredentialProvider` using the user session bus and the
standard D-Bus daemon methods `GetConnectionUnixUser` and
`GetConnectionUnixProcessID`. It accepts only a syntactically valid unique
sender name, obtains both values from the bus daemon, and rejects a zero PID.
The adapter owns its session-bus connection and is intended to run on a
dedicated trusted-service worker.

This adapter supplies only UID/PID credentials. It does not identify an
installed application, prove package provenance, pin process lifetime with
pidfd, establish the logind session, or authorize a capability. The existing
`AuthenticatedCallerResolver` must still combine it with trusted session
and installed-application resolvers; the Permission Broker must still check
the current grant at operation time.

The Linux logind peer-session provider and process-attribution resolver
already provide the next injected boundaries. The production Fedora
application catalog remains unavailable until the canonical installer
manifest format and RPM/Flatpak provenance backend are implemented. Until
that gate is met, the full caller identity chain must remain fail-closed and
must not be enabled as production application authorization.

No D-Bus daemon integration test, Cargo test, formatting, build, cargo check,
CI or ISO validation is claimed by this source change.

The new `LinuxSessionBusCallerResolver` composes the bus credential provider
with the existing procfs process identity resolver, logind session provider
and installed-application resolver. It cross-checks the bus UID against the
kernel-visible effective UID, derives GID and process start time from procfs,
and queries the same unique sender again after the procfs snapshot. If the
sender disappeared or its credentials no longer match, resolution is denied.
The final Unix caller resolver then brackets the logind and installed-app
lookups with process-instance checks and re-collects application evidence.

This is still not a production-ready authorization chain: the process is not
pinned with pidfd, and the trusted Fedora RPM/AureaOS manifest catalog is not
implemented. The resolver can be composed only with an authoritative
fail-closed catalog. It must not be wired to a permissive path-based catalog
or exposed as production authorization before those gates are satisfied.

## 12. Shared authenticated D-Bus permission gate

The Linux platform layer now exposes
`AuthenticatedDbusPermissionGate` from
`Aurea-Platform/aurea-security/src/linux/dbus_permission_gate.rs`.
It reads the unique sender exclusively from the incoming zbus message
header, resolves that sender through `LinuxSessionBusCallerResolver`, and
passes the resulting opaque `AuthenticatedApplication` to the existing
`PermissionBroker`.

The gate provides three deliberately separate operations:

- `request_capability`: verifies the installed manifest declaration and
  delegates policy, consent and grant creation to the authoritative broker.
- `authorize`: re-resolves the sender for each protected operation, checks
  the trusted manifest declaration and calls `has_active_grant` against
  current broker state. It returns an operation-scoped caller context; the
  service must not cache it as an authorization token.
Session-grant cleanup remains outside this application IPC gate and
belongs to the trusted logind/session lifecycle adapter. An application
cannot use an ordinary D-Bus method to trigger lifecycle cleanup.

Identity failures, missing declarations, missing grants, explicit broker
denials and broker/storage failures remain distinct outcomes. No caller
identity or grant result is accepted from application payload data.

This is the shared authorization adapter, not yet a running D-Bus service.
It still depends on a production trusted installed-application catalog,
approved durable grant storage, a trusted consent surface and pidfd-backed
process lifetime hardening. Do not expose protected methods until those
dependencies are composed and verified on Fedora 45.
