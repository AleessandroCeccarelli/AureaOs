<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Power Management Service

**Status:** Core, Fedora logind adapter, D-Bus session transport, trusted in-process Shell confirmation, compositor confirmation panel, pointer controls and basic keyboard confirmation/cancellation implemented in the KIWI Live-image hook; standalone RPM packaging, complete keyboard accessibility and complete localization pending  
**Initial backend:** Fedora systemd-logind  
**Application transport:** D-Bus session bus

## 1. Purpose

Power management is a shared desktop capability, not a private implementation detail of the Launcher or Shell. AureaOS applications, including third-party applications, must request power transitions through a stable public interface. They must not execute `systemctl`, call systemd-logind directly, or depend on Shell internals.

The first supported actions are:

- `Shutdown` — request system power-off.
- `Restart` — request system reboot.
- `Suspend` — request system suspend.

The public contract describes user intent. It must not expose Fedora commands, systemd unit names, process arguments, or backend-specific details.

## 2. Component boundaries

1. **Applications** call the documented AureaOS D-Bus interface. They are untrusted clients; all arguments and claimed metadata are validated.
2. **AureaOS Power Management service** owns request lifecycle, caller identity, policy checks, duplicate suppression, result reporting and audit logging.
3. **AureaOS Shell** owns the interactive confirmation and feedback experience for the active graphical session. The service never fabricates user consent.
4. **Fedora backend** performs the approved transition through the systemd-logind D-Bus API. The service must not shell out to `systemctl`.
5. **systemd-logind and Polkit** remain the system authority for session and system-level authorization. AureaOS must not bypass or weaken their policy.

The current implementation is an in-process session-bus adapter started by the native Aurea Shell in the logged-in user's desktop process. It is not a separate root daemon, systemd user unit, or privileged helper. Do not introduce a privileged helper, setuid executable, or broad Polkit rule for these operations. If a future capability demonstrably requires a separate service, it needs a separate threat model and narrowly scoped authorization design.

## 3. Public D-Bus contract

Initial well-known name: `org.aureaos.Power1`  
Object path: `/org/aureaos/Power1`  
Interface: `org.aureaos.Power1`

The versioned interface will expose semantic operations rather than command execution:

- `RequestAction(action: s) -> request_id: s`
- `GetRequest(request_id: s) -> state: s, detail: s`
- `ConfirmRequest(request_id: s) -> accepted: b`
- `CancelRequest(request_id: s) -> accepted: b`

The initial action identifiers are the stable lowercase values `shutdown`, `restart`, and `suspend`. Unknown values must be rejected with a documented D-Bus error. The API must never accept an arbitrary executable, command line, systemd unit, or shell fragment.

Only the active AureaOS Shell confirmation flow may approve a pending request. The service must authenticate that confirmation channel independently of caller-supplied metadata; merely claiming a well-known D-Bus name is not sufficient proof of Shell identity. A successful confirmation moves the request to `processing`; it does not itself guarantee that the backend will accept the operation.

The request state machine permits only these transitions:

- `awaiting-confirmation` → `processing`, `cancelled`, `denied`, `failed` or `expired`.
- `processing` → `accepted`, `denied` or `failed`.
- All other states are terminal.

The service will emit a request-state signal so clients can observe transitions without polling. The XML introspection contract is committed alongside the API types; exact D-Bus error names and binding-level behavior must be finalized and tested with the service implementation.

## 4. Request and confirmation policy

- Every request is associated with the D-Bus sender and the active login session; caller-supplied identity is never trusted.
- Requests from applications must pass through Shell-owned confirmation before execution. Shutdown and restart require explicit confirmation; suspend may use the same confirmation policy initially and can be relaxed only by a documented user setting.
- A Launcher click is already an explicit user gesture, but it must still enter the same service request path and receive visible pending, accepted or failed feedback.
- Confirmation is bound to the exact action and request, expires, and cannot be reused.
- Cancellation and dismissal must leave the system unchanged.
- Concurrent or repeated requests must be handled deterministically; the service must not queue multiple power transitions.
- Authorization denial, unavailable logind, disconnected session, timeout and backend failure must be distinguishable to clients without leaking sensitive system details.

The Shell is a confirmation UI, not the authority: the service validates the request and its origin, and systemd-logind/Polkit make the final system authorization decision.

## 5. Backend and portability

The initial Fedora adapter uses the documented systemd-logind D-Bus methods for power-off, reboot and suspend, with interactive authorization requested where appropriate. It must not invoke `systemctl` or construct shell commands.

Keep backend operations behind an internal adapter so a future non-systemd platform can implement the same AureaOS semantic API without changing applications. The D-Bus public contract must remain independent of backend method names.

## 6. Localization and user feedback

Italian and English are the first supported interface languages. Stable action identifiers and D-Bus values remain language-neutral. Visible names, confirmation text, progress feedback and errors are resolved through the shared AureaOS localization layer.

Initial visible labels:

