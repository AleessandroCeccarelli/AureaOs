<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Interoperability Contract

## Purpose

AureaOS owns its desktop experience and implementation, but it must not invent a private replacement for every desktop convention. Applications should behave predictably when installed, launched, opened from files, granted permissions, or asked to display notifications.

This document defines the interoperability direction for AureaOS. It is an architecture contract and roadmap, not a claim that every item is already implemented.

## Compatibility principle

- Keep AureaOS visual identity, shell, settings, and first-party applications independently designed.
- Prefer established Linux desktop specifications for application metadata, MIME handling, notifications, sandbox integration, and user directories.
- Use documented, versioned APIs for AureaOS-specific capabilities.
- Do not require applications to depend on private shell internals.
- Do not claim compatibility with X11 or XWayland: AureaOS targets a native Wayland session.
- Evaluate application compatibility by actual runtime and graphics requirements, not by the presence of an application in Flathub alone.

## Linux desktop interoperability

The project should implement and test relevant freedesktop.org/XDG specifications where they fit the product:

| Area | Interoperability target | AureaOS responsibility |
|---|---|---|
| Application launch | Desktop Entry specification | Discover, validate, launch and manage installed applications |
| File associations | Shared MIME-info database and desktop entry MIME declarations | Predictable open-with selection and default application management |
| User folders | XDG Base Directory and user-dirs conventions | Respect user data/config/cache locations and localized standard folders |
| Notifications | Desktop Notifications specification | Present consistent notifications with actions and replacement semantics |
| Sandboxed applications | XDG Desktop Portal interfaces | Permission-mediated access to files, screenshots, screen-cast streams, notifications and other supported capabilities |
| Application metadata | AppStream metadata | Populate the store with accurate names, icons, summaries, categories, licenses and release information |
| Autostart | XDG Autostart specification | Apply explicit user and system startup policy |
| Icons | Freedesktop icon naming/theme conventions where applicable | Provide AureaOS artwork while retaining predictable icon lookup and fallbacks |

AureaOS must consult the current specification and the actual toolkit/runtime behavior before implementing each integration. Freedesktop specifications are interoperability specifications, not a guarantee that every desktop implements every interface identically.


## AureaOS system API boundary

AureaOS-specific capabilities must be exposed through documented contracts rather than private compositor or shell internals. The API has distinct layers:

- **Desktop component contracts:** `Aurea-APIs/aurea-desktop-api` contains technology-independent Rust contracts shared by AureaOS components. Its `input` module owns keyboard layouts, pointer preferences, device capabilities and optional peripheral-extension metadata. Its `appearance` module exposes the system theme, resolved color scheme, accessibility appearance preferences and semantic color-token identifiers.
- **Human Interfaces:** `Aurea-Design/design-system/tokens/index.css` remains the canonical source of visual values. The future native UI library consumes those tokens and provides reusable controls, typography, spacing, icons and interaction patterns. Applications must not copy palette values or invent a parallel AureaOS theme.
- **Native AureaOS applications:** first-party applications should use the shared Rust contracts and Human Interfaces library rather than depending on compositor implementation types.
- **Sandboxed and third-party applications:** use standard Wayland protocols and XDG portals/settings interfaces for the capabilities they support. AureaOS-specific cross-process APIs require a documented, versioned and permission-controlled service boundary; the transport and complete application SDK remain design work.

Input privacy is part of this boundary. Applications receive normal keyboard and pointer events for their own focused Wayland surfaces. They do not receive unrestricted global keystrokes, typed text or raw pointer streams. Global shortcuts, device inventory, layout changes and privileged hardware configuration belong to trusted system services and require the appropriate authorization.

A manufacturer extension is optional and additive: standard keyboards and mice must remain fully useful without it. Extensions may expose only capabilities verified for the connected device, and they must run outside the compositor with explicit permissions. A vendor or product identifier is a matching hint, not proof that a proprietary feature is supported.

