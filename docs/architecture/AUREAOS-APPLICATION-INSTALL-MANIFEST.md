<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application Installation Manifest

- Status: version 1 manifest parser and a bounded RPM provenance-ledger parser are implemented with strict JSON validation and unit tests. The privileged ledger writer, filesystem authentication, native RPM catalog and runtime integration remain pending.
- Encoding: UTF-8 JSON.
- Canonical location: package-owned `/usr/share/aureaos/applications/<application-id>/manifest.json`.
- Maximum file size: 64 KiB.
- Maximum JSON nesting depth: 16.
- Duplicate object keys: rejected at every depth.
- Unknown fields: rejected in version 1.
- API compatibility: the embedded `api_version` must be compatible with the running platform.
- Trust: the file is data, never a signature or proof of package provenance by itself.

## 1. Canonical document

Version 1 uses one envelope. The `application` object mirrors the semantic fields of `aurea_desktop_api::application::ApplicationManifest`; `executables` binds explicit launchable entry points to package-owned paths.

```json
{
  "schema_version": 1,
  "application": {
    "id": "org.aureaos.example",
    "name": "Example",
    "version": "1.0.0",
    "api_version": { "major": 1, "minor": 2 },
    "summary": "Example application",
    "capabilities": ["notifications", "clipboard-read"],
    "ai": null
  },
  "executables": [
    {
      "id": "main",
      "path": "usr/bin/aurea-example"
    }
  ]
}
```

The example is illustrative. A production parser must deserialize the complete `application` object into the shared API type and call its semantic validator. `summary` and `ai` may be omitted where the API contract defines defaults. `capabilities` may be omitted and then means no declared capabilities. `executables` is mandatory and non-empty.

## 2. Field rules

- `schema_version`: unsigned integer exactly `1`. Unsupported versions fail closed.
- `application`: required object; no unknown fields. `id`, `name`, `version` and `api_version` are required. The shared `ApplicationManifest::validate` rules apply.
- `executables`: 1–64 entries. Each entry has exactly `id` and `path`.
- Executable `id`: 1–64 ASCII characters; first character lowercase alphanumeric; remaining characters lowercase alphanumeric, `.`, `_` or `-`; unique within the manifest.
- Executable `path`: normalized package-relative path, 1–1024 UTF-8 bytes. Must not begin with `/`; must not contain empty, `.` or `..` components, backslashes, NUL or control characters. No globbing, environment expansion, shell syntax or symlink traversal is permitted.
- Capability names use the shared Rust enum's kebab-case serialization. A capability declaration is metadata only; it is never a grant.
- Duplicate keys, duplicate executable IDs, duplicate capabilities, invalid identifiers, unknown fields, trailing JSON values, malformed UTF-8 and resource-limit violations are rejected.

## 3. Executable binding

The path is interpreted relative to the verified package payload root, not relative to the process working directory and not relative to an arbitrary filesystem root.

At runtime the catalog must:
1. Resolve the executable file identity from the live process using kernel process evidence.
2. Resolve the process executable's package-relative path against the exact installed RPM file list through the trusted native RPM database adapter; never invoke `rpm -qf` through a shell. The adapter must account for the process mount namespace and reject path aliases or ambiguous package ownership.
3. Prove that the package is in the AureaOS-approved signer/provenance policy and that the package installation record is consistent with the trusted installation transaction record.
4. Open the manifest and executable using descriptor-relative traversal without following symlinks; validate regular-file type, ownership, parent directory chain, mode and bounded size.
5. Open the manifest-declared executable through descriptor-relative traversal in the process root/mount context, compare the opened object's device/inode with the kernel-pinned `/proc/PID/exe` descriptor, and verify its content against the trusted package file digest where RPM metadata provides one. Reject aliases, hard-link ambiguity, symlink escapes, deleted executables, multiple package owners and package transaction races.
6. Confirm the manifest application ID and package record agree with the installer's trusted package-to-application binding.

