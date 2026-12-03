<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — First-Party Application Concepts

 > **Authoritative inventory:** See the [Application and Component Catalog](APPLICATION-CATALOG.md) for current names, status, programming-language policy, and technology choices. This document records the confirmed Visio product requirements and concept notes for the possible future Sonus and Explora applications.

## 1. Purpose and Status

This document describes one confirmed first-party application and two candidate applications for the AureaOS ecosystem:

- **Sonus:** possible future first-party audio/music player; scope and release inclusion are not confirmed.
- **Visio:** default video-only player for AureaOS (Roma 1.0 product direction).
- **Explora:** web browser.

Visio is a confirmed first-party Roma 1.0 product requirement and the default application for opening supported video files. It does not play standalone audio files; audio belongs to a separate future first-party application, provisionally represented by the Sonus concept. Sonus and Explora are candidates, not Roma 1.0 commitments.

The current AureaOS image uses the Fedora-provided software foundation and does not enable external application sources or bundle unrelated third-party end-user applications. Any future application-source policy is a separate product decision; Aurea Store remains a future first-party application.

The names, functions, and visual direction described here are product direction, not a claim that the software is already implemented. Visio's role and integration requirements are confirmed; detailed implementation choices remain subject to compatibility, security, maintenance and licensing review. Names remain subject to software-name, trademark, and domain checks.

## 2. Sonus — Music Player

**Name:** Sonus  
**Meaning:** Latin *sonus*, “sound.”

**Purpose:** A possible future, separate first-party audio player for local music and sound files. This is not Visio's responsibility.

### Possible functions

- Play supported local audio files.
- Provide clear playback controls and track information.
- Browse music collections, playlists, and album artwork where supported.
- Integrate with AureaOS audio controls and media controls.

The concept is a focused, approachable music player rather than an unnecessarily complex media-management suite.

The application should make common listening tasks easy without requiring users to manage a complicated media library.

The multimedia backend, codec support, and UI toolkit remain undecided.

## 3. Visio — Video Player

**Name:** Visio  
**Meaning:** Latin *visiō*, “sight” or “vision.”

**Status:** Confirmed first-party application; default video-only player for AureaOS Roma 1.0. Implementation has not yet begun.

**Purpose:** Visio is AureaOS's integrated, VLC-style video-only player. It opens local video files by default and uses only the video codecs and demuxers made available by the installed Fedora-provided multimedia stack. It does not open standalone audio files; audio playback is a separate application responsibility.

### Possible functions

- Open local video files through the AureaOS default-application/file-opening integration.
- Play formats supported by the codec and demuxer plugins installed in AureaOS; discover actual runtime capabilities rather than claiming unsupported formats.
- Reuse the system multimedia stack instead of shipping a separate, competing codec collection.
- Provide video playback, timeline, volume, subtitle, and in-video audio-track controls.
- Do not register or handle standalone audio/music MIME types.
- Keep controls unobtrusive so the video remains the main focus.
- Use dark translucent overlays where they improve readability over video.

A more advanced media-centre experience may be considered in the future. It is not part of the current concept scope.

The intended playback foundation is the GStreamer stack supplied by Fedora, with video codec support limited to plugins available from the enabled Fedora repositories. PipeWire/WirePlumber provide the system audio route for a video's soundtrack where appropriate. The player must expose only capabilities actually available on the installed system. No external codec repository or third-party source is assumed, and no codec support may be claimed merely because a format exists in the abstract.

## 4. Explora — Web Browser

**Name:** Explora  
**Meaning:** Latin *explōrā*, “explore!”, the imperative of *explōrāre*.

**Purpose:** A possible future AureaOS first-party browser for everyday web navigation.

### Possible functions

- Provide tabs, an address and search bar, navigation controls, bookmarks, and browsing history.
- Prioritize readability, responsiveness, and space for web content.
- Integrate with AureaOS conventions where practical while respecting the browser engine, upstream project, security model, and licensing.

Explora is not part of the AureaOS Roma 1.0 first-release application commitment.

No browser is included in the current image. The current image does not enable Flathub, third-party Flatpak remotes, or other external application sources; any future browser or distribution decision requires separate approval.

If Explora is pursued in a future release, existing browser engines and upstream projects should be evaluated before deciding whether to build or customize a browser.

Security, updates, sandboxing, web compatibility, and long-term maintenance must be considered when evaluating candidates.

