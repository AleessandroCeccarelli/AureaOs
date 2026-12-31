<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor — Historical Refactor Record

**Status:** historical record; not a current implementation guide.

The entries previously maintained in this file described incremental decomposition of the former compositor implementation. That implementation was removed on 25 December 2026 because it was not a reliable, compiling foundation for the new architecture.

The former module paths, state aggregates, protocol adapters and rendering internals described by older entries no longer define the current repository. At the time of removal, `Aurea-Platform/aurea-compositor` was an empty architectural boundary. It has since regained a native Wayland runtime, focused bridges and the initial neutral scene publisher; it still does not provide a complete running desktop compositor. See [Compositor Foundation and Module Map](AUREA-COMPOSITOR-FOUNDATION.md) for current status.

No code from the removed implementation should be assumed to remain available for reuse. The next work is the repository and service inventory, followed by reconstruction from AureaOS-owned service contracts.

For current status and phase order, see [AureaOS Roadmap](../../ROADMAP.md) and [Compositor Reconstruction Boundary](AUREA-COMPOSITOR-MODULE-BOUNDARIES.md).