A package may declare multiple executables, but each process is attributed only to the exact declared executable entry. Package membership alone must not make every binary in that RPM the same application.

## 4. RPM provenance boundary

RPM database ownership answers which installed package claims a file; it does not, by itself, prove that the package came from an approved signer. The trusted RPM adapter must use the RPM C library through its Rust bindings and an AureaOS-owned provenance policy.

The installer must record a durable, root-owned installation provenance record containing at least:
- package NEVRA and RPM header identity/digest;
- signer fingerprint and signature verification result;
- repository or local-install origin and the policy decision that admitted it;
- transaction identity and completion state;
- the manifest digest and application ID associated with the package.

The record must be committed only after successful package signature verification and transaction completion. The catalog must reject missing, stale, inconsistent or partially written records. A package that was manually added to the RPM database without an approved provenance record is not an authenticated AureaOS application.

The exact RPM API calls, header tags, keyring integration, transaction hooks and database-lock strategy must be implemented and tested against Fedora 45 before this contract is marked production-ready. No shell command, package name, executable basename, UID allow-list or root ownership check may substitute for this proof.

## 5. Installation layout and ownership

The installer owns the manifest location. The containing directories and manifest must be root-owned and not writable by the application user. The RPM package must own the manifest file and every declared executable. The runtime catalog opens files with no-follow semantics and validates each parent directory; pathname string comparisons are insufficient.

If an application spans multiple RPMs, the installer must create one explicit application binding record listing the exact package instances and executable declarations. Ambiguous ownership is denied. A manifest must never be accepted from a user-writable configuration directory.

## 6. Compatibility and evolution

Version 1 is strict: no unknown fields and no silent coercion. Any incompatible schema change increments `schema_version`. New optional fields require a later schema version unless the v1 parser is explicitly updated in a backwards-compatible, reviewed release. API compatibility remains independently governed by `api_version`.

The parser must have tests for valid fixtures, duplicate keys at nested levels, unknown fields, unsupported versions, oversized input, excessive depth, invalid UTF-8, duplicate executable IDs, path traversal, absolute paths, backslashes, control characters, empty executable lists and incompatible API versions.

## 7. Security status

The parser is implemented in `Aurea-Platform/aurea-security/src/linux/application_manifest.rs`. It enforces the 64 KiB input bound, UTF-8, schema version, typed application validation, unknown-field rejection, duplicate typed-field rejection, executable count/ID/path constraints and package-relative path normalization. Unit tests cover valid input, unknown fields, duplicate application fields, duplicate keys in nested objects, escaped-equivalent duplicate keys, excessive nesting, unsupported versions and unsafe paths. The parser now performs a complete JSON token-tree pass before typed deserialization. It rejects duplicate object keys at every depth (including keys with equivalent JSON escapes), rejects nesting beyond 16 containers, and requires the input to contain exactly one JSON value. Typed deserialization then rejects unknown fields and applies the shared application validator. The parser does not yet implement installer writes, RPM database access, signature verification, provenance storage or process-to-package attribution. Until those components exist and are verified on Fedora 45, `LinuxInstalledUnixApplicationResolver` remains a fail-closed integration seam and must not authenticate RPM applications in production.


## 8. RPM adapter implementation boundary

The security crate now defines `RpmPackageInstance`, `RpmFileIdentity`,
`RpmSignerIdentity`, `RpmInstallProvenance`, `RpmProvenancePolicy` and
`VerifiedRpmPackage` in `linux/rpm_provenance.rs`. The policy rejects
unapproved signer fingerprints/origins, incomplete transactions, malformed
SHA-256 digests and manifest-digest mismatches. The verified-evidence type
has private fields and can only be constructed inside the Linux security
module by a future backend adapter.

These are typed contracts and policy checks, not a native RPM implementation.
No RPM database query or cryptographic signature check is performed yet.

