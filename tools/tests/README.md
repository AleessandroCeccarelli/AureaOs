# AureaOS test architecture

## Contract

- Production Rust modules live under each crate's `src/` directory.
- Test code must live outside `src/`, under that crate's `tests/` tree.
- Unit tests that need private implementation details are included from a file in
  `tests/unit/` using a small `#[cfg(test)] #[path = "..."] mod ...;` declaration.
  The declaration is test wiring only; test bodies never live in production files.
- Integration tests live directly under `tests/` and are discovered by Cargo.
- Fixtures belong under `tests/fixtures/`; generated output belongs under the
  workspace `target/` directory.
- A test suite is independently runnable at crate level. The manager runs every
  workspace package separately and continues after a package failure.

## Commands

The manager is executable and can be launched directly from the repository root.

```bash
# Discover workspace packages
tools/tests/test-manager.sh --list

# Run one component
tools/tests/test-manager.sh --package aurea-clipboard
tools/tests/test-manager.sh --package aurea-security
tools/tests/test-manager.sh --package aurea-compositor

# Run a matching test within one component
tools/tests/test-manager.sh --package aurea-compositor --filter drm

# Run every component independently and collect a report
tools/tests/test-manager.sh --all
```

All manager logs and reports are written under `target/aurea-test-manager/`.
Do not commit that generated directory.

## Migration status

The current `main` tree contains dedicated Rust test files under crate-level
`tests/` directories; the repository tree inventory found no test files stored
under `src/`. Unit-test declarations retained in production modules are wiring
only and point to files under `tests/`, preserving access to private implementation
items without keeping test bodies in production source.

`tools/tests/audit-test-layout.py` enforces this boundary across production Rust
files, including `build.rs` and other Rust entry points outside `src/`. Run the
audit as a separate pre-test gate; its result must be recorded before the test
campaign. This migration status describes the source-tree inventory, not a claim
that the audit or any test suite has already been executed.
