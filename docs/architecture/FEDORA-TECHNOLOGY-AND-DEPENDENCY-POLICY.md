<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Fedora Technology and Dependency Policy

- Status: Adopted baseline for AureaOS Roma 1.0
- Applies to: Fedora image, native system dependencies, Rust workspace, CI and build tooling
- Target: Fedora Linux 45, x86_64
- Last reviewed: 10 December 2026

## 0. Scope of the Fedora baseline

This policy governs the **current Fedora 45 Roma 1.0 development and deployment baseline**. It does not define the permanent AureaOS product architecture. The approved long-term direction is a distribution-replaceable AureaOS framework, with Fedora as the first deployment provider. See [AureaOS Native Framework Architecture](AUREAOS-NATIVE-FRAMEWORK-ARCHITECTURE.md) and the [Framework Ownership Map](AUREAOS-FRAMEWORK-OWNERSHIP-MAP.md), especially section 10.

Until another deployment profile is implemented and qualified, Fedora remains the only supported baseline described by this policy. Do not remove Fedora-specific build, boot, package, security or update integration speculatively. Future providers must satisfy the same AureaOS-owned contracts and pass independent release qualification.

## 1. Governing principle

**Fedora is AureaOS's technology and package baseline. AureaOS builds its product on Fedora; it does not maintain a parallel distribution of system libraries.**

Prefer the versions, patches, compiler, native libraries and platform services shipped by the enabled Fedora 45 repositories. AureaOS owns product behavior, desktop policy, user experience, service contracts and first-party applications. Fedora and upstream projects provide the maintained mechanisms underneath those contracts.

The Fedora package version is the default compatibility target. Do not select a newer upstream release, bundle a private copy, or pin an alternate implementation merely because it exists. An exception requires a concrete technical reason, a documented owner and a validation plan.

## 2. Package source hierarchy

Use this order when selecting a dependency:

1. **Fedora 45 RPM package** for operating-system components, native libraries, drivers, services, compiler toolchains and development headers.
2. **Fedora-packaged Rust crate** when it is available, maintained, API-compatible and practical to consume in the chosen build/packaging flow.
3. **Cargo registry dependency** when no suitable Fedora package exists, or when Cargo is the technically appropriate way to build an application-private Rust dependency graph.
4. **Git dependency or AureaOS fork** only when a released package cannot provide a required capability and a narrow, reviewable patch is necessary.

A package's presence in Fedora does not automatically make it suitable as a direct Rust dependency. In particular, RPM-packaged native libraries and Cargo crates have different linking, source and update models. Choose the integration model deliberately; do not mix package managers in ways that make builds non-reproducible.

## 3. Native platform dependencies

Fedora owns and supplies the platform implementations wherever possible:

- Kernel, firmware, systemd, udev and device management.
- DRM/KMS, libdrm, GBM, Mesa, EGL and OpenGL ES.
- Wayland libraries and protocol definitions.
- libinput, libseat and xkbcommon.
- PipeWire, WirePlumber and GStreamer components.
- FreeType, fontconfig and other native font infrastructure.
- Networking, audio, multimedia codecs and system services selected for the image.

AureaOS must not maintain parallel copies of these libraries, drivers, device databases, session managers or general-purpose backends. Use Fedora development packages to compile against the same ABI family that the image will ship. Build-only headers and tools must be removed from the final image when they are not runtime requirements.

The compositor implementation is currently absent. Wayland, DRM/KMS, GBM and EGL/OpenGL ES are platform technologies whose future use must be decided through the native service architecture.

## 4. Rust toolchain baseline

The workspace uses Rust Edition 2024 and Cargo resolver 3. Fedora 45 currently ships Rust/Cargo 1.100.0 in its stable updates repository. Therefore the workspace declares Rust 1.100 as its minimum supported toolchain, and the Fedora 45 package is the canonical build compiler.

- CI installs `rust`, `cargo` and `rustfmt` from Fedora 45 DNF repositories.
- Local development should use the Fedora-provided Rust toolchain for the target release.
- Do not use a separately installed rustup toolchain as the default CI compiler.
- Re-evaluate the declared minimum when the Fedora release baseline changes or when a required dependency raises its actual minimum.
- Rust is a build-time toolchain. It is not required in the installed runtime image unless a specific runtime component demonstrably needs it.