The candidate native binding is the Rust `librpm` wrapper from
`rpm-software-management/librpm.rs`. Its current API exposes RPM database
queries, package file metadata and signature/digest verification for RPM
package files. Its own README currently lists Fedora 44 among tested
distributions, not Fedora 45; integration must therefore be gated on a
Fedora 45 build and hardware/image validation. The crate requires the native
RPM development library and bindgen at build time. We must verify exact
database header verification behavior and installed-package provenance
semantics before depending on it; verifying a downloaded RPM file is not
automatically equivalent to proving the signer of an already-installed
rpmdb header.

The next adapter must use the supported librpm Rust binding to enumerate exact installed package file lists and obtain the installed header checksum. It must resolve the manifest-declared package-relative path, validate the actual opened executable object against the process-pinned device/inode, and compare available package file digests. It must reject zero or multiple owners and correlate the exact installed header identity with a root-owned installer provenance ledger. The adapter must not mutate RPM keys or the RPM database during identity resolution. It must not interpret RPM `FILEDEVICES` or `FILEINODES` tags as host filesystem device/inode values.


## 9. RPM provenance ledger parser

The security crate now exposes `parse_rpm_provenance_ledger`. Version 1 accepts
a bounded JSON envelope containing 1–4096 package provenance records. The
parser reuses the manifest's strict JSON structural pass, so duplicate keys at
any nesting level and excessive nesting are rejected before typed
deserialization. Unknown fields, unsupported versions, incomplete or
unapproved records, malformed package identity fields and duplicate package
instances are rejected.

This is a content parser and policy validator only. It does not authenticate
the ledger's filesystem location, owner, mode or parent directories; it does
not provide atomic writes or transaction hooks; and it does not query RPM or
verify package signatures. The future privileged installer must write the
ledger atomically after a completed, verified transaction. The runtime catalog
must open it without following symlinks, validate the descriptor and trusted
directory chain, and fail closed on any mismatch. No application may be
authenticated from this parser's output alone.


## 10. Descriptor-safe RPM provenance ledger reader

The security crate now exposes `read_rpm_provenance_ledger`. It accepts an
already-open descriptor for the trusted installer-state directory and opens
only the fixed `rpm-provenance.json` leaf with `openat(O_NOFOLLOW)`. It
rejects non-root-owned or group/world-writable directories, symlink or
non-regular leaves, writable or multiply-linked files, empty/oversized
content, and metadata changes during the bounded descriptor read. The
before/after snapshot compares device, inode, ownership, mode, link count,
size, and second plus nanosecond modification/change timestamps. Parsed
content still passes through the strict versioned ledger parser and active
signer/origin policy.

This closes the leaf-file access primitive only. The caller must still obtain
the directory descriptor through trusted no-follow traversal from a fixed
root-owned path, and the installer still needs an atomic privileged writer
and transaction integration. It does not authenticate RPM ownership or
signature verification, and it does not complete the native RPM catalog.


## 11. Fixed RPM provenance directory traversal

The security crate now exposes `open_system_rpm_provenance_directory`.
It anchors traversal at the filesystem root and opens the fixed directory
chain `/var/lib/aureaos/installer` one component at a time with
`openat(O_DIRECTORY | O_NOFOLLOW)`. Each opened descriptor is checked with
`fstat` for directory type, root ownership and absence of group/world write
permissions. The returned owned descriptor pins the final directory object
and can be passed directly to `read_rpm_provenance_ledger`; no caller-supplied
path is accepted.

The directory tree is intentionally not created by this reader. The future
privileged installer must provision it with restrictive ownership and modes.
If a component is absent, a symlink, writable by group/others, or not
root-owned, opening fails closed. This establishes a safe fixed-path reader
boundary, not the installer writer or package provenance itself.


## 12. Single-entry trusted RPM ledger loading

