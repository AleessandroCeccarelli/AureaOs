<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application Installation Manifest

- Status: version 1 format specified; a bounded Rust parser and unit tests are implemented. Installer consumption and runtime RPM catalog integration remain pending.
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
2. Resolve the package owner of that exact installed file through the trusted RPM library/database adapter; never invoke `rpm -qf` through a shell.
3. Prove that the package is in the AureaOS-approved signer/provenance policy and that the package installation record is consistent with the trusted installation transaction record.
4. Open the manifest and executable using descriptor-relative traversal without following symlinks; validate regular-file type, ownership, parent directory chain, mode and bounded size.
5. Match the executable's device/inode identity to the manifest-declared package-relative path. Reject aliases, hard-link ambiguity, symlink escapes, deleted executables, multiple package owners and package transaction races.
6. Confirm the manifest application ID and package record agree with the installer's trusted package-to-application binding.

A package may declare multiple executables, but each process is attributed only to the exact declared executable entry. Package membership alone must not make every binary in that RPM the same application.

## 4. RPM provenance boundary

RPM database ownership answers which installed package claims a file; it does not, by itself, prove that the package came from an approved signer. The trusted RPM adapter must use native RPM/libdnf interfaces and an AureaOS-owned provenance policy.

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

The parser is implemented in `Aurea-Platform/aurea-security/src/linux/application_manifest.rs`. It enforces the 64 KiB input bound, UTF-8, schema version, typed application validation, unknown-field rejection, duplicate typed-field rejection, executable count/ID/path constraints and package-relative path normalization. Unit tests cover valid input, unknown fields, duplicate application fields, unsupported versions and unsafe paths. The parser does not yet implement installer writes, RPM database access, signature verification, provenance storage or process-to-package attribution. JSON duplicate object keys that collide only through unknown nested metadata are rejected by the strict typed schema where applicable; any future free-form metadata must use an explicit duplicate-key-rejecting parser. Until those components exist and are verified on Fedora 45, `LinuxInstalledUnixApplicationResolver` remains a fail-closed integration seam and must not authenticate RPM applications in production.
