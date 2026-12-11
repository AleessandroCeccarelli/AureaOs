<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Storage Architecture

- Status: architecture approved; target backend selected conditionally; production integration blocked by an upstream release gate.
- Platform: AureaOS Roma 1.0 on Fedora Linux 45.
- Native implementation language: Rust.
- Selected target backend: redb, behind a private Aurea Storage adapter.
- Current integration status: do not add a production redb dependency until section 6 is satisfied.
- Public application boundary: Aurea Desktop API and authenticated system-service IPC. Database handles and storage files are never public.

## 1. Decision

AureaOS-owned system components, services, storage infrastructure and first-party applications are implemented natively in Rust. The platform must not embed another-language interpreter, wrap a foreign database engine through FFI, or introduce language-translation bridges into its core architecture.

Aurea Storage is the platform-owned persistence infrastructure. The selected target is redb, a pure-Rust embedded transactional key-value database. It fits the current workload: private per-service archives, structured metadata and bounded payload indexes, with typed access and transactional updates. Its copy-on-write B-tree model is a reasonable fit for local desktop state and avoids introducing a C database engine.

SQLite is not selected: its engine is implemented in C, and a Rust wrapper does not change the engine's implementation language.

Selection does not mean immediate production adoption. The upstream release currently verified for this decision is redb 5.0.1 (2 December 2026). Upstream development contains a subsequent fix that validates custom key/value encoded lengths before writes. That fix is not present in the published 5.0.1 release. Since this class of defect can affect adjacent stored records, AureaOS will not integrate 5.0.1 as its production backend. The backend choice remains redb, while dependency integration is gated on an official release containing the fix and AureaOS validation.

AureaOS will not implement a general-purpose database engine from scratch. That would duplicate complex durability, concurrency and recovery work without a compelling product requirement.

## 2. Scope and responsibilities

Aurea Storage owns:
- Database lifecycle and per-service archive ownership.
- Typed, versioned domain records and key/index layout.
- Transaction boundaries and atomic multi-record operations.
- Schema versioning and explicit migrations.
- Recovery and integrity handling.
- Retention, bounded storage and cleanup policies.
- Backup and restore orchestration.
- Storage error taxonomy and service health reporting.
- Backend isolation behind a private internal boundary.

The redb dependency is confined to the storage backend crate. Public API crates and application-facing contracts must not expose redb types, table definitions, transactions, file paths or database handles.

## 3. Data isolation

AureaOS does not use one global database shared by every service.

Each owning service receives a logically and physically isolated archive (or a separately isolated database file where appropriate). Examples include Clipboard, Preferences, Notifications, Sessions and application-owned data.

The shared infrastructure does not imply shared authorization. Every service remains responsible for its domain policy, and the system permission broker authorizes application operations. Applications never open another service's archive directly.

## 4. Native-language and integration rules

- AureaOS-owned production services and first-party components are Rust-native.
- No embedded Python, JavaScript, Lua or other interpreter is introduced into the platform core.
- No C database engine or FFI database wrapper is introduced into Aurea Storage.
- The storage backend is an internal Rust dependency, not an application-facing API.
- System-service IPC is a protocol boundary, not a language runtime bridge. It carries explicit, versioned data contracts and never exposes backend implementation details.
- Third-party applications may be implemented independently, but must consume documented AureaOS service contracts and permissions; they do not get direct database access or a private platform bridge.

## 5. Backend design constraints

redb is a key-value store, not a relational SQL database. Aurea Storage therefore owns the domain data model and index strategy.

- Use explicit, versioned key namespaces and typed record codecs.
- Keep serialized record formats owned by AureaOS; do not make upstream Rust type layouts the long-term on-disk contract.
- Define indexes for every supported query and pagination path.
- Keep write transactions short and never hold them across UI, IPC or unbounded I/O.
- Use bounded values and bounded worker queues.
- Treat a database integrity failure as a recoverable service/storage fault; never silently recreate an archive and discard user data.
- Use explicit backup/restore procedures and test them before declaring a service durable.
- Pin an exact redb version in Cargo.lock only after the release gate is satisfied.
- Review every major-version storage-format or locking change before upgrading.
- Keep one service as the owner/writer of its archive. Do not rely on cross-process shared write access as a default architecture.
- Define durability explicitly for each class of data; do not use non-durable commit modes for user data that must survive a crash or power loss.