The former compositor-specific source pin is no longer part of the current architecture. Rust toolchain policy is governed by the workspace `rust-version` and the Fedora 45 build environment.

## 5. Cargo dependencies and version constraints

Cargo remains the build and dependency-resolution system for AureaOS Rust crates.

- Prefer normal compatible version requirements (for example, `"1.2"`) over exact pins.
- Exact pins (`=`) are exceptions, not the default. Keep one only for a demonstrated API incompatibility, security/behavior regression, upstream fork alignment or reproducibility requirement that cannot be handled by the lockfile.
- Every exact pin must have a nearby comment or an architecture/dependency record explaining why it exists and what condition permits removing it.
- Do not mass-remove exact pins without compiling and testing the affected component. Relax constraints incrementally, one dependency family at a time.
- Commit `Cargo.lock` for the application/workspace build so a given source revision resolves reproducibly.
- Refresh the lockfile using the Fedora 45 Cargo toolchain, then run the relevant workspace checks.
- Do not downgrade dependencies solely to accommodate an obsolete compiler that is below the project's declared Fedora baseline.
- Git dependencies must use immutable commit revisions. Record the upstream project, exact revision, local patch purpose, and criteria for rebasing or retiring the fork.

Cargo registry crates are not a substitute for Fedora's native platform libraries. Where a crate wraps a system library, use the Fedora ABI and development package rather than compiling a second copy of the native implementation.

## 6. Exceptions and review

An exception to the Fedora-first rule is acceptable only when all of the following are recorded:

1. The capability that Fedora's package does not provide, or the concrete defect in the Fedora version.
2. Why an AureaOS adapter or configuration cannot solve the issue.
3. The selected upstream version/revision and license.
4. Security and maintenance ownership.
5. The tests and hardware/platform configurations used to validate it.
6. A removal, upgrade or upstreaming condition where applicable.

Do not add an abstraction, private library copy or new dependency merely in anticipation of a possible future need.

## 7. CI and release validation

CI must use the same Fedora release family and native development packages as the image build. The canonical Rust quality job must report the compiler and Cargo versions and compile the components in the active development block. Deferred components must be explicitly identified rather than silently treated as validated.

Before integrating a dependency or toolchain change into `main`:

- Resolve the lockfile using Fedora's Cargo.
- Run formatting and the relevant crate tests.
- Compile the affected native feature sets against Fedora development packages.
- Run the architecture boundary checks.
- Validate the complete workspace before release qualification.
- Keep ISO creation, structural validation, virtual boot and physical hardware testing as separate evidence levels.

A green partial CI job is not a full-workspace or release qualification.

## 8. Updates and installed-system policy

Fedora repositories are the source of truth for the Fedora-derived package baseline and for the build inputs used to create AureaOS images.

The existing installed-system update policy remains unchanged by this document: Aurea Update is intended to be the supported update authority. Direct DNF update isolation must not be considered implemented until runtime repository policy is actually enforced and Aurea Update has verified packages, signatures, staged deployment, rollback and recovery. Do not disable or remove Fedora update mechanisms before those release requirements are implemented and tested.

## 9. Current implementation notes

- Fedora 45 repositories are configured in `tools/iso/fedora/config.xml`.
- The image build installs Fedora's native compiler and development packages, then removes build-only packages from the final image.
- The compositor is being reconstructed around AureaOS-owned services and Fedora's maintained Linux graphics/session interfaces.
- The Cargo graph still contains exact version constraints. This policy does not silently declare all of them unnecessary: they must be audited by crate and relaxed only with compatibility evidence.
- The current CI workflow intentionally scopes its compile/test gate to selected crates while other blocks are deferred. The full-workspace MSRV job was removed as a separate Rust 1.85 test and replaced with the Fedora toolchain baseline; full-workspace validation remains a distinct requirement before integration/release.

## References

- [Fedora 45 Rust package](https://packages.fedoraproject.org/pkgs/rust/rust/fedora-45.html)
- [Fedora 45 updates Rust package](https://packages.fedoraproject.org/pkgs/rust/rust/fedora-45-updates.html)
- [Fedora 45 release announcement](https://www.redhat.com/en/blog/announcing-fedora-45)
- [Platform Independence and Adapter Architecture](PLATFORM-INDEPENDENCE-AND-ADAPTERS.md)
- [Fedora Base](FEDORA-BASE.md)
- [Universal Desktop and Technology Strategy](UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md)