| Identifier | Italian | English |
| --- | --- | --- |
| `shutdown` | Spegni | Shut down |
| `restart` | Riavvia | Restart |
| `suspend` | Standby | Sleep |
| `confirm_shutdown` | Vuoi spegnere AureaOS? | Shut down AureaOS? |
| `confirm_restart` | Vuoi riavviare AureaOS? | Restart AureaOS? |
| `power_unavailable` | Servizio di alimentazione non disponibile | Power service unavailable |

Locale selection must use the existing AureaOS locale preference when available, with the established English fallback. Do not bake translated labels into icon artwork or machine identifiers.

## 7. Security and lifecycle requirements

- Run with the logged-in user's identity and a minimal D-Bus activation environment.
- Do not use root privileges for the session service.
- Do not add blanket Polkit rules or permanent privileged group membership.
- Validate sender credentials and session association using trusted bus/system services.
- Bound request lifetime and memory; clean up completed and expired requests.
- Log request outcomes without recording unnecessary personal data.
- Handle service restart, Shell disconnect and logind disconnect without silently executing stale requests.
- Publish a documented interface version and preserve compatibility for third-party clients.

## 8. Implementation sequence

1. **Implemented:** language-neutral Power Management API types in `aurea-desktop-api`, separate from compositor-to-Shell interactions.
2. **Implemented:** D-Bus introspection contract, sender-scoped request handling and fail-closed public confirmation.
3. **Implemented:** request lifecycle core and Fedora systemd-logind adapter.
4. **Implemented:** trusted in-process Shell confirmation, Launcher request routing, native confirmation panel, pointer controls, basic keyboard confirmation/cancellation and worker-thread backend execution. Full keyboard accessibility and physical interaction validation remain pending.
5. **Current packaging model:** the active Shell starts the adapter in-process; package the native desktop binary and its runtime dependencies. Do not add a separate privileged daemon or systemd user unit for the adapter.
6. **Implemented at source level:** lifecycle and compositor interaction tests run in the workspace CI. End-to-end system-bus/logind behavior still requires validation in the Live image.
7. **Pending:** validate the complete flow in a booted Fedora 45 Live ISO before describing power transitions as operational on the target hardware.

## 9. Current implementation status

The Launcher emits `PowerActionRequested` for its three controls. The active Shell starts the Power1 D-Bus session adapter in-process, retains the private Shell confirmation capability, presents the native Power Confirmation panel, and dispatches approved logind operations on a worker thread. The compositor sends only semantic actions and confirmation intents; it never invokes `systemctl` or performs power transitions itself. The public D-Bus `ConfirmRequest` remains deny-all for untrusted callers. If the system bus or logind is unavailable, desktop startup continues and the Launcher power actions remain disabled. This source path is covered by the current Fedora 45 CI run; physical confirmation and power-transition behavior in the Live ISO remain unverified.

The workspace now contains a standalone aurea-power-manager crate. Its domain model, bounded request store, coordinator, backend contract, confirmation-authority contract and fail-closed unavailable backend are split into one-responsibility modules. The core rejects concurrent unresolved requests, scopes reads/cancellation to the originating caller or authorized Shell, expires pending requests, and will not invoke a backend without an authorized Shell confirmation. Lifecycle tests cover these rules.

The workspace includes a Fedora systemd-logind backend adapter using the system D-Bus through zbus. It maps only the three approved semantic actions to logind methods and requests interactive authorization. It does not invoke `systemctl` or a shell. The backend is synchronous and is dispatched from a dedicated worker thread, never from the Wayland event loop. The `org.aureaos.Power1` session-bus interface derives each external caller from the D-Bus message's unique sender and scopes request reads/cancellation to that sender. Its public `ConfirmRequest` deliberately denies every external caller. Separately, the in-process adapter returns a private, non-serializable `ShellConfirmationHandle` directly to the trusted desktop composition root; the Shell retains this capability and uses it to approve or cancel requests after explicit user interaction. The standalone service entry point remains fail-closed because it does not possess that Shell capability. The Fedora image packages the native desktop binary and runtime dependencies; it does not activate a separate power-manager daemon or user unit.

The shared localization catalogs provide power labels, action-specific confirmation prompts, cancellation text and terminal request-state feedback for all 11 currently translated locales. The compositor receives the active locale through a shared, frame-safe projection. Launcher power symbols are language-neutral and their labels are rendered at runtime; the Power Confirmation surface and initial System Settings scaffold also resolve their visible labels from the active catalog.


### 9.1 Power Manager core module boundaries

The new workspace crate is intentionally split by responsibility:

- `manager.rs`: request orchestration and lifecycle coordination.
- `request.rs`: one request's private state and immutable public snapshot.
- `request_store.rs`: bounded in-memory request retention and expiry.
- `confirmation.rs`: authenticated Shell authority contract.
- `backend/mod.rs`: platform-neutral execution interface.
- `backend/unavailable.rs`: fail-closed backend used by tests and configurations without a platform backend.
- `transport/mod.rs`: external transport boundary.
- `transport/dbus/interface.rs`: D-Bus contract adapter, sender extraction and owner-scoped operations.
- `transport/dbus/server.rs`: session-bus connection, object registration and service-name lifecycle.
- `transport/dbus/shell_handle.rs`: private in-process capability returned only to the trusted desktop composition root; it is never serialized or exposed as a D-Bus method.
- `main.rs`: standalone service process entry point, currently retaining the deny-all confirmation policy.
- `error.rs`: typed service failures.

