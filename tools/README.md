<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Development and Build Tools

This directory contains maintained scripts, generators, validators and build-time support utilities. It is not a destination for runtime application code or generated release artifacts.

## Tool areas

- **`architecture/`** — checks and audits for repository and component boundaries.
- **`assets/`** — source-asset validators and deterministic artwork/theme generators. Editable masters remain in `Aurea-Design/`.
- **`build/`** — build orchestration and developer build helpers.
- **`dependencies/`** — focused dependency probes, metadata and compatibility checks.
- **`diagnostics/`** — opt-in collectors for native hardware-test reports and previous-boot diagnostics.
- **`emoji/`** — emoji catalogue and asset preparation utilities.
- **`installer/`** — installation and system-provisioning helpers.
- **`iso/`** — Fedora 45 KIWI image construction, configuration and Live-image validation.
- **`security/`** — security-focused audits and validation helpers.

## Ownership rules

1. Keep each script focused on one task and give it one clear owner.
2. Resolve repository paths relative to the script location or an explicitly supplied repository root; do not rely on the caller's current working directory.
3. Keep generated output in an explicitly selected output directory. Never overwrite editable masters.
4. Make generators deterministic where practical and document required Fedora build dependencies.
5. Keep build-host tools separate from packages installed into the target AureaOS image.
6. Do not make routine development scripts silently run tests, builds or destructive cleanup unless that behavior is explicit.
7. Keep test suites and CI workflow definitions in their own dedicated locations; tools may support them but do not replace them.
8. Do not commit transient logs, caches, temporary downloads or build products unless they are deliberate, documented project artifacts.

The root Cargo workspace and Fedora KIWI configuration remain the authoritative sources for Rust crate membership and Live-image composition respectively.


## Optional standalone applications / Applicazioni autonome facoltative

### English

- `aurea-image/` is a standalone Python/Tk desktop utility for authoring optional AAIB icon bundles. It is outside the Cargo workspace and is not part of the ISO build.

### Italiano

- `aurea-image/` è un'applicazione desktop autonoma Python/Tk per creare bundle icone AAIB facoltativi. È fuori dal workspace Cargo e non fa parte della compilazione della ISO.
