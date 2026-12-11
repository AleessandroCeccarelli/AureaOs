<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR-0001: Embedded storage backend

- Status: Accepted with implementation gate
- Date: 2026-12-11
- Decision owners: AureaOS architecture
- Scope: Aurea Storage and persistent data owned by AureaOS services

## Context

AureaOS needs durable, transactional local persistence for isolated system services such as Clipboard History, Preferences, Notifications and Sessions. The repository's implementation-language rule requires platform-owned infrastructure to be native Rust and explicitly rejects embedded interpreters, foreign database engines hidden behind FFI wrappers, and language-translation bridges.

The initial use cases are local service archives, not a general relational data warehouse. Services need atomic record updates, bounded indexed reads, retention, recovery, backup and explicit schema evolution. Applications must not access database files or handles directly.

## Decision

Select **redb** as the target embedded engine for Aurea Storage, accessed only through a private adapter crate.

This is a conditional architectural selection, not approval to integrate the currently published 5.0.1 release. Production dependency integration is blocked until an official upstream release includes the custom key/value encoded-length validation fix identified in upstream development, followed by the AureaOS release gate.

No database dependency is added by this ADR. Backend-neutral service contracts can proceed independently.

## Alternatives considered

### SQLite

Rejected for the platform core. SQLite is a mature relational database, but its engine is implemented in C. A Rust API wrapper or bundled compilation does not make the engine Rust-native and violates the project's implementation-language requirement.

### Fjall

Considered credible and Rust-native. It provides an LSM-tree engine, keyspaces, optional serializable transactions, compression and background maintenance. Its documented durability model requires explicit calls to persist data to disk; ordinary operations otherwise flush to OS buffers. Its documentation also warns that a single database cannot be loaded in parallel by separate processes. These are valid design choices, but introduce additional durability and lifecycle decisions without a clear benefit for AureaOS's initial per-service desktop archives.

Fjall remains a candidate for reconsideration if future workloads become write-heavy, append-oriented or substantially larger.

### Implementing a database engine in-house

Rejected. Page management, transaction isolation, durable commit protocols, locking, crash recovery and corruption handling would impose a large correctness and maintenance burden unrelated to AureaOS's differentiating product features.

## Consequences

Positive:
- The storage engine remains Rust-native.
- The platform owns typed records, schema versions, indexes, retention and authorization.
- Service contracts remain independent of backend-specific types.
- Per-service archives limit the impact of service-level faults and simplify ownership.

Costs and constraints:
- redb is key-value, not SQL; AureaOS must own record codecs, key namespaces and query indexes.
- The backend must be pinned and upgraded deliberately because major versions can change file formats or locking behavior.
- Each service should own its archive and serialize writes through its storage owner; cross-process shared-write operation is not the default.
- Durable commit settings, backup/restore, recovery and integrity behavior require explicit policy and validation.
- A backend change later requires a versioned, lossless migration path.

## Mandatory release gate

Before adding redb to a production workspace dependency:

1. Verify an official upstream release includes the custom encoded-length validation fix. Do not pin an unreleased development commit.
2. Review the full upstream release diff and changelog for file-format, locking, recovery and API changes.
3. Verify compatibility with the AureaOS Rust 1.100 MSRV and Fedora 45 toolchain.
4. Audit transitive dependencies, licenses, build scripts and native/system dependencies.
5. Define AureaOS-owned record encoding and archive versioning; reject unknown formats safely and never overwrite an unreadable archive by silently creating an empty one.
6. Validate concurrency and process ownership, including lock release and service restart.
7. Validate crash recovery, I/O failure handling, filesystem behavior and power-loss assumptions on supported hardware.
8. Validate integrity checks, backup/restore, retention, compaction and damaged-archive behavior.
9. Record the exact approved crate version and rationale in this ADR and the workspace dependency manifest.

## Revisit conditions

Reopen this decision if:
- redb's upstream fix is delayed, withdrawn or does not pass AureaOS validation;
- supported workload measurements show a poor fit for redb;
- a Rust-native alternative offers materially stronger durability or operational properties for the actual workloads;
- cross-process or high-write workloads become a platform requirement.

## References

- redb releases: https://github.com/cberner/redb/releases
- redb documentation: https://docs.rs/redb/latest/redb/
- redb upstream repository: https://github.com/cberner/redb
- Fjall documentation: https://docs.rs/fjall/latest/fjall/
- Fjall releases: https://github.com/fjall-rs/fjall/releases
