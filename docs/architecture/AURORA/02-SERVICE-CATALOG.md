<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Service Catalog

This catalog describes ownership domains, not completion claims. Verify
implementation status against source, tests and hardware evidence.

| Service | Owns | Public API home | Implementation direction |
|---|---|---|---|
| Device Lighting | Peripheral backlight, RGB zones, effects and verified hardware lighting capabilities | `aurea-device-lighting` | Hardware-neutral contracts created; platform providers and runtime integration pending |
| Input | Device identity, capabilities, lifecycle, keyboard, pointer, touch, tablet, settings and input policy | `aurea_desktop_api::input` | `aurea-input` core, separate Linux provider and compositor event adapter |
| Display | Output identity, topology, geometry, transforms, modes and display policy | `aurea_desktop_api::display` | Domain types and platform integration are being separated |
| Clipboard | System selection ownership, MIME transfer and client access semantics | `aurea_desktop_api::clipboard` | Shared clipboard service and standard protocol integration |
| Notifications | Identity, policy, expiry, history and presentation hand-off | `aurea_desktop_api::notifications` | Service core with transport/presentation integration evolving |
| Power | Authorized power operations and power policy | `aurea_desktop_api::power` | Dedicated power-management service and platform integration |
| Text | Shared text operations and insertion capabilities | `aurea_desktop_api::text_services` | Dedicated text service and desktop integration |
| Color | Color profile data and color-management policy | Color/display contracts | Shared color types and management foundations |
| Capture | Capture requests, session state and frame-delivery contracts | Capture API contracts | Capture core separated from frame acquisition |
| Appearance | Theme, visual preferences and appearance state | `aurea_desktop_api::appearance` | Shared contracts and desktop presentation integration |
| Security | Credentials, authorization and protected operations | Security and credential contracts | Separate security/storage services with domain integration in progress |
| Storage | Storage identity, local operations and persistence policy | Domain-specific API contracts | Local storage and storage API crates |
| Media | Media inspection, metadata and decoding capabilities | Domain-specific API contracts | Dedicated media component and bounded adapters |

## Ownership rule
The listed owner is the only authority for its domain state and policy.
Consumers may cache read-only projections for presentation, but cannot make
conflicting decisions.

## Service versus adapter
A service expresses AureaOS behavior. An adapter connects it to a platform
provider. For example, Input owns the meaning and lifecycle of a touch contact;
a Linux adapter reports the physical event; a desktop adapter delivers the
resulting interaction to the client-facing protocol.

## Adding a service
Require a bounded domain, named owner, public typed contract, focused
implementation, explicit dependencies and lifecycle, authorization rules,
contract/lifecycle tests, and documentation separating implemented from
planned behavior. Do not create a service merely to wrap one function.
