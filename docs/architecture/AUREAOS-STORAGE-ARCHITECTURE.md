<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Storage Architecture

- Status: approved architectural direction; implementation not started.
- Platform: AureaOS Roma 1.0 on Fedora Linux 45.
- Native implementation language: Rust.
- Initial embedded storage engine: redb (pure-Rust key-value database).
- Public application boundary: Aurea Desktop API and authenticated system-service IPC; database handles and storage files are never public.

## 1. Decision

AureaOS-owned system components, services, storage infrastructure and first-party applications are implemented natively in Rust. The platform must not embed another-language interpreter, wrap a foreign database engine through FFI, or introduce language-translation bridges into its core architecture.

Aurea Storage is the platform-owned persistence infrastructure. Its initial embedded engine is redb, a pure-Rust, transactional key-value database. redb provides ACID transactions, MVCC, crash-safety, savepoints/rollback and integrity checking. Its upstream project declares the format stable and the project stable and maintained.

SQLite is not selected because its storage engine is implemented in C and would introduce a foreign-language engine behind Rust bindings. A Rust wrapper does not change the implementation language of the engine.

AureaOS will not implement a general-purpose database engine from scratch. That would duplicate complex durability, concurrency and recovery work without a compelling product requirement.

## 2. Scope and responsibilities

Aurea Storage owns the shared persistence infrastructure:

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

## 5. redb-specific design constraints

redb is a key-value store, not a relational SQL database. Aurea Storage must therefore own the domain data model and index strategy.

- Use explicit, versioned key namespaces and typed record codecs.
- Keep serialized record formats owned by AureaOS; do not make upstream Rust type layouts the long-term on-disk contract.
- Define indexes for every supported query and pagination path.
- Keep write transactions short and never hold them across UI, IPC or unbounded I/O.
- Use bounded values and bounded worker queues.
- Treat a database integrity failure as a recoverable service/storage fault; never silently recreate an archive and discard user data.
- Use explicit backup/restore procedures and test them before declaring a service durable.
- Pin an exact redb version in Cargo.lock and review every major-version storage-format or locking change before upgrading.

The initial redb major version and exact crate version are pinned only after the repository's Rust MSRV, dependency tree, license, Fedora packaging, filesystem behavior and upgrade/recovery requirements have been checked. The current workspace MSRV is Rust 1.100; compatibility must be verified rather than assumed.

## 6. Backend replacement

Aurea Storage owns a private backend boundary. It exists to isolate redb from domain services and to preserve the ability to migrate data if a future engine is required.

This is not a mandate to build multiple backends now. Only redb is the approved initial implementation. A second backend is added only for a demonstrated requirement and must include a tested, lossless migration path.

No public API is allowed to expose the backend choice.

## 7. Implementation sequence

1. Create the `aurea-storage` crate and its explicit module boundaries.
2. Define typed storage errors, archive identity, lifecycle and transaction contracts.
3. Add the redb backend behind a private adapter.
4. Define versioned record encoding and index conventions.
5. Implement migration, integrity inspection, recovery and backup/restore foundations.
6. Integrate Clipboard History as the first real storage consumer.
7. Reuse the same infrastructure for Preferences, Notifications, Sessions and other services where persistent structured data is required.
8. Validate crash recovery, power-loss behavior, backup/restore, concurrent access, migrations and corrupted-archive handling before production use.

## 8. Non-goals

- Reimplementing a general-purpose database engine.
- Exposing database APIs or storage paths to applications.
- Sharing one mutable database file among unrelated services.
- Claiming encryption at rest before a key-management design is selected.
- Treating database-engine durability as a substitute for application-level backups and recovery policy.

## 9. References

- redb documentation: https://docs.rs/redb/latest/redb/
- redb project and design: https://github.com/cberner/redb
