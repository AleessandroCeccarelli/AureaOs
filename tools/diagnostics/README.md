<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Diagnostic Utilities

This directory contains opt-in tools that collect technical diagnostics from AureaOS hardware sessions.

- `collect-previous-boot.sh` — collects time-bounded kernel and Aurea Desktop journal entries for an existing diagnostic run.

Diagnostic reports are written under the top-level `diagnostics/runs/` directory, not beside the tools. Collectors must minimize data scope, redact identifiers where appropriate, avoid copying core-dump contents and never export the machine-wide journal by default.

Run the collector from the repository root. It resolves the repository root relative to its own location and does not depend on the caller's working directory.
