<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shared APIs and Service Cores

This directory contains shared Rust contracts, service cores, and narrowly scoped client/platform adapters used by AureaOS desktop components and applications. These packages do not all have the same architectural role: a domain contract, an owning service core, an application client, and a Wayland adapter are distinct boundaries.

## Packages

### Application and presentation foundations

- **`aurea-app-window`** — the shared window model every first-party and third-party AureaOS application is written against.
- **`aurea-app-window-wayland`** — native Wayland host/backend for `aurea-app-window` applications.
- **`aurea-ui-paint`** — shared software painting primitives for application UI, including anti-aliased shapes, clipping and shaped text.
- **`aurea-desktop-api`** — transitional, technology-independent contracts shared between desktop components and applications. Its public modules cover multiple domains; this crate is not yet a stable external SDK or the final domain-crate topology.

### System domain contracts and service cores

- **`aurea-capture`** — capture-session contracts and coordination core.
- **`aurea-clipboard`** — shared in-process clipboard provider and service-side coordination; ordinary application selection transfer remains standard Wayland data-device protocol.
- **`aurea-color`** — ICC profile inspection and color-management services.
- **`aurea-device-lighting`** — hardware-neutral contracts for peripheral lighting management.
- **`aurea-font-services`** — renderer-independent font catalog, resource and fallback services. AureaOS-owned and user-installed font resources are authoritative; host distribution repositories are not a source.
- **`aurea-notifications`** — system notification service core, including identity, policy, history, expiry and presentation hand-off.
- **`aurea-power-manager`** — modular, policy-driven power-management service core.
- **`aurea-file-chooser-client`** — asking the user for a file through the XDG FileChooser portal, for every application.
- **`aurea-print-client`** — printers and print jobs for every application over the local CUPS socket (IPP).
- **`aurea-push`** — UnifiedPush distributor core, registrations and endpoint management.
- **`aurea-quicklook`** — shared file-preview behavior and contracts.
- **`aurea-storage`** — backend-neutral persistence contracts for AureaOS services.
- **`aurea-text-services`** — renderer-independent text, emoji and typography service core.

### Client and protocol adapters

- **`aurea-appearance-client`** — application-side appearance provider adapter; its current XDG Settings portal integration is an interoperability path, not the final authority for AureaOS system appearance.
- **`aurea-font-client`** — shared application client for the AureaOS `FontCatalog1` service, exposing generation-consistent metadata and immutable face resources through `FontCatalogProvider`.
- **`aurea-notification-client`** — application notification adapter for `org.freedesktop.Notifications`.
- **`aurea-wayland-clipboard`** — reusable native Wayland data-device client adapter for application hosts.
- **`aurea-wayland-drag-drop`** — reusable native Wayland drag-and-drop client adapter for application hosts.

## Boundary rules

- Keep public domain contracts independent of compositor implementations, DRM/KMS providers, EGL, renderer-specific types and transport connection objects.
- Keep each domain's state and policy with one authoritative owner. A client adapter must not become a second owner or shadow catalog.
- Put platform integration behind narrow adapters owned by the relevant platform component.
- Keep UI presentation in Shell or Human Interfaces; APIs expose state, capabilities and operations, not duplicated widgets.
- Give each crate one clear domain responsibility. Add a crate only when it creates a real ownership, lifecycle or dependency boundary.
- Keep service authorization and validation in the owning service; UI visibility and caller-supplied identity are never authorization boundaries.
- Ordinary application Copy/Paste and drag-and-drop use the standard Wayland protocols. Trusted service IPC and history capture are separate paths and must not become a parallel live-selection transport.
- AureaOS font and emoji catalogs must not discover, download or depend on host-distribution font repositories, including when a host resource is byte-identical.

## Transitional compositor contracts

The current `aurea-desktop-api` root still exports legacy `CompositorService`, `CompositorFactory`, `CompositorCreateInfo` and `ShutdownSignal` contracts. They are transitional composition interfaces, not technology-independent domain APIs and not a model for new services. They must remain until every Shell/Desktop consumer has migrated to the native AURORA composition boundary; do not delete or duplicate them before that consumer migration is complete.

## Workspace authority

The root Cargo workspace remains the single source of truth for package membership and dependency resolution. The package list above describes the current directory layout; it does not claim that every service provider, transport adapter, authorization path or third-party SDK integration is production-complete. Current source and the domain architecture documents determine implementation status.