The domain core has no D-Bus or systemd dependency. The transport adapter obtains the caller's unique D-Bus sender from the message header; it never accepts a caller identity parameter from the client. The public D-Bus interface uses a deny-all Shell authority, so no remote caller can confirm. The adapter can additionally return a private `ShellConfirmationHandle` sharing the same manager state. Its private constructor and non-serializable value form an in-process capability for the desktop composition root; only code holding that value can confirm, read, or cancel on behalf of Shell. The standalone service entry point currently discards this capability and therefore remains fail-closed. Platform adapters implement the backend contract. The separation is deliberate so neither IPC nor Fedora-specific behavior leaks into application-facing domain logic.


### 9.2 Fedora logind adapter

The `aurea-power-manager` crate now provides `LogindBackend` in its own module. It opens a system-bus connection and maps the stable AureaOS actions to the documented logind Manager methods: `shutdown` → `PowerOff`, `restart` → `Reboot`, and `suspend` → `Suspend`. Each method requests interactive authorization so logind/Polkit remain the final authority. Connection failures and rejected operations are returned as distinct typed service errors. The adapter contains no command execution path.

The active desktop does not launch a separate privileged power daemon. `aurea-shell` starts the adapter on a dedicated background thread in the same desktop process and retains the private Shell capability. The standalone `aurea-power-manager` binary remains fail-closed when run without that trusted in-process Shell handle; the public D-Bus confirmation method remains denied to untrusted callers. Fedora image integration is therefore the native desktop binary and its runtime dependencies, not a separately activated system service.

### 9.3 In-process Shell transport integration

The active Shell starts the Power1 session-bus adapter on a dedicated background thread in the same desktop process. The startup path retains the private ShellConfirmationHandle in ShellRuntime, while the D-Bus adapter forwards accepted request snapshots through an in-process channel. The runtime drains that inbox from its normal loop and retains the latest pending request. If the system bus or logind connection is unavailable, desktop startup continues and power actions remain disabled.

The public D-Bus confirmation method remains deny-all for untrusted callers. Only the private in-process Shell capability can approve or cancel a pending request. The logind backend is blocking and is therefore dispatched on a worker thread, never on the Shell event loop. Do not treat receipt of a request as approval.

### 9.4 Explicit approval and worker execution boundary

ShellRuntime now exposes separate operations for inspecting, cancelling and explicitly approving the pending request. Approval starts a dedicated worker thread; the synchronous logind call therefore does not block the Wayland/Shell event loop. The runtime receives the resulting request snapshot asynchronously for later presentation. Cancellation is available only while the request is still awaiting confirmation. These operations are connected to the native compositor-owned confirmation panel. Approval is accepted only from an explicit Confirm control or the panel's Enter/Space keyboard confirmation; cancellation is accepted only from an explicit Cancel control or Escape while confirmation is pending. The worker-thread boundary keeps synchronous logind calls off the Shell event loop. No request is approved merely because it arrived over D-Bus.

### 9.5 Launcher request path and panel state

Launcher power intents are routed into the trusted in-process Shell capability. Shell creates a normal Power Manager request, stores its immutable snapshot, and marks PowerConfirmation as the active desktop panel. Requests arriving over the public D-Bus adapter enter the same pending-request state. The Smithay GLES2/EGL compositor draws a centered, spacious confirmation surface with a large action-specific Microsoft Fluent symbol, a concise action title, request-state feedback, and two explicit buttons: Annulla and the matching action label (Arresta, Riavvia or Sospendi). Pointer hit-testing uses the same 75%-width/62%-height panel geometry and button bounds as rendering, consumes clicks inside the modal, and sends semantic ConfirmPowerRequest or CancelPowerRequest interactions to Shell. While the modal is active, the compositor also consumes keyboard input so it cannot reach the client surface behind the panel: Enter, keypad Enter or Space confirms; Escape cancels a pending request, or dismisses the panel after the request is no longer awaiting confirmation. Shell performs the approved logind operation on a worker thread. This is source and automated-CI validated; Fedora image packaging, complete keyboard accessibility (including focus presentation and navigation), physical interaction validation remains outstanding.

### 9.6 Launcher power-control labels

The Launcher power-control artwork is generated from the retained Fluent SVG masters by `tools/assets/render-launcher-power-actions.sh`. Each control is a theme-aware, language-neutral RGBA symbol. The compositor overlays **Spegni**, **Riavvia**, **Standby**, or the matching active-locale label at runtime. The curated Fluent set has no dedicated suspend glyph, so Standby reuses the neutral Power symbol. The artwork contains only the Fluent symbol; the compositor overlays the localized label at runtime from the active locale catalog. Stable action identifiers remain language-neutral.