The browser engine and upstream project have not been selected.

## 5. Shared Visual Identity

Visio must belong to the AureaOS visual family without sacrificing a video-first layout. Sonus and Explora, if selected later, should follow the same shared design contract.

Their shared design rules should follow **AureaOS Human Interfaces**, the common design system and planned UI library.

The repository already contains design resources, CSS theme tokens, and documentation. The shared production-ready native UI library is not yet implemented.

### Visual principles

- **Clean, flat, geometric, and precise:** clear shapes, crisp lines, restrained borders, and deliberate spacing.
- **Material Design as a reference:** use its strengths in hierarchy, reusable components, and interaction states without copying Android's identity.
- **Shared typography:** use the system typography rules once the default font is selected. Aurea Sans remains a candidate, not an approved typeface.
- **Consistent components:** common spacing, corner radii, buttons, fields, menus, icons, focus states, animations, and accessibility rules.
- **Approved palette:** Windows 11 color continuity with neutral light/dark surfaces, graphite text, subtle neutral boundaries and a familiar blue accent reserved for interactive states. Brand colors remain confined to approved identity artwork.
- **Coordinated dark theme:** neutral charcoal surfaces, readable light text and a coordinated light-blue interactive accent.
- **Contextual translucency:** black translucent surfaces may be used for selected floating panels and media controls, not indiscriminately throughout every application.

The canonical source of truth for visual tokens is:

`aurea-human-interfaces/design-system/tokens/index.css`

Applications should use semantic design values rather than introducing unrelated hard-coded palettes.

### Different contexts, one design language

- **Sonus:** music collections, playlists, album artwork, and listening controls.
- **Visio:** video-first playback, discreet controls that can fade when not needed, and native AureaOS file-opening/media integration.
- **Explora:** browser tabs, navigation, search, and web content.

The applications should share the same design principles and reusable components, while each interface remains appropriate to its purpose.

### The default Colosseum wallpaper

The default Roma wallpaper must be considered when evaluating contrast and visual balance.

Panels and floating controls must remain readable over a detailed, colourful photograph.

Coordinated wallpapers for light and dark themes may be preferable to forcing one image to work equally well in every context.

The wallpaper is a visual reference for the desktop experience, not a requirement that every application reproduce its colours or composition.

## 6. Shared System Integration

Visio must reuse shared AureaOS capabilities rather than duplicating common functionality. The same applies to Sonus and Explora if they proceed.

Potential integration points include:

- Shared typography, themes, and interface components.
- System audio and media controls.
- File selection and file-access conventions.
- Notifications and desktop integration.
- Global search where relevant.

These are architectural goals, not implemented features.

AureaOS should reuse mature Linux infrastructure and existing projects where suitable, subject to compatibility, security, maintenance, and licensing review.

Each application should remain modular and maintain a clear boundary between its own functionality and shared system services.

## 7. Application Status Summary

| Application | Intended role | Current status | Roma 1.0 |
|---|---|---|---|
| Sonus | Separate audio/music player | Candidate; scope and name not confirmed | Not committed |
| Visio | Default video-only player | Planned; video-only role confirmed, implementation pending | Roma 1.0 direction |
| Explora | First-party web browser | Candidate | Not included |

The names were selected for their Latin roots, concise form, and fit with the AureaOS identity.

Before public release, check for existing software names, trademarks, relevant domains, and naming conflicts.

Rust remains the primary programming language for AureaOS-developed software if these applications proceed. Toolkit, backend, and browser-engine choices remain open as recorded in the [Application and Component Catalog](APPLICATION-CATALOG.md).

Visio's confirmed product role does not mean implementation is complete or playback is already available. Sonus and Explora remain candidates; their selection does not mean implementation has begun or that development is scheduled.

## 8. Relationship with Roma 1.0

The first release must prioritize a complete and usable AureaOS desktop experience and its core first-party applications.

The project will prioritize the desktop and required first-party system applications. Visio is included as the default video player; Sonus and a first-party browser remain separate future candidates.

The current image contains no unrelated third-party end-user applications. AureaOS development is focused on its own desktop environment, first-party applications, and system integration.

Sonus and a first-party browser may be evaluated for later releases based on actual user needs, available resources, and long-term maintenance costs. Visio is part of the current Roma 1.0 product direction.
