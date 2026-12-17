<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard Architecture

## Ownership

AureaOS owns one session-wide Clipboard provider. It is not implemented inside an application and does not belong to Terminal, Human Interfaces or any other individual client.

- **ClipboardService** is the single in-process authority for the active offer, MIME metadata, client grants and transfer lifecycle.
- **Shell** creates the provider once per desktop session and owns its lifetime.
- **Compositor** is the Wayland protocol adapter. It mirrors native client selections into the provider and publishes provider-owned offers through Smithay's standard data-device state.
- **Desktop API** defines the shared application-facing contracts. It does not own the active selection.
- **Applications** are clients. They publish and request data using the same system path; no application may create a second Clipboard provider.

The data path is:

`Application → Wayland wl_data_device → Compositor adapter ↔ ClipboardService → destination application`

## Protocol and transfer rules

- Native Wayland and Flatpak Wayland clients use the standard `wl_data_device` protocol.
- MIME types are validated and negotiated against the source offer.
- Payloads served by ClipboardService (including compositor-published provider-owned offers and AureaOS application API reads) are streamed in bounded chunks (64 KiB), with a 256 MiB transfer ceiling and a 30-second idle timeout. Native application-to-application Wayland selections remain on Smithay's direct data-device path and are not relayed through these provider limits.
- Transfer workers must not block the Wayland event loop.
- Replacing an offer, revoking access, cancelling a read or disconnecting a source must terminate affected transfers and release source ownership.
- Clipboard selection and drag-and-drop remain separate protocol concerns.
- XWayland compatibility is a separate integration requirement; it must not introduce another Clipboard authority.

## Compositor integration

Smithay owns the Wayland data-device protocol state. AureaOS's `SelectionHandler` adapts that state to the shared provider:

1. A native Wayland selection is validated and registered as a provider-owned source.
2. Provider selection-change notifications are consumed on the compositor event loop.
3. Provider-owned offers are published into Smithay with their generation-aware offer ID.
4. Native application-to-application paste is forwarded directly through Smithay's `SelectionSource::send` to the requesting Wayland client. The compositor does not relay ordinary `wl_data_device` payloads through the provider.
5. The provider remains responsible for AureaOS-owned offers and their bounded transfer workers. Its client grants do not gate ordinary native Wayland paste.
6. Client disconnect revokes any provider-side observation/ownership registration.

The compositor does not edit application documents or simulate keyboard input. Selection remains owned by the source application; transfer is owned by the Clipboard path.

## Authorization status and remaining work

The current Wayland bridge may lazily register clients so the provider can observe native selections and track offer ownership. That registration maps a Wayland `ClientId` to an opaque provider ID; **it is not, by itself, proof of installed-application identity**. This mapping and its default grants do not authorize or block ordinary native Wayland paste, which is forwarded directly by Smithay. Trusted installed-application attribution and per-application policy remain required only for AureaOS-specific protected Clipboard APIs; they must not be inserted into the standard data-device path.

The `ApplicationClipboard` API and authenticated IPC components are present in the source tree, but the IPC listener is not yet started by Shell. They must not be described as production-ready until the session startup, authenticated peer resolution and permission-broker wiring are complete.

Clipboard History is not part of this implementation task. It remains disabled and has no active UI or persistence configuration.

## Application behavior

Every application is an ordinary Clipboard client. Human Interfaces may standardize Copy, Cut and Paste command semantics, selection behavior and menu availability, but it is not a second transport or owner. Terminal receives no special Clipboard implementation or privilege; it uses the same Wayland path as every other application.

## Verification status

The provider, Shell ownership and compositor bridge are source-integrated. No build, test, CI, ISO or cross-application runtime verification has been performed in this work session. Source integration must not be reported as runtime completion.