## 6. Release gate before dependency integration

The following are mandatory; a version number alone is not sufficient.

1. An official upstream redb release must include the fix that validates custom key/value encoded lengths before modifying database pages. Do not consume an unreleased branch commit as a production dependency.
2. Review the complete release diff and changelog, including on-disk format, locking and recovery changes.
3. Verify the release against the workspace MSRV (Rust 1.100), Fedora 45 toolchain and target architectures.
4. Audit the complete transitive dependency graph, licenses, build scripts and native/system dependencies. Confirm no foreign database engine or unexpected FFI bridge is introduced.
5. Define and validate AureaOS-owned record encoding, archive format versioning and migration behavior. Unknown or newer archive versions must fail safely; never silently initialize an empty archive over existing data.
6. Validate process ownership, concurrent readers, serialized writes, lock handling and clean shutdown.
7. Validate crash recovery, forced termination, simulated I/O failures, filesystem behavior and power-loss assumptions on supported hardware.
8. Validate backup, restore, integrity checking, retention, compaction and recovery from damaged archives.
9. Only after these checks may the exact version be pinned and used by a production service.

Until the gate is complete, backend-neutral contracts may be developed, but no production redb dependency or claim of durable history may be introduced.

## 7. Alternatives evaluated

### SQLite

Not selected. SQLite is a mature relational database, but its engine is C. Using a Rust wrapper or compiling SQLite into the application does not make the engine Rust-native and conflicts with AureaOS's explicit implementation-language rule.

### Fjall

Not selected as the initial backend. Fjall is a credible Rust-native LSM-tree engine with keyspaces, optional serializable transactions and background maintenance. Its documented durability model requires explicit persistence decisions: ordinary operations flush to OS buffers, while disk durability requires calling the persistence API. Its documentation also states that one database cannot be loaded in parallel by separate processes. These properties are manageable, but add operational choices and do not provide a decisive advantage for AureaOS's initial small, per-service desktop archives. Re-evaluate it if write-heavy or large append-oriented workloads emerge.

### Custom engine

Rejected. Building and maintaining page formats, journaling, locking, recovery and crash consistency would create a disproportionate long-term maintenance burden.

## 8. Backend replacement

Aurea Storage owns a private backend boundary. It isolates redb from domain services and preserves the ability to migrate data if a future engine is required.

This is not a mandate to build multiple backends now. A second backend is added only for a demonstrated requirement and must include a lossless, versioned migration path.

No public API is allowed to expose the backend choice.

## 9. Implementation sequence

1. Create the backend-neutral Aurea-APIs/aurea-storage crate with explicit modules for errors, archive identity/configuration, records, transactions, backend contracts and policy.
2. Keep the public crate independent of redb, SQLite, filesystem paths and concrete engine types.
3. Complete the upstream release gate; only then add a private redb adapter crate/module.
4. Define versioned record encoding, key namespaces and index conventions in the backend implementation, not in application APIs.
5. Implement migration, integrity inspection, recovery and backup/restore foundations as separately owned modules.
6. Integrate Clipboard History as the first real storage consumer through the shared contracts.
7. Reuse the same infrastructure for Preferences, Notifications, Sessions and other services where persistent structured data is required.
8. Validate crash recovery, power-loss behavior, backup/restore, concurrent access, migrations and corrupted-archive handling before production use.

## 10. Non-goals

- Reimplementing a general-purpose database engine.
- Exposing database APIs or storage paths to applications.
- Sharing one mutable database file among unrelated services.
- Claiming encryption at rest before a key-management design is selected.
- Treating database-engine durability as a substitute for application-level backups and recovery policy.
- Adding multiple interchangeable backends without a demonstrated requirement.

## 11. References

- redb releases: https://github.com/cberner/redb/releases
- redb source and design: https://github.com/cberner/redb
- redb crate documentation: https://docs.rs/redb/latest/redb/
- Fjall documentation and durability model: https://docs.rs/fjall/latest/fjall/
- Fjall releases: https://github.com/fjall-rs/fjall/releases
- Decision record: decisions/ADR-0001-embedded-storage-backend.md
