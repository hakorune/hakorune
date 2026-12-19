#!/usr/bin/env python3
"""Compare ruler v2 source totals or existing mir_owner_census observations."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from functools import cache
import json
import os
from pathlib import Path
import re
import subprocess


# Match the established ruler v2 treatment of cfg(test) on Rust items.
TEST_CFG = r"#\s*\[\s*cfg\s*\(\s*(?:test|all\(\s*test\s*,[^\]]*?\))\s*\)\s*\]"
TEST_ITEM = re.compile(TEST_CFG)
MODULE = re.compile(
    r"(?P<attrs>(?:#\s*\[[^\]]*\]\s*)*)"
    r"(?:pub(?:\([^)]*\))?\s+)?\bmod\s+(?P<name>\w+)\s*;"
)
MODULE_PATH_START = re.compile(r'#\s*\[\s*(?=path\s*=)')
MODULE_PATH = re.compile(r'path\s*=\s*"([^"]+)"')
RAW_STRING = re.compile(r'(?:b|c)?r(\#*)"')
CHARACTER = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'")
SCOPES = ("src", "src/mir")


def mask(source):
    """Blank comments and literals while preserving source offsets and newlines."""
    result = list(source)
    i = 0
    while i < len(source):
        start = i
        raw = RAW_STRING.match(source, i)
        if source.startswith("//", i):
            end = source.find("\n", i)
            i = len(source) if end < 0 else end
        elif source.startswith("/*", i):
            depth = 1
            i += 2
            while i < len(source) and depth:
                if source.startswith("/*", i):
                    depth += 1
                    i += 2
                elif source.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif raw:
            delimiter = '"' + raw[1]
            end = source.find(delimiter, raw.end())
            i = len(source) if end < 0 else end + len(delimiter)
        elif source[i] == '"':
            i += 1
            while i < len(source):
                if source[i] == "\\":
                    i += 2
                elif source[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
        elif source[i] == "'" and (character := CHARACTER.match(source, i)):
            i = character.end()
        else:
            i += 1
            continue
        result[start:i] = ["\n" if char == "\n" else " " for char in source[start:i]]
    return "".join(result)


@cache
def formatted_counts(source):
    formatted = subprocess.run(
        ["rustfmt", "--edition", "2021", "--emit", "stdout", "--config", "skip_children=true"],
        input=source, text=True, capture_output=True, check=True,
    ).stdout
    total = len(formatted.splitlines())
    masked = mask(formatted)
    test = set()
    for attribute in TEST_ITEM.finditer(masked):
        item = re.search(r"[;{]", masked[attribute.end():])
        if item is None:
            continue
        start = attribute.end() + item.start()
        end = start + 1
        if masked[start] == "{":
            depth = 1
            while end < len(masked) and depth:
                depth += int(masked[end] == "{") - int(masked[end] == "}")
                end += 1
        first_line = masked.count("\n", 0, attribute.start()) + 1
        last_line = min(total, masked.count("\n", 0, end) + 1)
        test.update(range(first_line, last_line + 1))
    return total - len(test), len(test)


@cache
def declarations(source):
    # The mask drops string contents, so read explicit path attributes from the
    # original text at the same offsets.
    result = []
    for item in MODULE.finditer(mask(source)):
        explicit = None
        if path := MODULE_PATH_START.search(item["attrs"]):
            start = item.start("attrs") + path.end()
            if matched := MODULE_PATH.match(source, start):
                explicit = matched[1]
        result.append((item["name"], explicit, bool(TEST_ITEM.search(item["attrs"]))))
    return tuple(result)


def test_modules(sources):
    whole = {
        name for name in sources
        if Path(name).stem.endswith("_tests") or "tests" in Path(name).parts
    }
    children = {}
    for name, source in sources.items():
        parent = Path(name)
        module_dir = parent.parent if parent.stem in {"mod", "lib", "main"} else parent.with_suffix("")
        for child, explicit, gated in declarations(source):
            targets = (
                [parent.parent / explicit] if explicit
                else [module_dir / f"{child}.rs", module_dir / child / "mod.rs"]
            )
            for target in targets:
                target_name = os.path.normpath(target)
                if target_name in sources:
                    children.setdefault(name, set()).add(target_name)
                    if gated:
                        whole.add(target_name)
    pending = list(whole)
    while pending:
        additions = children.get(pending.pop(), set()) - whole
        whole.update(additions)
        pending.extend(additions)
    return whole


def git(root, *args):
    return subprocess.check_output(["git", "-C", root, *args], text=True)


def read_sources(root, revision, blobs):
    entries = git(root, "ls-tree", "-rz", revision, "--", "src").split("\0")
    paths = {}
    for entry in entries:
        if entry:
            header, path = entry.split("\t", 1)
            mode, kind, oid = header.split()
            if kind == "blob" and mode.startswith("100") and path.endswith(".rs"):
                paths[path] = oid
    missing = set(paths.values()) - blobs.keys()
    if missing:
        with subprocess.Popen(
            ["git", "-C", root, "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        ) as batch:
            for oid in sorted(missing):
                batch.stdin.write(oid.encode() + b"\n")
                batch.stdin.flush()
                got, kind, size = batch.stdout.readline().split()
                if got.decode() != oid or kind != b"blob":
                    raise ValueError(f"unexpected git object for {oid}")
                blobs[oid] = batch.stdout.read(int(size)).decode()
                if batch.stdout.read(1) != b"\n":
                    raise ValueError(f"incomplete git blob {oid}")
            batch.stdin.close()
            if batch.wait():
                raise ValueError("git cat-file failed")
    return {path: blobs[oid] for path, oid in paths.items()}


def snapshot(root, revision, blobs, pool):
    sources = read_sources(root, revision, blobs)
    whole = test_modules(sources)
    return {
        path: (0, body + test) if path in whole else (body, test)
        for path, (body, test) in zip(sources, pool.map(formatted_counts, sources.values()))
    }


def summarize(counts):
    return {
        prefix: [
            sum(row[index] for path, row in counts.items() if path.startswith(prefix + "/"))
            for index in (0, 1)
        ]
        for prefix in SCOPES
    }


def difference(before, after):
    return [current - previous for previous, current in zip(before, after)]


def ruler(root, base, candidate):
    # A merge row accounts for all changes to its first parent. This keeps the
    # rows additive even for ranges that contain merge commits.
    base = git(root, "rev-parse", "--verify", f"{base}^{{commit}}").strip()
    candidate = git(root, "rev-parse", "--verify", f"{candidate}^{{commit}}").strip()
    commits = git(root, "rev-list", "--first-parent", "--reverse", f"{base}..{candidate}").splitlines()
    if (commits and git(root, "rev-parse", f"{commits[0]}^").strip() != base) or (
        not commits and base != candidate
    ):
        raise ValueError("base must be on the first-parent history of candidate")
    blobs = {}
    rows = []
    with ThreadPoolExecutor(max_workers=2) as pool:
        before = snapshot(root, base, blobs, pool)
        overall_before = summarize(before)
        parent = base
        for commit in commits:
            after = snapshot(root, commit, blobs, pool)
            files = {}
            for path in sorted(before.keys() | after.keys()):
                old, new = before.get(path, (0, 0)), after.get(path, (0, 0))
                if old != new:
                    files[path] = dict(before=old, after=new, delta=difference(old, new))
            rows.append(dict(
                commit=commit, scope=summarize({path: row["delta"] for path, row in files.items()}),
                files=files, numstat=git(root, "diff", "--numstat", parent, commit).splitlines(),
            ))
            parent, before = commit, after
        overall_after = summarize(before)
    totals = {}
    for scope in SCOPES:
        delta = difference(overall_before[scope], overall_after[scope])
        commit_sum = [sum(row["scope"][scope][index] for row in rows) for index in (0, 1)]
        if delta != commit_sum:
            raise ValueError(f"{scope}: summed commit deltas differ from endpoint totals")
        totals[scope] = dict(before=overall_before[scope], after=overall_after[scope],
                             delta=delta, commit_sum=commit_sum)
    return dict(base=base, candidate=candidate, totals=totals, commits=rows)


def read_counts(content):
    counts = {}
    for row in content.splitlines():
        key, count, _description = row.split("\t", 2)
        if key in counts:
            raise ValueError(f"duplicate census key: {key}")
        counts[key] = int(count)
    if not counts:
        raise ValueError("empty census counts")
    return counts


def read_details(content):
    observations = {}
    for row in content.splitlines():
        key, detail = row.split("\t", 1)
        observations.setdefault(key, Counter())[detail] += 1
    return observations


def census(prefixes, binary=None, roots=None):
    observations = []
    for index, prefix in enumerate(prefixes):
        counts_path, details_path = Path(f"{prefix}.out"), Path(f"{prefix}.details")
        if binary is not None:
            observed = subprocess.run(
                [binary.resolve(), ".", "--details"], cwd=roots[index],
                text=True, capture_output=True,
            )
            if observed.returncode:
                raise ValueError(f"census failed in {roots[index]}: {observed.stderr}")
            read_counts(observed.stdout)
            read_details(observed.stderr)
            counts_path.write_text(observed.stdout)
            details_path.write_text(observed.stderr)
        observations.append((read_counts(counts_path.read_text()), read_details(details_path.read_text())))
    (before, before_details), (after, after_details) = observations
    counts = {
        key: dict(before=before.get(key), after=after.get(key),
                  delta=after[key] - before[key] if key in before and key in after else None)
        for key in sorted(before.keys() | after.keys())
    }
    details = {}
    for key in sorted(before_details.keys() | after_details.keys()):
        left, right = before_details.get(key, Counter()), after_details.get(key, Counter())
        if left != right:
            details[key] = dict(removed=sorted((left - right).elements()),
                                added=sorted((right - left).elements()))
    return dict(counts=counts, details=details)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    count = commands.add_parser("ruler", help="summarize a first-parent commit range")
    count.add_argument("base")
    count.add_argument("candidate", nargs="?", default="HEAD")
    count.add_argument("--root", type=Path, default=Path("."))
    owners = commands.add_parser("census", help="capture or compare .out and .details receipts")
    owners.add_argument("before_prefix", type=Path)
    owners.add_argument("after_prefix", type=Path)
    owners.add_argument("--binary", type=Path)
    owners.add_argument("--before-root", type=Path)
    owners.add_argument("--after-root", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "ruler":
            report = ruler(args.root, args.base, args.candidate)
        else:
            capture = (args.binary, args.before_root, args.after_root)
            if any(capture) and not all(capture):
                parser.error("capture requires --binary, --before-root, and --after-root")
            if args.before_prefix.resolve() == args.after_prefix.resolve():
                parser.error("census prefixes must differ")
            report = census((args.before_prefix, args.after_prefix), args.binary,
                            (args.before_root, args.after_root))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{parser.prog}: {error}\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