Catalog callers can now use `load_system_rpm_provenance_ledger`, which
combines fixed-root directory traversal and descriptor-relative ledger reading
in one operation. This is the preferred entry point over manually composing
the lower-level open/read functions and reduces the chance that a caller
forgets to authenticate the directory chain. It still validates recorded
signer/origin policy only; actual RPM signature verification, transaction
attestation and privileged ledger writing remain outside this reader.


## 13. PIDFD-pinned process identity snapshots

The Linux process identity resolver now opens a pidfd for the target PID before reading `/proc/<pid>/stat` and `status`. It checks the pinned process handle before and after the bounded `stat/status/stat` snapshot. If that exact process exits while metadata is collected, resolution fails closed even if the numeric PID is reused. PID zero and values outside the Linux PID range are rejected before the syscall.

This reduces PID-reuse ambiguity during process identity collection. It does not authenticate the process executable, establish package ownership, or replace descriptor-based executable/manifest verification. The pidfd is a lifetime pin and liveness signal, not a package-trust proof. Regression tests cover resolving the current process, checking a live pidfd and rejecting PID zero.


## 14. Pinned process and executable object evidence

`LinuxInstalledUnixApplicationResolver` now holds the pidfd returned by the process identity resolver across systemd corroboration and trusted catalog lookup. It checks the pinned process before and after the catalog operation and rejects a process that exits during attribution. This closes the earlier gap where the pidfd was dropped immediately after the initial procfs snapshot.

The resolver also opens `/proc/<pid>/exe` and records device, inode, mode and size from the opened file descriptor. The catalog receives these values alongside the executable path and must bind the exact device/inode to one manifest-declared package executable. The resolver recollects the evidence after catalog lookup and rejects any change, including an exec transition or namespace/cgroup change.

These are kernel-derived file/process identity signals, not package provenance. The native RPM catalog must still verify unique package ownership and approved installation provenance; no production RPM application is authenticated by this change alone.


## 15. RPM file identity comparison primitive

`RpmFileIdentity::matches_kernel_file` compares a device/inode identity supplied by a trusted adapter against the `st_dev` and inode obtained from the opened `/proc/PID/exe` descriptor. It decodes Linux `dev_t` using the kernel's extended major/minor layout and rejects zero inodes. This identity must come from an actual opened installed file, not from RPM `FILEDEVICES`/`FILEINODES` tags.

The process identity resolver also rejects PIDs outside the Linux `pid_t` range before calling `pidfd_open`, with a regression test for the upper boundary.


## 16. RPM file metadata is not host inode identity

The RPM tag reference defines `FILEDEVICES` (1095) as an abstract device identifier used for hard-link calculation and `FILEINODES` (1096) as an abstract inode number used for the same purpose. They describe package hard-link relationships; they are not the device and inode assigned by the target filesystem after installation. Therefore these tags must never be converted into `RpmFileIdentity` or compared with `stat(2)`/`fstat(2)` data.

The runtime attribution algorithm has two separate evidence sources:

- The native RPM database adapter identifies the unique installed package that declares the exact manifest-relative executable path, and supplies the installed header checksum plus package file digest metadata where available.
- The process resolver supplies the kernel-pinned executable descriptor identity. The catalog opens the declared path in the process' root and mount context, then compares that opened object's device/inode with the pinned executable descriptor. It must also verify the executable content against the package file digest and reject ambiguous path/package matches.

`RpmFileIdentity` is consequently an adapter-produced identity of an actual opened installed filesystem object. Its field names describe Linux `stat` identity, not RPM header tags. The current comparison helper remains useful, but the earlier interpretation of RPM file-device/file-inode tags as its input was incorrect and is explicitly withdrawn.

The RPM signature API for an RPM package file must not be represented as an independent cryptographic verification of a header already stored in rpmdb. The trusted installer transaction must capture signature verification and bind it to the installed header checksum in the provenance ledger. Runtime lookup then requires that exact ledger record. Fedora 45 support and the concrete adapter still require build and integration validation.