The current Rust contracts are foundations, not a complete application-facing IPC implementation. A capability is not supported merely because its type exists; its provider, authorization, persistence where required, failure behavior and integration tests must also exist.

## Flatpak and portals

Flatpak applications are expected to use the portal model for supported desktop integration. AureaOS must provide a portal backend appropriate to its shell and compositor, or clearly report unsupported portal interfaces.

The portal boundary is a security boundary:

- Grant the narrowest capability needed for the requested operation.
- Make user consent explicit for sensitive access.
- Do not silently turn portal requests into unrestricted host filesystem access.
- Preserve document-portal file descriptors and grants according to the portal contract.
- Treat application-provided metadata and request parameters as untrusted input.
- Test denial, cancellation, revocation, and application exit paths, not only successful access.

AureaOS must not advertise a portal interface as supported until its behavior and security properties are implemented and tested.

### Screenshot and screen-cast portal requirements

The portal backend is the supported integration boundary for sandboxed applications requesting screenshots or screen recording.

- Implement the XDG Screenshot and ScreenCast interfaces according to their published versions and request/response contracts.
- Present a system-controlled source picker; applications must not silently choose arbitrary screens or windows.
- Scope each grant to the requested operation, source and session. Treat screenshot, screen video, microphone and system-audio permissions as distinct capabilities.
- Return only the streams, file handles or results authorized by the portal contract. Do not expose unrestricted compositor buffers or host filesystem paths.
- Support cancellation, denial, session closure, application disconnection and permission revocation.
- Report unsupported source types or options honestly. Do not advertise area selection, cursor modes, persistence or audio capture unless each is implemented and tested.
- Use the document portal or an equivalent user-mediated destination flow for sandboxed output files.

The portal's screen-cast video stream does not by itself grant system-audio or microphone access. Audio capture must follow a separate PipeWire permission and routing path.

### Familiarity across operating systems

Continuity with Windows and macOS is a product-level behavior goal, not a promise to reproduce their private APIs or internal design.

AureaOS should provide familiar workflows for:

- Keyboard navigation, focus, shortcuts, copy/paste, selection and drag-and-drop.
- Window move, resize, minimize, maximize, close, switching and workspace navigation.
- File opening, saving, renaming, moving, trashing and choosing default applications.
- Device connection, display arrangement, audio selection and removable media.
- Application installation, updates, permissions and uninstall.
- Accessibility, text scaling, keyboard alternatives and clear system feedback.

Where Linux already has an established convention, AureaOS should prefer that convention over a proprietary behavior that makes third-party applications harder to integrate.

## Wayland and graphics boundary

Native Wayland is the supported desktop protocol. Applications that require X11/XWayland are outside the initial compatibility target and must not be represented as supported.

OpenGL ES through EGL is the exclusive AureaOS compositor rendering path. Third-party applications may have their own graphics requirements; compatibility must be assessed and documented per application/runtime. Application graphics requirements do not change the compositor's rendering architecture.

## Implementation order

1. Complete technology-independent desktop API contracts and their focused tests.
2. Implement trusted system providers for input-device inventory, keyboard layouts, pointer settings and appearance preferences.
3. Define the versioned application-facing service and permission boundary.
4. Application discovery and Desktop Entry validation.
5. MIME database integration and default application selection.
6. XDG user directories and file-manager integration.
7. Notifications and action handling.
8. Flatpak integration and the portal interfaces required by the first-party shell.
9. AppStream metadata ingestion for the software store.
10. Autostart policy and user-visible controls.
11. Accessibility and keyboard workflow audits across the shell.

Each integration must have a small owner module, a documented contract, focused tests, and an explicit implementation-status label. Avoid one large "desktop integration" module that owns unrelated specifications.

## Acceptance criteria

An integration is not complete merely because it compiles. It must demonstrate:

