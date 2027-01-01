<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Font Catalog Client

This crate is the application-side transport adapter for the session-owned
`org.aureaos.Desktop1.FontCatalog1` service. It implements the
`aurea_desktop_api::fonts::FontCatalogProvider` contract.

Applications should create one client per process and share it with their
text/rendering components. They must not scan font directories, instantiate a
private catalog registry, or implement D-Bus calls themselves.

```rust
use std::sync::Arc;

use aurea_font_client::{FontCatalogClient, FontCatalogWatch};
use aurea_ui_paint::TextRunManager;

let client = Arc::new(FontCatalogClient::session()?);
let watch = FontCatalogWatch::start(Arc::clone(&client))?;
let mut snapshot = watch.snapshot();
let mut text = TextRunManager::from_snapshot(snapshot.as_ref(), 14.0)?;

// At a safe UI boundary, rebuild renderer state after a catalog replacement.
if watch.try_changed().is_some() {
    let latest = watch.snapshot();
    let replacement = TextRunManager::from_snapshot(latest.as_ref(), 14.0)?;
    text = replacement;
    snapshot = latest;
}
```

The provider exposes the canonical primary face together with its catalog generation, so applications do not guess which face should be the interface default. `FontCatalogSnapshot::load` pins that face, every metadata page and every opened face to the same generation, with a maximum of 512 faces and the existing catalog byte budgets. It preserves curated emoji roles and variation axes while omitting host paths. A catalog invalidation is a wake-up hint, not a replayable change record. `FontCatalogWatch` owns one bounded listener and an immutable current snapshot. It loads a complete replacement on invalidation, retries transient failures a bounded number of times, then swaps the shared `Arc` only after the new generation is fully validated. Existing renderers can retain their old `Arc` until a safe frame boundary. `try_changed` reports the latest generation and coalesces intermediate notifications; call `snapshot` for the authoritative current state.

`OpenFace` transfers a sealed, read-only Unix descriptor. The client checks
its access mode and all required memfd seals, bounds the payload to 32 MiB,
and verifies that the received byte count matches the service metadata before
returning immutable bytes. No host font path is exposed.

The explicit-address constructor exists for private session buses and isolated
integration environments. It does not weaken the service's OS-backed caller
authentication.
