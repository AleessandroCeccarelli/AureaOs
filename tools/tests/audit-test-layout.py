#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Enforce that Rust test code and test modules live in a tests/ tree."""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
IGNORED_PARTS = {".git", "target"}
CFG_TEST = r'#\s*\[\s*cfg\s*\([^]]*\btest\b[^]]*\)\s*\]'
INLINE_MODULE = re.compile(
    CFG_TEST + r'\s*(?:#\s*\[[^]]+\]\s*)*'
    r'mod\s+[A-Za-z_][A-Za-z0-9_]*\s*\{',
    re.MULTILINE,
)
TEST_ONLY_ITEM = re.compile(
    CFG_TEST + r'\\s*(?:#\\s*\\[[^]]+\\]\\s*)*'
    r'(?:(?:pub(?:\\([^)]*\\))?\\s+)?(?:async\\s+)?(?:const\\s+)?fn\\b'
    r'|(?:pub(?:\\([^)]*\\))?\\s+)?(?:const|static|type|impl|use)\\b)',
    re.MULTILINE,
)
TEST_ONLY_BLOCK = re.compile(CFG_TEST + r'\\s*\\{', re.MULTILINE)
MODULE_DECLARATION = re.compile(
    CFG_TEST + r'\s*(?:#\s*\[\s*path\s*=\s*"([^"]+)"\s*\]\s*)?'
    r'mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;',
    re.MULTILINE,
)
TEST_ATTRIBUTE = re.compile(
    r'#\s*\[\s*(?:(?:[A-Za-z_][A-Za-z0-9_]*::)*'
    r'(?:test|rstest|test_case))(?:\s*\([^]]*\))?\s*\]'
)

violations = []
source_files = sorted(
    path
    for path in ROOT.rglob("*.rs")
    if not any(part in IGNORED_PARTS for part in path.relative_to(ROOT).parts)
    and "tests" not in path.relative_to(ROOT).parts
)

for source in source_files:
    relative = source.relative_to(ROOT)
    try:
        content = source.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        violations.append((relative, 1, f"cannot read source: {error}"))
        continue

    for match in INLINE_MODULE.finditer(content):
        line = content.count("\n", 0, match.start()) + 1
        violations.append((relative, line, "inline test module body"))

    for match in TEST_ONLY_ITEM.finditer(content):
        line = content.count("\\n", 0, match.start()) + 1
        violations.append((relative, line, "test-only item in production source"))

    for match in TEST_ONLY_BLOCK.finditer(content):
        line = content.count("\\n", 0, match.start()) + 1
        violations.append((relative, line, "test-only conditional block in production source"))

    for match in TEST_ATTRIBUTE.finditer(content):
        line = content.count("\n", 0, match.start()) + 1
        violations.append((relative, line, "test attribute outside a tests/ tree"))

    for match in MODULE_DECLARATION.finditer(content):
        line = content.count("\n", 0, match.start()) + 1
        explicit_path, module_name = match.groups()
        if explicit_path:
            target = (source.parent / explicit_path).resolve()
        else:
            base = (
                source.parent
                if source.name in {"lib.rs", "main.rs", "mod.rs"}
                else source.with_suffix("")
            )
            candidates = (
                base / f"{module_name}.rs",
                base / module_name / "mod.rs",
            )
            target = next(
                (candidate for candidate in candidates if candidate.is_file()),
                candidates[0],
            )

        try:
            target_relative = target.relative_to(ROOT)
        except ValueError:
            violations.append((relative, line, "test module target resolves outside the repository"))
            continue

        if not target.is_file():
            violations.append((relative, line, f"test module target does not exist: {target_relative}"))
        elif "tests" not in target_relative.parts:
            violations.append(
                (relative, line, f"test module target is not under a tests/ tree: {target_relative}")
            )

if violations:
    print("Rust test layout violations:")
    for path, line, reason in violations:
        print(f"  {path}:{line}: {reason}")
    print(f"\nTotal: {len(violations)} violations")
    sys.exit(1)

print(
    f"Test layout OK: scanned {len(source_files)} production Rust files; "
    "test code and test module targets are confined to tests/ trees."
)