- Valid and invalid input handling.
- Permission denial and failure behavior.
- Predictable interaction with third-party clients.
- Correct lifecycle handling, including disconnect, restart and removal.
- Tests for its public contract.
- Clear user-facing behavior and documentation.
- No hidden dependency on X11, XWayland, legacy desktop OpenGL or another desktop environment. The compositor's approved Smithay GLES2/EGL renderer is an explicit platform dependency.

## References

- [freedesktop.org specification repository](https://specifications.freedesktop.org/)
- [freedesktop.org interoperability specifications overview](https://wiki.freedesktop.org/www/Specifications/)
- [Flatpak documentation](https://docs.flatpak.org/)
- [XDG Desktop Portal documentation](https://flatpak.github.io/xdg-desktop-portal/)

## Shared system capabilities and application experience

The macOS-inspired continuity goal is an architectural requirement: first-party applications must reuse the same system capabilities and Human Interfaces components. A feature must have one authoritative provider and one public contract; applications must not maintain private copies of system state or implement competing versions of the same behavior.

### Responsibility split

- **Aurea Desktop API** defines technology-independent contracts, stable identifiers, request/response types, capability descriptions and error semantics. It must not depend on the compositor, Shell, a UI toolkit, a transport implementation or a provider SDK.
- **AureaOS system services** own runtime behavior, shared state, persistence where appropriate, lifecycle, policy and permission enforcement. A service may have a small core crate and separate platform adapters; unrelated capabilities must not be collected into one daemon or giant module.
- **AureaOS Human Interfaces** owns visual and interaction consistency: design tokens, typography, icons, controls, focus behavior, accessibility semantics, motion and reusable presentation components. It consumes API contracts; it does not become the authority for system state.
- **Aurea Shell and Compositor** provide trusted desktop presentation and input integration. They must call service contracts rather than becoming the only implementation of a capability.
- **Applications** consume the public contracts and shared UI components. They must not call private Shell/Compositor internals or recreate service-owned catalogs, preferences and policy.

### Shared capability families

The following families are the intended common platform surface. This list defines ownership and direction; it does not claim that every provider or application-facing transport is already implemented.

| Capability family | Shared system responsibility | Application-facing behavior |
|---|---|---|
| Text services | Focus-aware text insertion, composition and input-method lifecycle | Request insertion only into an explicitly authorized active target; never expose global typed text |
| Emoji and symbols | One catalog, localized search metadata, variants, recents and selection | Search/select through the same catalog; an application may receive a selected value or request authorized insertion |
| Clipboard | System clipboard ownership, MIME offers, history policy and permission boundaries | Read/write through the active user's authorized clipboard contract; no unrestricted keylogging or clipboard scraping |
| Appearance | Authoritative theme, color scheme, semantic tokens, text scale and accessibility preferences | Subscribe to coherent changes and use shared semantic tokens rather than hard-coded palettes |
| Notifications | Notification lifecycle, grouping, actions, replacement and user policy | Submit structured notifications and receive only permitted action results |
| Accessibility | Shared preferences, semantic conventions and assistive-service integration | Expose accessible controls and consume system accessibility settings |
| Media and capture | Shared media capabilities and separately authorized capture sessions | Query supported formats/capabilities and request scoped operations |
| Application integration | App identity, launch, file associations and portal grants | Use standard desktop metadata and permission-mediated operations |

### Clipboard contract

The public Rust contract lives in `aurea-desktop-api::clipboard`. It defines MIME-typed offers, opaque offer generations, explicit read/write permission states, typed failures, bounded incremental read streams and cooperative cancellation. Payload bytes are never included in clipboard snapshots or diagnostic metadata.

The in-process `aurea-clipboard` provider owns the active offer, source lifetime, per-client read/write grants and transfer registry. MIME validation accepts both structured MIME identifiers and legacy selection atoms such as `UTF8_STRING`, `STRING` and `TEXT`. These legacy atoms are accepted at the protocol boundary for clients that use them; they do not imply XWayland support, which is outside the AureaOS compatibility target. The compositor maps each live Wayland `ClientId` to an opaque provider-issued `ClipboardClientId`, registers it on first use and revokes its capability when the Wayland client disconnects. The Smithay selection hook authorizes every receive request and routes clipboard reads through the provider rather than forwarding file descriptors directly to source clients. A private Unix stream connects each native source to a bounded worker; a second off-loop relay writes the authorized stream to the requesting client's fd. Replaced, cleared, dead or revoked sources invalidate their offer generation; active reads are cancelled before source teardown.

Transfers use chunks no larger than 64 KiB, a bounded queue of eight chunks, a maximum of eight concurrent read workers, a 256 MiB total payload limit, a 30-second no-progress timeout and an explicit capacity error when all eight worker slots are occupied. Producers apply cancellable backpressure; consumers and nonblocking fd relays run off the graphical event loop. Dropping a read stream cancels its producer, including when a destination stops reading. Completion, failure, stale offers, source teardown, client disconnect and permission revocation are explicit.

#### Universal application availability

Basic copy/paste is a Wayland desktop capability, not an Aurea Terminal feature and not an Aurea-only IPC feature.

- **Every native Wayland application** uses the standard `wl_data_device` selection flow. The compositor maps the owning and receiving Wayland clients to provider-issued Clipboard client handles, and the one `ClipboardService` mediates offers, MIME representations, transfer limits, cancellation and per-client policy. Applications do not need to link to `aurea-clipboard`, know the Unix socket path or register with a private AureaOS catalog to exchange ordinary clipboard data.
- **Flatpak applications** use the same Wayland path when their sandbox grants access to the session Wayland socket. The ordinary clipboard selection protocol is not replaced by a private Flatpak API, and a portal is not a prerequisite for basic copy/paste. XDG portals remain the boundary for portal-defined, user-mediated capabilities; they must not be invented as a second clipboard implementation.
- **First-party AureaOS applications** use the same Wayland path for ordinary copy, cut and paste. Their text controls must implement the familiar editing semantics: left-button drag selects text, Ctrl+C/Ctrl+X/Ctrl+V operate on the focused editable control, and the control's context menu exposes Copy/Cut/Paste with correct enabled states. Cut is an application editing operation (publish the selected representation, then delete the selected text only after a successful copy); the compositor must never delete application content.
- **The shared Aurea application API** is for transport-neutral typed access and AureaOS-specific capabilities that ordinary Wayland selection does not provide, such as permission-scoped history listing/restoration. It must wrap the same authoritative service and never become a parallel clipboard owner. Its authenticated Unix IPC is optional for basic interoperability and must not be a gate for standard Wayland clients.
- **X11/XWayland-only applications** are not part of the initial compatibility target. Supporting legacy MIME atoms does not add XWayland support. Compatibility must be stated honestly rather than promising every RPM or Flathub package will run.

The normal application path is therefore: application toolkit/text control → `wl_data_device` → Smithay selection adapter → `ClipboardService` → receiving application's `wl_data_device`. The system history panel and trusted system controls may use the in-process provider contract. A future Aurea application SDK may wrap the public contract and service-specific operations, but it must not be required for ordinary third-party copy/paste.

#### Required application integration

The remaining work is not to write a Clipboard implementation for every app. It is to complete and validate the shared desktop path and the reusable first-party text-control contract:

1. Verify that every connected Wayland client is registered once, receives a provider client handle, and is unregistered on disconnect; review the default-grant policy and ensure permission changes revoke active reads/writes.
2. Keep the standard `wl_data_device` route as the universal basic path. Do not require RPM identity attribution, the Clipboard IPC socket or a portal for this path.
3. Define reusable Human Interfaces text-entry/editable controls that own selection, focus, keyboard shortcuts and context-menu command dispatch while using the shared Wayland selection protocol for payload transfer.
4. Keep Clipboard history and other privileged AureaOS-only operations behind the trusted Shell/provider permission boundary.
5. Exercise application-to-application transfers between native Aurea apps, ordinary Wayland desktop apps and Flatpak Wayland apps, including text and binary MIME representations, empty selections, large payloads, cancellation and application exit.
6. Treat X11/XWayland compatibility as unsupported unless a separate architecture decision explicitly changes the product target.

**Current integration boundary:** Shell creates one session `ClipboardService`, shares that same instance with ShellRuntime and Compositor, and starts the authenticated per-session IPC listener with the permission broker and trusted session/application resolvers. The Shell consent UI and Clipboard history preferences/panel are connected in source; their complete behavior still requires build and live-session verification. Standard Wayland `wl_data_device` is the application-facing transport for ordinary copy/paste for supported native and Flatpak Wayland clients. The separately versioned AureaOS Clipboard IPC adapter exposes typed application-service operations such as permission-scoped history and wraps the same `ApplicationClipboard` facade and `ClipboardService`; it must never create a second clipboard owner or storage path. Durable content history remains gated and disabled by default; live selection payloads are not stored by the in-process provider.

### Text and emoji contract

Emoji is a system capability, not a feature owned by the picker. The picker is one client of the catalog and selection service. First-party applications must be able to use the same search, category, variant and recents semantics without opening the picker. The selected emoji can be returned as data to the requesting application, or inserted through the trusted text service when the application has an active, authorized text-input target.

Text insertion must be serialized with input-method focus and lifecycle events. The Shell must not treat a cached `Active` flag as sufficient authorization to deliver text after focus may have changed. The provider must validate the current target at the point of delivery and report a typed success, inactive-target, unavailable, denied or transport-failure result. A third-party client must never receive a capability that permits writing into another application's focused surface.

### Native and third-party client boundary

- First-party Rust applications consume public `aurea-desktop-api` contracts and the shared Human Interfaces library.
- Third-party applications use standard Wayland/XDG interfaces where available. AureaOS-specific capabilities are exposed through a separately versioned IPC service and an application SDK when that boundary is implemented.
- IPC methods must be capability-oriented, typed, bounded, cancellable and documented. The service derives client identity from the authenticated transport/session; it must not trust an application-supplied identity string.
- Permissions are granted per capability and operation, with explicit denial, revocation and disconnect behavior. Sensitive operations are never implicitly granted because an application is first-party.
- The API contract and IPC protocol have independent versions. A Rust type existing in the workspace does not imply that a third-party IPC endpoint exists.
- Applications must degrade gracefully when a service is unavailable and must not silently substitute a private implementation that produces inconsistent system behavior.

### Coherence and change propagation

Shared state has one owner. Appearance changes, language changes, accessibility preferences, clipboard policy and service availability must be published as coherent snapshots or typed events. Clients must handle service restart, stale snapshots, cancellation and unavailable capabilities without losing unrelated application state.

Human Interfaces components define shared visual behavior, including spacing, typography, corner treatment, shadows, focus rings, motion timing, iconography and accessibility. Applications may compose and arrange these components, but must not fork their visual semantics. Product-specific layouts remain allowed; shared controls and system surfaces must remain recognizable across AureaOS.

### Completion criteria

A shared capability is complete only when all of the following exist:

1. A documented public API contract with bounded inputs and typed outcomes.
2. One authoritative provider with explicit lifecycle and ownership.
3. First-party application integration through the public contract.
4. A documented third-party boundary where the capability is intended to be externally available; no unsupported IPC claim before implementation.
5. Permission, denial, revocation, restart and unavailable behavior appropriate to the capability.
6. Shared Human Interfaces presentation where the capability has UI.
7. Focused contract/provider tests and an integration path exercised by CI.
8. User-facing behavior that remains consistent across clients.

The implementation order is to finish the shared text/emoji path first, then establish the reusable service and application-client pattern. Clipboard and appearance are natural early consumers because they exercise shared state and cross-application consistency. New application-specific copies of these capabilities are not acceptable substitutes.

### Focus-safe insertion implementation decision

The current private Shell input-method-v2 connection is useful for tracking text-input activation, but it is not by itself a safe insertion authority. In Smithay 0.7, handling `zwp_input_method_v2.commit_string` immediately forwards the string to the currently active text input. The subsequent `commit(serial)` validates the input-method serial and sends the text-input `done` state; it cannot undo a string that was already forwarded to a different active target. Therefore, checking a cached Shell-side `Active` state or relying on the protocol serial after `commit_string` is insufficient to guarantee destination identity.

The implementation must move the final authorization and delivery decision into the compositor event-loop thread, where the authoritative seat and text-input focus are available:

1. Shell submits a bounded `TextInsertionRequest` through a private, in-process service channel. The request carries the focus-generation token observed when the user selected the emoji and a one-shot reply path.
2. The compositor maintains a compound target generation. One monotonic component advances whenever the seat's keyboard focus changes, including transition to or from no focused surface. A second component tracks the identity of the active text-input-v3 resource and advances when that resource changes, including when an application switches editable fields within the same Wayland surface. The compositor refreshes this identity when capturing a selection and again immediately before delivery. The opaque token is compositor-issued and is never an application-provided identifier.
3. The compositor drains insertion requests on its owning event-loop thread. It rejects a request whose captured generation no longer matches, whose text-input target is inactive, or whose service is shutting down.
4. Only after those checks, the compositor resolves the active `TextInputHandle` for its seat and performs the text commit and corresponding `done` notification in the same event-loop turn. No Shell-side Wayland request may interleave between target validation and delivery.
5. The compositor returns a typed `TextInsertionOutcome`. Shell records the emoji in recents only for `Accepted`; stale, inactive, unavailable and transport-failure outcomes leave recents unchanged.
6. The channel must wake or promptly service the compositor loop, have bounded waiting/cancellation behavior, and fail closed on compositor shutdown or a disconnected requester. It must never block the compositor event-loop thread waiting for Shell.

This contract remains authoritative. The current source contains a partial implementation of the bounded channel and direct compositor delivery, but it has not yet been verified by build, CI, ISO or hardware testing. The existing private input-method client may remain responsible for availability and input-method lifecycle reporting, but it must not be treated as the final authorization boundary for insertion. Any future third-party text-insertion API must route through the same provider and permission checks rather than exposing the compositor's internal seat handles.

### Text services implementation layout

The first implementation is an in-process service core with explicit platform adapters. It is not a new daemon and it does not expose private compositor handles to applications.

| Path | Ownership |
|---|---|
| `Aurea-APIs/aurea-desktop-api/src/text_services.rs` | Stable, technology-independent requests, focus-generation tokens, bounded insertion channel and typed outcomes. |
| `Aurea-APIs/aurea-desktop-api/src/emoji.rs` | Public emoji value types and selection contracts only; no provider state or UI behavior. |
| `Aurea-APIs/aurea-text-services/Cargo.toml` | New workspace crate; depends on `aurea-desktop-api`, never on Smithay, Shell, Human Interfaces or a renderer. |
| `Aurea-APIs/aurea-text-services/src/lib.rs` | Service facade and capability composition. |
| `Aurea-APIs/aurea-text-services/src/text/` | Bounded insertion orchestration, request lifecycle and provider-independent text behavior. |
| `Aurea-APIs/aurea-text-services/src/emoji/` | Canonical catalog data, localized search/ranking, categories, variants and shared recents provider/store. |
| `Aurea-APIs/aurea-text-services/src/stickers/` | Future sticker catalog, metadata, licensing and selection contracts; implemented only when the catalog is ready. |
| `Aurea-APIs/aurea-text-services/src/animation/` | Future animation metadata and playback policy; decoding remains in `aurea-media`. |
| `Aurea-Platform/aurea-compositor/src/server/text_insertion.rs` | Calloop request source, bounded admission, focus-generation validation, active text-input lookup and Wayland delivery. |
| `Aurea-Platform/aurea-compositor/src/compositor/text_focus.rs` | Compositor-owned focus generation and focus snapshot; updated by Smithay's `SeatHandler::focus_changed`. |
| `Aurea-Shell/aurea-shell/src/runtime.rs` | Picker presentation and service-client orchestration; it does not own the canonical catalog or final insertion authority. |
| `Aurea-Shell/aurea-shell/src/emoji_recents_store.rs` | Retired after recents persistence has moved to the shared text-services provider. |

The service crate owns reusable search, selection and recent-use provider behavior so first-party applications cannot drift into separate implementations. During the migration, the generated Unicode/CLDR catalog and public emoji value types remain in `aurea-desktop-api` as the shared data contract; the service consumes that one catalog rather than maintaining a duplicate. A later catalog relocation must preserve the public API without introducing a dependency cycle. Service implementation details do not leak into the contract crate. The compositor may depend on the service crate for catalog queries needed by its native picker, but the service crate must never depend on the compositor.

The first-party runtime will construct one shared service instance and pass narrow, cloneable capability handles to the Shell and other native clients. Shared recents and catalog state have one owner; compositor rendering receives read-only snapshots through API controllers. The initial service runs in-process, while the future third-party IPC server will wrap the same service facade rather than reimplementing its behavior.

The compositor adapter uses Smithay 0.7's public seat/text-input APIs and a bounded in-process request channel. The Calloop thread drains the inbox after each dispatch; the current idle dispatch cap is 100 ms, so the channel is promptly serviced without blocking the compositor thread. If the event-loop cadence is changed, the channel must gain an explicit wake source rather than relying on a longer polling interval. The channel's admission policy caps outstanding requests independently of the underlying MPSC implementation. Requests carry a compositor-issued target-generation token captured when the user selects an item. It covers both keyboard-surface focus and the active text-input-v3 object, so switching fields inside one surface invalidates an older request. The compositor event-loop thread performs the final active-target check and sends the text-input-v3 `commit_string` and `done` events as one serialized operation. No synchronous wait is permitted on the compositor thread.

The current implementation checkpoint is partial: the compositor now tracks keyboard-focus and active text-input resource generations, keyboard and pointer emoji selection attach that token, and a bounded Shell-to-Compositor inbox carries a validated request plus a one-shot cancellable reply. The compositor checks the token against the live active text-input handle, queues `commit_string` and `done` in the same event-loop turn, flushes Wayland clients, and only then reports `Accepted`. Shell recents are updated only for that outcome. Shell polls replies without blocking its event loop and cancels requests that remain pending beyond two seconds. The picker has moved to this route; the private input-method-v2 client and its legacy Shell method remain present for the migration period. Build, focused tests, CI, ISO and hardware validation are still required before this block can be marked complete or the old path removed.

The private input-method-v2 connection remains for availability/lifecycle compatibility during migration. The Emoji Picker no longer uses it for delivery, although the legacy Shell helper remains in source until the new provider has been fully verified. Remove that helper and connection only after the complete flow is validated and no compatibility consumer remains.

The existing animated-media decoder and bounded worker in `aurea-media` remain the single decoding implementation. Text Services may describe and authorize animated assets, but must not add a second GIF/APNG/WebP decoder or renderer. The compositor's existing animated-media renderer remains the presentation adapter.

The third-party IPC/SDK is deliberately a later transport layer. The in-process service facade and public API contracts must be transport-neutral so the IPC server can reuse them without exposing Rust internals or Smithay objects.



## Text, voice and accessibility contract

The shared text, dictation, read-aloud and text-accessibility architecture is specified in [Aurea Text and Accessibility Architecture](AUREA-TEXT-AND-ACCESSIBILITY.md). That document extends this interoperability contract; it does not replace standard Wayland text-input or Linux accessibility interfaces. In particular, AT-SPI2 remains the interoperability target for assistive technologies, while the AureaOS API supplies shared settings and permissioned capabilities to native applications. Voice capture is explicit and permissioned, and AI provider access remains mediated by Aurea Intelligence.
