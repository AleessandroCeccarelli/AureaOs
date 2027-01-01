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

use aurea_desktop_api::fonts::FontCatalogProvider;
use aurea_font_client::FontCatalogClient;

let client = Arc::new(FontCatalogClient::session()?);
let first_page = client.list_faces(None, None, 64)?;
let first_face = first_page.faces.first().ok_or("font catalog is empty")?;
let face_data = client.open_face(first_page.generation, first_face.id)?;
let changes = client.subscribe_changes();
```

A catalog invalidation is a wake-up hint, not a replayable change record.
After receiving one, the application reloads a page using the current
generation. A stale generation causes enumeration to restart.

`OpenFace` transfers a sealed, read-only Unix descriptor. The client checks
its access mode and all required memfd seals, bounds the payload to 32 MiB,
and verifies that the received byte count matches the service metadata before
returning immutable bytes. No host font path is exposed.

The explicit-address constructor exists for private session buses and isolated
integration environments. It does not weaken the service's OS-backed caller
authentication.
