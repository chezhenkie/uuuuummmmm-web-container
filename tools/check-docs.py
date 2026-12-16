#!/usr/bin/env python3
"""Docs checks: ASCII text, relative links resolve, plain names used."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXT_SUFFIXES = {".md", ".html", ".py", ".yml", ".yaml", ""}
BINARY_SUFFIXES = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".zip", ".gz", ".exe", ".dll"}
# Sample scanner kept as a local reference basis; scratch holds temporary work.
# Both are excluded from docs checks.
SKIP_DIRS = {".git", "__pycache__", "prompt-injection-defense", "scratch", ".scratch"}
# Root Cargo build output is gitignored and generated, never a docs source.
ROOT_BUILD_DIRS = {"target"}
# Banned names, split so this file does not match itself.
BANNED = ["web " + "role", "web-" + "role", "web" + "Role"]
LINK = re.compile(r"\[[^\]]*\]\(([^)]+)\)")


def text_files():
    for path in sorted(ROOT.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(ROOT)
        if SKIP_DIRS & set(rel.parts):
            continue
        if len(rel.parts) > 1 and rel.parts[0] in ROOT_BUILD_DIRS:
            continue
        if path.suffix.lower() in BINARY_SUFFIXES:
            continue
        if path.suffix.lower() in TEXT_SUFFIXES or path.name in {".gitignore", ".gitattributes", "LICENSE"}:
            yield path


def main():
    failures = []
    files = list(text_files())
    self_path = Path(__file__).resolve()
    for path in files:
        data = path.read_bytes()
        bad = sum(1 for byte in data if byte > 126 and byte not in (9, 10, 13))
        if bad:
            failures.append(f"FAIL ascii {path.relative_to(ROOT)}: {bad} non-ASCII bytes")
    for path in files:
        if path.suffix != ".md":
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for target in LINK.findall(text):
            if target.startswith(("http://", "https://", "mailto:", "#")):
                continue
            target = target.split("#")[0].strip()
            if not target:
                continue
            if not (path.parent / target).resolve().exists():
                failures.append(f"FAIL link {path.relative_to(ROOT)}: {target}")
    for path in files:
        if path.resolve() == self_path or path.suffix not in {".md", ".html"}:
            continue
        text = path.read_text(encoding="utf-8", errors="replace").lower()
        for term in BANNED:
            if term.lower() in text:
                failures.append(f"FAIL plain-name {path.relative_to(ROOT)}: {term}")
    if failures:
        for line in failures:
            print(line)
        return 1
    print(f"PASS ascii ({len(files)} text files)")
    print("PASS links")
    print("PASS plain-names")
    return 0


if __name__ == "__main__":
    sys.exit(main())
