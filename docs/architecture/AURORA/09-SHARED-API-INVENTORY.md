<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Shared API Inventory

## Status

**Status:** source-backed inventory; migration proposal, not an extraction approval.

**Scope:** the current `Aurea-APIs/aurea-desktop-api` crate at the repository
tree inspected on 25 December 2026. This document records source organization
and architectural risks. It does not claim that every listed module is a
complete or stable service contract.

The recursive Git tree was complete (`truncated=false`) and contained 169
Rust source files below `Aurea-APIs/aurea-desktop-api/src/`. The crate root
currently exports the domains below. This count excludes tests, manifests,
documentation and other API crates.

## Current module inventory

| Current module or group | Contract domain | Initial ownership destination |
|---|---|---|
| `accessibility` | Accessibility preferences, state and interaction | Accessibility API |
| `ai`, `ai_runtime` | AI requests and runtime-facing contracts | AI API; privileged host identity remains outside public application contracts |
| `appearance`, `backdrop`, `icons`, `window_chrome`, `window_style` | Appearance and presentation values | Appearance / Human Interfaces APIs; separate semantic policy from drawing-oriented presentation |
| `application` | Application identity, manifests, capabilities and grants | Application API; review security-sensitive broker/guard types individually |
| `application_menu_requests`, `menus`, `menu_wire` | Application menu semantics and wire mapping | Application-menu API plus transport binding; wire representation is not a universal domain contract |
| `calendar`, `notes`, `quaero`, `time` | Personal information and search-facing contracts | Separate domain APIs only when a real owner and consumer boundary exist |
| `clipboard` | Selection, MIME types, transfer limits and provider contracts | Clipboard API; keep Wayland data-device binding separate |
| `credential_interaction`, `credentials`, `security` | Credentials, security and Shield domain values | Security / Credentials APIs; secret-bearing and privileged types require separate review |
| `desktop`, `desktop_interaction` | Dock, Launcher, panels, settings presentation and semantic desktop requests | Split by owning desktop domain; remove Shell/compositor presentation coupling from system-domain APIs |
| `display` | Display identity, modes, topology and policy | Display API |
| `emoji`, generated emoji catalog | Unicode/emoji catalog and lookup | Text/Unicode content API or focused catalog crate, based on consumer graph |
| `hardware_monitor` | Hardware observation and coordination | Device/Hardware Monitoring API; avoid turning this into a duplicate device manager |
| `input`, `keyboard` | Device-neutral input, keyboard, pointer, touch and tablet contracts | Input API; keyboard semantics belong to Input, not a second independent keyboard authority |
| `ipc` | IPC-related shared types | Reclassify each item: transport-neutral request metadata belongs in Core; transport-specific details belong in a binding |
| `language` | Locale and language selection | Localization API |
| `notifications` | Notification domain contracts | Notifications API |
| `power` | Power actions and state | Power API |
| `text_services` | Text insertion and shared text capabilities | Text API |
| `tiling`, `window_management`, `windows` | Window/workspace policy and preferences | Windowing API; separate user preferences from authoritative runtime window state |

The table is a first ownership hypothesis, not permission to move files.
Each public type must be checked for its actual producer, consumers, authority,
lifecycle, serialization and security properties before extraction.

## Findings from the current crate root and manifest

1. **The crate is not a small shared foundation.** Its root exports many
   independent domains and desktop presentation controllers. It is currently
   a transitional contract container, not the desired final API topology.
2. **Compositor runtime abstractions are in the shared API root.** The current
   `lib.rs` exports `CompositorService`, `CompositorFactory`,
   `CompositorCreateInfo` and `ShutdownSignal`. Repository search finds
   consumers in `components/aurea-desktop` and
   `Aurea-Shell/aurea-shell`. These are composition/runtime interfaces, not
   reusable domain contracts. They must be inventoried for replacement by
   AURORA composition and Wayland/compositor-owned interfaces; do not delete
   them until all consumers are migrated.
3. **The manifest has a cross-domain dependency.** `aurea-desktop-api`
   depends on `aurea-capture`. Confirm whether the dependency is required
   because capture types are re-exported/embedded or whether the contract
   direction is inverted. A domain API must not depend on another domain's
   service implementation merely to reuse its types.
4. **Presentation and domain semantics are mixed.** In particular,
   `desktop_interaction` contains panel layouts, toast motion, settings
   presentation and controls alongside semantic requests. Presentation-only
   structures belong with Human Interfaces or the presentation consumer;
   semantic commands and snapshots remain with their authoritative domain.
5. **Application security types need a separate authority review.** Capability
   declarations, permission requests, grants, authenticated caller context
   and privileged authorization are not interchangeable. Public application
   declarations must never be treated as proof of authorization.
6. **Current source layout does not establish a released SDK.** The crate
   version is `0.1.0`; documentation elsewhere correctly describes these as
   evolving internal contracts, not a stable third-party SDK.

## Foundation contract gap analysis

The target foundation described in
[Contracts and Events](03-CONTRACTS-AND-EVENTS.md) requires common semantics
for service identity, contract identity/version, runtime generation,
correlation/cancellation, typed error metadata, event metadata, capability
descriptors and readiness.

The current crate root does not expose a coherent, dedicated foundation
module for those concepts. Some concepts exist inside domain modules (for
example application API versions and application identity), but their
existence does not prove that the system-wide semantics have been defined.
Do not promote a domain-specific identifier or application API version into a
universal primitive without checking scope, lifetime and authority.

The next design task is to specify each foundation concept with:
- authoritative owner and consumers;
- whether it is in-process only or serialized across a trust boundary;
- stability and generation scope;
- concurrency, ordering and cancellation semantics;
- security and privacy implications;
- evolution and compatibility policy.

Only concepts with genuinely identical semantics across independent domains
belong in the foundation. Domain errors, entity IDs, state machines and
capability policies remain domain-owned.

## Known independent API and adapter crates

The repository already has focused API/service crates, including
`aurea-capture`, `aurea-color`, `aurea-font-services`,
`aurea-notifications`, `aurea-power-manager`,
`aurea-text-services`, `aurea-wayland-clipboard` and
`aurea-notification-client`. Their names alone do not prove that their
contract/implementation boundaries are correct. Their manifests, exported
types and consumer graphs must be reviewed before deciding whether to merge,
split or preserve them.

In particular:
- `aurea-notifications` is a service core; its public contract should not be
  confused with the `org.freedesktop.Notifications` client binding.
- `aurea-wayland-clipboard` is a Wayland client/protocol adapter, not a
  replacement owner for system clipboard state.
- `aurea-capture` is a capture-domain crate and must not become a dependency
  of an unrelated general-purpose foundation.
- `aurea-power-manager` and `aurea-text-services` are implementation
  services; their public request/result contracts need a clearly identified
  domain API boundary.

## Migration order — shared API block only

1. Complete the type-level inventory of `aurea-desktop-api`: public types,
   producers, consumers, serialization, shared state and security authority.
2. Complete the manifest/dependency graph for all existing API and service
   crates, identifying implementation dependencies that leak into contracts.
3. Approve the minimum foundation API semantics; do not create speculative
   abstractions or generic buses.
4. Approve the domain API map and assign one owner to every public type.
5. Decide the fate of compositor factory/runtime contracts and presentation
   controllers with all consumers identified.
6. Approve the extraction order and compatibility/migration plan.
7. Only then create or move API crates, one coherent domain at a time, updating
   all consumers in the same controlled change.

No service implementation is changed by this inventory. No build, test, CI,
ISO creation or hardware campaign is authorized during this architecture
phase.
