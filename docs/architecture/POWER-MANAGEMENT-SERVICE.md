<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Power Management Service

**Status:** Core and Fedora logind adapter implemented; D-Bus service and Shell integration pending  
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

The first implementation should be a per-user session service, not a new root daemon. Do not introduce a privileged helper, setuid executable, or broad Polkit rule for these operations. If a future capability demonstrably requires a system service, it needs a separate threat model and narrowly scoped authorization design.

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

1. Add language-neutral Power Management API types to `aurea-desktop-api`, keeping compositor-to-shell interactions separate from the application-facing IPC contract.
2. Define and test the D-Bus introspection XML and error vocabulary.
3. Implement the per-user service and the systemd-logind adapter.
4. Connect Shell confirmation, Launcher actions, accessibility and localized feedback to the same request lifecycle.
5. Package the D-Bus service, activation metadata and policy-safe systemd user unit in the Fedora image.
6. Add integration tests for accepted, denied, cancelled, expired, duplicated and backend-failure requests.
7. Validate on a Fedora 45 session and in the built ISO before describing the feature as operational.

## 9. Current implementation status

The Launcher already emits `PowerActionRequested` for its three controls. Until the authenticated Power Management service and Shell confirmation UI are implemented, the Shell deliberately refuses all power actions; it does not spawn `systemctl` or perform an unconfirmed transition. The language-neutral API now defines stable action and request-state identifiers, plus the permitted request-state transitions. The D-Bus XML includes an explicit confirmation method, but its caller authentication and Shell integration are not implemented yet. The current Shell backend is fail-closed and returns an explicit unsupported error for shutdown, restart and suspend.

The workspace now contains a standalone aurea-power-manager crate. Its domain model, bounded request store, coordinator, backend contract, confirmation-authority contract and fail-closed unavailable backend are split into one-responsibility modules. The core rejects concurrent unresolved requests, scopes reads/cancellation to the originating caller or authorized Shell, expires pending requests, and will not invoke a backend without an authorized Shell confirmation. Lifecycle tests cover these rules.

This is the service core, not yet the complete D-Bus daemon. The workspace now includes a Fedora systemd-logind backend adapter using the system D-Bus through zbus. It maps only the three approved semantic actions to logind methods and requests interactive authorization. It does not invoke `systemctl` or a shell. The backend is synchronous and must be called from a worker/service context, never from the Wayland event loop. The D-Bus service/transport, authenticated Shell confirmation adapter, service activation/unit, and Launcher/OSD integration are still pending. The unavailable backend remains available for tests and fail-closed configurations. These gaps must be closed in the implementation sequence above.

The shared localization module now includes Italian and English power labels, shutdown/restart confirmation prompts, and initial unavailable/pending/cancelled feedback strings. The Shell still needs to consume these strings through the request lifecycle.


### 9.1 Power Manager core module boundaries

The new workspace crate is intentionally split by responsibility:

- `manager.rs`: request orchestration and lifecycle coordination.
- `request.rs`: one request's private state and immutable public snapshot.
- `request_store.rs`: bounded in-memory request retention and expiry.
- `confirmation.rs`: authenticated Shell authority contract.
- `backend/mod.rs`: platform-neutral execution interface.
- `backend/unavailable.rs`: fail-closed backend used until logind integration is installed.
- `error.rs`: typed service failures.

The core has no D-Bus or systemd dependency. Transport adapters must supply authenticated caller identities and a non-permissive confirmation authority; platform adapters must implement the backend contract. The separation is deliberate so neither IPC nor Fedora-specific behavior leaks into application-facing domain logic.


### 9.2 Fedora logind adapter

The `aurea-power-manager` crate now provides `LogindBackend` in its own module. It opens a system-bus connection and maps the stable AureaOS actions to the documented logind Manager methods: `shutdown` → `PowerOff`, `restart` → `Reboot`, and `suspend` → `Suspend`. Each method requests interactive authorization so logind/Polkit remain the final authority. Connection failures and rejected operations are returned as distinct typed service errors. The adapter contains no command execution path.

This adapter is not yet exposed to applications: no D-Bus daemon currently constructs it or authenticates the Shell confirmation channel. Do not package or activate it as a standalone service until those trust-boundary pieces are implemented.