## 17. Rust RPM catalog adapter contract

The catalog implementation is Rust-only. It uses the Rust
`librpm` wrapper (`rpm-software-management/librpm.rs`) to access Fedora's
public RPM C library. The native library is an operating-system dependency;
all AureaOS catalog logic and interfaces remain Rust.

The dependency boundary is confined to the RPM adapter module inside
`aurea-security`. No librpm handle, pointer, iterator, header object or
native error type may escape that module. The adapter converts native data
immediately into bounded AureaOS-owned Rust types and owns native resources
through RAII. Application policy, provenance decisions, manifest validation,
process attribution and public APIs remain entirely Rust.

The intended read-only query path is:

1. Initialize librpm once within the adapter and open the system RPM database
   in read-only mode using the supported Rust binding.
2. Query installed package headers using exact file-list ownership lookup.
   Bound result counts and require exactly one package owner for the exact
   manifest-declared executable path.
3. Collect the installed package's name, epoch, version, release,
   architecture, header checksum and declared file metadata. Preserve the
   checksum algorithm and bytes; only SHA-256 may be mapped to the current
   ledger field. Reject unsupported checksum algorithms rather than silently
   relabeling their digest.
4. Resolve the executable in the target process root/mount namespace using
   descriptor-relative no-follow traversal. Obtain `RpmFileIdentity` from
   the opened descriptor's `fstat`, compare it to the process-pinned
   `/proc/PID/exe` identity, and verify the file content digest against RPM
   file metadata. Missing or ambiguous evidence denies attribution.
5. Match the exact installed header identity and NEVRA to one completed
   installer ledger record. The signer fingerprint and origin must have been
   captured by the privileged installer only after successful signature
   verification for the exact transaction package. Runtime lookup must not
   infer signer identity from vendor, repository label, package name or key
   presence.

No shell command, package-manager subprocess or Python helper is permitted
in the runtime catalog. Database access remains
read-only and must respect RPM's own consistency and locking rules.

The upstream Rust binding currently documents Fedora 44 with RPM 6.0 as
tested, while Fedora 45 ships RPM 6.1. Fedora 45 compatibility is therefore
an explicit build and integration gate, not an assumed fact. The adapter
must be compiled and exercised against Fedora 45's exact headers, shared
library and live RPM database before it can be enabled.

The RPM signature API for an RPM package file must not be represented as an
independent cryptographic verification of an already-installed rpmdb header.
The installer transaction remains the trust boundary for signature
verification and ledger creation. Until the Fedora 45 build, read-only
database query, exact file attribution, transaction hook and namespace-safe
file resolver are integrated and validated, the production RPM resolver
remains fail-closed. No successful native catalog integration is claimed by
this contract alone.

## 18. Installed RPM header identity: signature-header digest is not rpmdb header serialization

The ledger field `header_digest_sha256` is intended to identify the exact immutable
main header stored in the installed RPM database. It must not be populated from
NEVRA, package file metadata, payload digests, or a digest copied from an RPM
archive without a transaction-bound verification record.

RPM's `SHA256HEADER` tag (tag 273) is defined as a digest of the main header,
but RPM classifies it as a signature-header tag. It is not safe to assume that
this tag is retained as an ordinary entry in every installed rpmdb header.
The runtime adapter must test tag presence and type against the exact Fedora 45
RPM 6.1 build; absence means that this source cannot identify the installed
header.

The current `librpm.rs` 0.6.0 binding exposes `PackageHeader::get` and the
`Tag::SHA256HEADER` enum, but that alone does not establish that the tag is
available on rpmdb-returned headers. Its low-level build allowlist explicitly
does not expose `headerExport`, `headerCopy` or `headerImport`. Therefore
AureaOS must not introduce direct raw-pointer access to the private
`PackageHeader` internals or silently fall back to a package archive digest.

