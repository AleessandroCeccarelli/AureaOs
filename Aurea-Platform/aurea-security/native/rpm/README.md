<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS RPM Native Boundary

- Status: architecture boundary defined; no native RPM adapter is enabled yet.
- Owner: `aurea-security`.
- Supported implementation language: Rust.
- Native dependency: Fedora's RPM C library (`librpm`), accessed through the Rust `librpm` bindings.
- C++: not required by the selected RPM interface and therefore not introduced.

## 1. Purpose

This directory documents the only permitted boundary between AureaOS Rust
security code and the host RPM implementation. It is intentionally separate
from the Rust application logic. The directory is not a second package
manager, does not own RPM transactions, and must never mutate the system RPM
database during process identity resolution.

The Rust adapter is the owner of policy, bounds, error handling, package
identity normalization, provenance correlation, manifest validation and
process attribution. RPM is queried only for authoritative installed-package
metadata.

## 2. Why no C++ bridge is used

Fedora's `rpm-devel` package provides the RPM C library and its public
headers. The upstream `librpm.rs` project provides an idiomatic Rust wrapper
around that C API. A C++ bridge would add another ABI, build toolchain and
failure boundary without providing a capability required by this design.

The selected integration path is therefore:

`aurea-security (Rust) -> librpm.rs (Rust bindings) -> librpm C API -> RPM 6.1`

This is not a claim that Fedora 45 compatibility has already been validated.
The upstream binding currently documents Fedora 44 / RPM 6.0 as tested.
Fedora 45 / RPM 6.1 must pass the adapter build and integration gate before
the runtime catalog can be enabled.

## 3. Isolation rules

- Keep RPM-specific code in a dedicated Rust module tree, separate from
  application identity policy and public desktop APIs.
- Do not expose librpm types, pointers, handles, iterators or error objects
  outside the RPM adapter module.
- Convert native values immediately into bounded AureaOS-owned Rust types.
- Own and release every native handle in the same adapter layer; use RAII.
- Serialize access where librpm requires it and document RPM database lock
  behavior. Never bypass RPM's database consistency mechanisms.
- Do not invoke `rpm`, `dnf`, shell commands or Python subprocesses.
- Runtime lookup is read-only: no database rebuild, key import, package
  transaction, repository refresh or configuration mutation.
- Never infer host device/inode from RPM `FILEDEVICES` or `FILEINODES`.
- Fail closed on unsupported RPM versions, malformed headers, missing file
  digests, ambiguous owners, inconsistent snapshots or unknown metadata.
- Keep the installer transaction and provenance writer outside this
  read-only runtime adapter; only a verified completed transaction may
  publish signer and origin evidence to the protected ledger.

## 4. Optional C++ quarantine — only if future evidence requires it

A C++ shim is explicitly not part of the current implementation. If a future
RPM/libdnf capability is proven unavailable through librpm's C API and a
C++ dependency becomes unavoidable, it may exist only under:

`Aurea-Platform/aurea-security/native/rpm-bridge/`

That directory must contain the complete C++ source, headers, build rules and
its own security documentation. It must not be added as a Rust workspace
crate or linked directly into unrelated AureaOS components.

The only permitted interface across that boundary is a versioned, narrow C
ABI with opaque handles and fixed-width scalar values / caller-owned bounded
buffers. No C++ classes, STL containers, exceptions, RTTI objects, templates,
allocators or ownership-crossing objects may cross the ABI. Every exported
function must be `extern "C"`, `noexcept`, return an explicit status code,
validate all pointers and lengths, and translate exceptions internally.
Rust must treat every returned byte and status as untrusted input and validate
it again.

The bridge must:
- have no independent policy decisions and no authority to authenticate an
  application;
- perform only the minimum native operation unavailable through the C API;
- never accept arbitrary paths, shell fragments, repository URLs or caller
  supplied package identities;
- expose no transaction, key-management or database-write operation to the
  runtime catalog;
- compile with exceptions contained at the boundary and with hardening
  flags appropriate to the Fedora toolchain;
- be reviewed and tested independently, including malformed-input and
  failure-path tests.

The existence of this reserved path is not permission to add C++ now.
A C++ implementation requires a documented technical justification and
review of the ABI before any source is added.

## 5. Enablement gate

The Rust RPM adapter remains unavailable to production authentication until
all of the following are demonstrated on the AureaOS Fedora 45 build image:

1. Build against the exact installed RPM 6.1 development headers and runtime.
2. Open the system RPM database read-only and enumerate installed packages.
3. Resolve exact file ownership without shelling out.
4. Extract a stable installed header identity/checksum and file digest metadata.
5. Handle RPM database locks and concurrent package transactions safely.
6. Prove that a process executable's opened descriptor identity matches the
   manifest-declared package file in the process root/mount namespace.
7. Match the exact package identity to a completed installer provenance
   record containing verified signer fingerprint, origin and manifest
   binding.
8. Demonstrate fail-closed behavior for missing, duplicate, stale and
   inconsistent records.

Until this gate is met, the production RPM application resolver must remain
fail-closed. A successful crate build alone is not sufficient evidence.
