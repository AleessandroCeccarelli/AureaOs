#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Enforce that Rust test code and test modules live outside every src/ tree."""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
CFG_TEST = r"#\\s*\\[\\s*cfg\\s*\\([^]]*\\btest\\b[^]]*\\)\\s*\\]"
INLINE_MODULE = re.compile(
    CFG_TEST + r"\\s*(?:#\\s*\\[[^]]+\\]\\s*)*"
    r"mod\\s+[A-Za-z_][A-Za-z0-9_]*\\s*\\{",
    re.MULTILINE,
)
MODULE_DECLARATION = re.compile(
    CFG_TEST + r"\\s*(?:#\\s*\\[\\s*path\\s*=\\s*\\"([^\\"]+)\\"\\s*\\]\\s*)?"
    r"mod\\s+([A-Za-z_][A-Za-z0-9_]*)\\s*;",
    re.MULTILINE,
)

violations = []
source_files = sorted(ROOT.rglob("src/**/*.rs"))

for source in source_files:
    if any(part in {".git", "target"} for part in source.parts):
        continue
    relative = source.relative_to(ROOT)
    if source.name == "tests.rs" or source.parent.name == "tests":
        violations.append((relative, 1, "test file is still stored inside src/"))
    try:
        content = source.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        violations.append((relative, 1, f"cannot read source: {error}"))
        continue

    for match in INLINE_MODULE.finditer(content):
        line = content.count("\\n", 0, match.start()) + 1
        violations.append((relative, line, "inline test module body"))

    for match in MODULE_DECLARATION.finditer(content):
        line = content.count("\\n", 0, match.start()) + 1
        explicit_path, module_name = match.groups()
        if explicit_path:
            target = (source.parent / explicit_path).resolve()
        else:
            base = source.parent if source.name in {"lib.rs", "main.rs", "mod.rs"} else source.with_suffix("")
            candidates = (base / f"{module_name}.rs", base / module_name / "mod.rs")
            target = next((candidate for candidate in candidates if candidate.is_file()), candidates[0])

        if not target.is_file():
            violations.append((relative, line, f"test module target does not exist: {target}"))
        elif "src" in target.relative_to(ROOT).parts:
            violations.append((relative, line, f"test module target remains inside src/: {target.relative_to(ROOT)}"))

if violations:
    print("Rust test layout violations:")
    for path, line, reason in violations:
        print(f"  {path}:{line}: {reason}")
    print(f"\\nTotal: {len(violations)} violations")
    sys.exit(1)

print(f"Test layout OK: scanned {len(source_files)} Rust source files; all test code is outside src/.")
