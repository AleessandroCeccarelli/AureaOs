<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# aurea-storage

Backend-neutral persistence contracts for AureaOS services.

This crate is deliberately engine-free. It defines archive identity and
configuration, resource limits, opaque records, stable errors, backend/archive
traits and atomic write-transaction semantics. It does not choose paths,
serialize domain objects, implement IPC, or expose a database handle.

A future private backend adapter may implement these contracts only after the
release gate in the AureaOS storage architecture document is satisfied.

## Module ownership

| Module | Responsibility |
| --- | --- |
| archive | Logical archive identity, schema version and durability intent |
| backend | Backend and archive interfaces |
| error | Stable backend-neutral error taxonomy |
| policy | Shared resource ceilings |
| record | Opaque keys, values and bounded scan results |
| transaction | Atomic write transaction contract |
| lib | Deliberate public exports only |

Services own domain codecs, data classification, retention and authorization.
Storage owns archive access and transaction guarantees. No application may
open an archive file or receive a backend-specific object.