Before implementing the installer/runtime bridge, select and validate one
header-identity mechanism on Fedora 45:

1. Prefer a supported librpm API that returns the digest for the exact
   installed main header and whose semantics are identical at transaction
   completion and runtime lookup.
2. If the required serialization/export API is not exposed by the Rust
   binding, extend or upstream a small safe Rust wrapper around the public
   librpm API. Keep all FFI and native handles inside that adapter; do not
   leak them into AureaOS interfaces.
3. Version the ledger identity scheme if the digest representation or
   canonicalization rules differ from the current schema. Store the scheme
   identifier with the digest, and reject unknown schemes.
4. During installation, compute the identity from the exact header accepted
   by the completed transaction, after signature verification, and bind it
   to signer fingerprint, origin, transaction ID and installed NEVRA.
5. At runtime, compute the same identity from the installed rpmdb header and
   require an exact unique ledger match. If the binding cannot be reproduced,
   return an unavailable/untrusted result.

No implementation may treat `SHA256HEADER` presence on an RPM archive as
proof that the same value is available on an installed database header.
No raw librpm pointer, header handle, or unverified archive is an acceptable
substitute for this identity contract.

## 19. Preferred rpmdb identity candidate: verified installed package-file digest

A more practical identity source is available in modern RPM: the
`PACKAGEDIGESTS` and `PACKAGEDIGESTALGOS` header tags. RPM documents these as
digests calculated over the entire package file during installation and stored
in the installed package's rpmdb header. This is distinct from
`SHA256HEADER`: it identifies the exact RPM archive bytes, not just its
immutable main-header region.

This can avoid exporting or serializing a private librpm header pointer, but it
is usable only when the target RPM build actually records the tags. RPM
documentation states that no package digest is calculated or stored when
installation uses `--noverify`. Therefore the AureaOS installer must not use
that option, must configure a supported strong digest algorithm, and must
reject transactions where the installed header lacks a matching digest and
algorithm entry.

The implementation candidate is:

1. During the privileged install transaction, capture the SHA-256 digest of
   the exact RPM archive whose signature and signer fingerprint were
   successfully verified. Bind it to the completed transaction and package
   identity.
2. Ensure RPM stores the corresponding whole-package digest in the installed
   rpmdb header. Verify the tag's presence, array shape, algorithm ID and value
   against the transaction evidence; never infer that it exists merely because
   the RPM release supports the tag.
3. At runtime, read `PACKAGEDIGESTS` and `PACKAGEDIGESTALGOS` from the exact
   installed package header. Require one unambiguous SHA-256 entry and compare
   it with the installer ledger record. Missing tags, mismatched array lengths,
   unsupported algorithms, malformed hex, or multiple conflicting entries
   fail closed.
4. Rename/version the ledger identity field to make its semantics explicit,
   for example `package_file_digest_sha256` under a new ledger schema version.
   Do not silently reinterpret existing `header_digest_sha256` records.
5. Keep the signer fingerprint, origin, completed transaction ID and
   application manifest digest bound to that exact package-file digest.
6. Retain the independent descriptor-derived executable device/inode check
   and installed file-content digest verification. A package archive digest
   does not replace either check.

The Rust `librpm.rs` 0.6.0 source conditionally exposes
`Tag::PACKAGEDIGESTS` and `Tag::PACKAGEDIGESTALGOS` when the corresponding
RPM headers define those tags, and its tag-data API supports string-array and
integer-array access. This is a promising route, not yet a Fedora 45
compatibility claim: the build must confirm those cfgs and tags against Fedora
45's RPM 6.1 headers, then integration tests must install a test RPM through
the intended transaction path and read back the exact values from rpmdb.

Until that Fedora 45 experiment and transaction-binding implementation pass,
the production catalog remains fail-closed. The existing schema-1
`header_digest_sha256` field keeps its original meaning and must not be filled
with a package-file digest.
