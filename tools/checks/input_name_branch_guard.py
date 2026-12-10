#!/usr/bin/env python3
"""Reject production branches on app, file or test input names (RULES.md §8).

A finding is a string literal that names one input -- a `.hako` file with a
stem, an `apps/` path, an app directory name, a corpus input name, or a listed
app token -- used where code compares or matches text: `==`/`!=`,
`starts_with`/`ends_with`/`contains`/`strip_*`/`find`/`eq`, a `match`
arm, `matches!`, or C `strcmp`/`strncmp`/`strstr`/`memcmp`.
The bare extension check `".hako"` is generic and is not a finding.

Existing findings live in the allow list with a reason. A new finding, or a
second copy of an allowed literal in the same file, fails (ratchet).

Usage: input_name_branch_guard.py [--list]
"""

import json
import os
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
ALLOW = ROOT / "tools/checks/manifests/input_name_branch_allowlist.tsv"
TREES = [ROOT / "src", ROOT / "crates", ROOT / "lang/c-abi/shims"]
SUFFIXES = {".rs", ".c", ".h", ".inc"}
# App tokens that are names of inputs but not directory names.
APP_TOKENS = ("boxtorrent",)

COMMENTS = re.compile(r'r#*"(?:[^"]|"(?!#))*"#*|"(?:\\.|[^"\\\n])*"|/\*.*?\*/|//[^\n]*', re.S)
LITERAL = re.compile(r'"((?:\\.|[^"\\\n])*)"')
BRANCH = re.compile(
    r"==|!=|=>|\.(?:starts_with|ends_with|contains|strip_prefix|strip_suffix|find|rfind|eq)\s*\("
    r"|\bmatches!\s*\(|\b(?:strcmp|strncmp|strstr|memcmp|strcasecmp)\s*\("
)
# A file name, not a dotted namespace such as `extern.hako.analysis`.
HAKO_FILE = re.compile(r"[\w.\-/]*\w\.hako(?![\w.])")


def is_test_path(path: Path) -> bool:
    parts = path.relative_to(ROOT).parts
    return any("test" in p or p in ("fixtures", "benches", "examples", "benchmarks") for p in parts)


def production_text(path: Path) -> str:
    text = path.read_text(errors="replace")
    # Drop comments, keep strings, keep line numbers.
    text = COMMENTS.sub(lambda m: m[0] if m[0].startswith(('"', "r")) else "\n" * m[0].count("\n"), text)
    if path.suffix == ".rs":
        text = without_test_items(text)
    return text


def blank(text: str, start: int, end: int) -> str:
    return text[:start] + "\n" * text.count("\n", start, end) + text[end:]


def without_test_items(text: str) -> str:
    """Blank each item under `#[cfg(test)]` (a `mod`, `fn`, `impl` ...) by brace matching."""
    masked = re.sub(r'"(?:\\.|[^"\\])*"', lambda m: '"' + " " * (len(m[0]) - 2) + '"', text, flags=re.S)
    masked = re.sub(r"'(?:\\.|[^'\\])'", "' '", masked)
    position = 0
    while True:
        found = re.compile(r"#\[cfg\(test\)\]").search(masked, position)
        if not found:
            return text
        stop = re.compile(r"[{;]").search(masked, found.end())
        if not stop:
            return text
        end = stop.end()
        if stop[0] == "{":
            depth = 1
            while depth and end < len(masked):
                depth += {"{": 1, "}": -1}.get(masked[end], 0)
                end += 1
        text = blank(text, found.start(), end)
        masked = blank(masked, found.start(), end)
        position = found.start() + 1


def input_names() -> tuple[set[str], set[str]]:
    rows = json.loads((ROOT / "apps/tests/corpus/manifest.json").read_text())["rows"]
    exact = set()
    for row in rows:
        base = os.path.basename(row["path"])
        exact.add(base[:-5] if base.endswith(".hako") else base)
    apps = {d.name for d in (ROOT / "apps").iterdir() if d.is_dir()}
    # Plain words (`substring`, `compare`, `mir_call`, `normal`) are corpus stems
    # and also operation names; only names with a hyphen or a digit identify an input.
    exact = {n for n in exact | apps if len(n) >= 6 and re.search(r"[-0-9]", n)}
    return exact, apps


def classify(literal: str, exact: set[str]) -> str | None:
    if HAKO_FILE.search(literal):
        return "hako-file"
    if "apps/" in literal:
        return "apps-path"
    low = literal.lower()
    if any(token in low for token in APP_TOKENS):
        return "app-token"
    if literal in exact:
        return "input-name"
    return None


def findings() -> list[tuple[str, int, str, str]]:
    exact, _ = input_names()
    out = []
    for tree in TREES:
        for path in sorted(tree.rglob("*")):
            if not path.is_file() or path.suffix not in SUFFIXES or is_test_path(path):
                continue
            text = production_text(path)
            for number, line in enumerate(text.split("\n"), 1):
                if '"' not in line or not BRANCH.search(line):
                    continue
                for found in LITERAL.finditer(line):
                    kind = classify(found[1], exact)
                    if kind:
                        out.append((str(path.relative_to(ROOT)), number, found[1], kind))
    return out


def load_allow() -> dict[tuple[str, str], int]:
    allowed: dict[tuple[str, str], int] = {}
    for raw in ALLOW.read_text().splitlines():
        if not raw.strip() or raw.startswith("#"):
            continue
        cells = raw.split("\t")
        if len(cells) != 4 or not cells[3].strip():
            raise SystemExit(f"[input-name-branch] allow row needs file, line, literal, reason: {raw}")
        key = (cells[0], cells[2])
        allowed[key] = allowed.get(key, 0) + 1
    return allowed


def main() -> int:
    found = findings()
    if "--list" in sys.argv:
        for path, line, literal, kind in found:
            print(f"{path}\t{line}\t{literal}\t{kind}")
        return 0
    allowed = load_allow()
    seen: dict[tuple[str, str], int] = {}
    errors = []
    for path, line, literal, kind in found:
        key = (path, literal)
        seen[key] = seen.get(key, 0) + 1
        if seen[key] > allowed.get(key, 0):
            errors.append(f"{path}:{line}: branch on {kind} {literal!r}")
    stale = sorted(k for k, n in allowed.items() if seen.get(k, 0) < n)
    for path, literal in stale:
        errors.append(f"{path}: allow row for {literal!r} no longer matches; remove it (ratchet down)")
    if errors:
        print("[input-name-branch] RULES.md §8: do not branch on an input's name", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1
    print(f"[input-name-branch] ok: {len(found)} allowed findings")
    return 0


if __name__ == "__main__":
    sys.exit(main())
