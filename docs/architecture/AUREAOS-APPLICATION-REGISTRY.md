<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application Registry

- Status: architecture contract; the runtime catalog and installer writer are not yet production implementations.
- Owner: AureaOS Platform / Aurea Security.
- Scope: stable application identity and installation provenance across package backends.
- Initial deployment backends: RPM and Flatpak. Neither backend defines the public application identity model.

## 1. Ownership rule

AureaOS owns the application registry, application identifiers, manifest schema, trust policy, permission declarations, provenance records and runtime identity contract.

The underlying Linux distribution and package managers are infrastructure providers. They may report package metadata and installation events, but they do not define AureaOS application identity or capability policy.

Changing the base distribution must require a new or replacement package adapter, not a redesign of the application API, permission broker or registry schema.

## 2. Registry responsibilities

The registry is the trusted source for:

- stable `ApplicationId` and validated application manifest;
- declared executable entry points and their package-relative paths;
- installed deployment identity and package-instance references;
- installer transaction provenance and signer/origin evidence;
- manifest digest and schema version;
- installation scope and lifecycle state.

The registry is not a permission-grant store. Declared capabilities are application metadata; only Aurea Security's PermissionBroker may turn a request into an authorization decision.

## 3. Layer boundaries

### AureaOS core

The core owns the versioned manifest, identity semantics, capability vocabulary, registry query contract and permission policy. These contracts must not expose RPM NEVRA, Flatpak refs, OSTree commit IDs or distribution-specific paths as application identity.

### Installer and registry writer

A privileged AureaOS installer component validates a manifest, verifies the package/deployment through the selected backend, and writes a durable provenance record only after the installation transaction has completed successfully. Writes must be atomic, serialized against package transactions and recoverable after interruption.

The registry writer must reject conflicting application IDs, duplicate executable bindings, incomplete transactions, unapproved signers/origins and manifest digest mismatches. Removal and upgrade must update the registry as part of the corresponding transaction lifecycle.

### Platform package adapters

An adapter translates backend-specific evidence into the common registry contract.

- RPM adapter: queries the native RPM database/library, verifies installed file ownership and package signer/provenance, and correlates the exact package instance with the AureaOS installer ledger.
- Flatpak adapter: verifies the deployed application, mount/deployment relationship, OSTree commit signature and AureaOS manifest binding.
- Future adapters may support another package manager or image format without changing the public manifest or application ID.

A package manager's own database entry, desktop file, process name, executable basename or application-supplied ID is never sufficient proof by itself.

## 4. Runtime process attribution

The trusted runtime resolver obtains process credentials and kernel evidence from the operating system, revalidates the process instance, and asks the selected platform adapter to match the exact executable file identity to one registry record.

Resolution succeeds only when exactly one installed application matches. Missing, stale, ambiguous, unverifiable or concurrently changing evidence is denied. No fallback to caller-supplied identity is permitted.

The resulting authenticated application context contains the AureaOS ApplicationId and capabilities from the trusted installed manifest. It is created only inside the trusted service boundary and is not deserializable from an application request.

## 5. Storage and integrity

Registry records are stored in an AureaOS-owned, root-controlled location using bounded, versioned records and atomic replacement. Runtime readers open files without following symlinks and validate the file descriptor, owner, mode and every parent directory. The reader rejects unexpected hard-link counts, non-regular files, oversized content, duplicate JSON keys, unknown schema fields and unsupported versions.

The RPM provenance ledger parser and manifest parser already provide strict content validation, but they do not authenticate the filesystem location or implement writes. Those functions remain separate implementation requirements. Storage integrity checks do not replace package signature verification or filesystem provenance checks.

## 6. Security invariants

1. Application identity is assigned by AureaOS, never by the process being authenticated.
2. Package format is an adapter detail, not a public API concept.
3. Manifest declarations do not grant permissions.
4. Only verified installation provenance can bind a manifest to installed executables.
5. Every process must match one exact declared executable and one unambiguous installed application.
6. Updates, removals and interrupted transactions cannot leave stale trusted identities.
7. All failures and ambiguous states fail closed.
8. RPM and Flatpak adapters must pass the same backend-independent registry conformance tests.

## 7. Implementation status and next work

Already present:
- shared versioned application and capability contracts in `aurea-desktop-api`;
- strict version-1 manifest parser with structural JSON validation;
- typed RPM package/provenance contracts and bounded ledger parser;
- Flatpak deployment/signature verification contracts and resolver;
- Linux process evidence collection and the `TrustedInstalledApplicationCatalog` seam;
- durable application permission-grant repository in Aurea Security.

Still required:
- a privileged AureaOS registry writer and authenticated root-owned record store;
- RPM native database/signature adapter and transaction integration;
- trusted Flatpak deployment source and AureaOS manifest binding;
- one backend-neutral registry catalog implementing `TrustedInstalledApplicationCatalog`;
- upgrade/removal/recovery handling and concurrency protection;
- authenticated IPC composition with the production PermissionBroker;
- backend-independent conformance tests and Fedora 45 integration validation.

The existing parsers and interfaces are foundations, not proof that installed applications are currently authenticated at runtime. Do not enable production permission or Clipboard IPC paths until the trusted registry catalog and broker composition are complete.
