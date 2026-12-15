#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Find inline Rust test modules whose bodies still live inside src/."""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
PATTERN = re.compile(
    r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]"
    r"\s*(?:#\s*\[[^]]+\]\s*)*"
    r"mod\s+[A-Za-z_][A-Za-z0-9_]*\s*\{",
    re.MULTILINE,
)

violations = []
for source in sorted(ROOT.rglob("src/**/*.rs")):
    if any(part in {".git", "target"} for part in source.parts):
        continue
    try:
        content = source.read_text(encoding="utf-8")
    except (OSError, UnicodeError):
        continue
    for match in PATTERN.finditer(content):
        line = content.count("\n", 0, match.start()) + 1
        violations.append((source.relative_to(ROOT), line))

if violations:
    print("Inline test bodies found under src/ (move them to crate tests/):")
    for path, line in violations:
        print(f"  {path}:{line}")
    print(f"\nTotal: {len(violations)} inline test modules")
    sys.exit(1)

print("No inline #[cfg(test)] module bodies found under src/.")
