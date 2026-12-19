#!/usr/bin/env python3
"""Size of the largest strongly connected component of the file dependency graph under src/.

A down-only structure row of tools/checks/mir_owner_count_guard.sh (GR-1); a count
that finds growth, not a proof of design. No build.

Nodes: every .rs file under src/.
Module tree: from the crate roots src/lib.rs, src/main.rs, src/bin/*.rs, following
`mod x;` / `mod x { .. }` with rustc's directory rules, #[path = ".."] and literal
include!. cfg is ignored: every declaration is followed.
Edges A -> B: a path in A (use trees, expression and type paths) that starts with
crate:: / self:: / super:: / nyash_rust:: or with a child module name is walked
through the module tree as far as module names match, following `pub use`
re-exports (globs too, depth <= 8); B is the file that defines the module reached.
`pub(in path)` visibility paths are ignored. Components: iterative Tarjan.

usage: src_file_dependency_scc.py ROOT
"""
import pathlib
import re
import sys

# Comments and string/char contents are blanked (same length, newlines kept) so
# regexes and brace matching see code only.
_CHAR = re.compile(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'")


def blank(text):
    out = list(text)
    i, n = 0, len(text)

    def wipe(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if c == "/" and text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            wipe(i, j)
            i = j
        elif c == "/" and text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            wipe(i, j)
            i = j
        elif c in "rb" and re.match(r'(?:br|r)#*"', text[i:i + 300]) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            m = re.match(r'(?:br|r)(#*)"', text[i:])
            hashes = m.group(1)
            start = i + m.end()
            end = text.find('"' + hashes, start)
            end = n if end < 0 else end + 1 + len(hashes)
            wipe(start, end - 1 - len(hashes))
            i = end
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            wipe(i + 1, j)
            i = j + 1
        elif c == "'":
            m = _CHAR.match(text, i)
            if m:
                wipe(i + 1, m.end() - 1)
                i = m.end()
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


def match_brace(code, open_index):
    """Index just after the brace matching code[open_index] == '{'."""
    depth = 0
    for j in range(open_index, len(code)):
        ch = code[j]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return j + 1
    return len(code)


def preceding_attrs(code, index):
    """Attribute text (#[...]) directly before index, skipping visibility words."""
    j = index
    attrs = []
    while True:
        k = j
        while k > 0 and code[k - 1].isspace():
            k -= 1
        if k > 0 and code[k - 1] == "]":
            depth, m = 0, k - 1
            while m >= 0:
                if code[m] == "]":
                    depth += 1
                elif code[m] == "[":
                    depth -= 1
                    if depth == 0:
                        break
                m -= 1
            if m > 0 and code[m - 1] == "#":
                attrs.append(code[m - 1:k])
                j = m - 1
                continue
            if m > 1 and code[m - 2:m] == "#!":
                break
        break
    return attrs




def measure(root):
    ROOT = pathlib.Path(root).resolve()
    SRC = ROOT / "src"

    files = sorted(p.resolve() for p in SRC.rglob("*.rs"))
    raw = {p: p.read_text(errors="replace") for p in files}
    code = {p: blank(t) for p, t in raw.items()}


    class Module:
        def __init__(self, path, file, parent, child_dir, rng=None):
            self.path, self.file, self.parent = path, file, parent
            self.child_dir = child_dir  # directory for ordinary `mod x;` children
            self.rng = rng  # (start, end) offsets for inline modules
            self.children = {}
            self.inline_dirs = []


    file_modules = {}  # file -> list of Module defined in it (file module first)
    decl_edges = set()
    crate_roots = {}


    def load_file(file, path, parent, mod_rs_like):
        child_dir = file.parent if mod_rs_like else file.parent / file.stem
        m = Module(path, file, parent, child_dir)
        if file in file_modules:  # loaded twice (sibling path reuse); keep first
            file_modules[file].append(m)
        else:
            file_modules[file] = [m]
        scan(file, m, 0, len(code[file]), file.parent, mod_rs_like)
        return m


    MOD_RE = re.compile(r"\bmod\s+(r#)?([A-Za-z_][A-Za-z0-9_]*)\s*([;{])|\binclude!\s*\(\s*\"")


    def scan(file, module, start, end, file_dir, mod_rs_like):
        c = code[file]
        i = start
        while True:
            mm = MOD_RE.search(c, i, end)
            if not mm:
                return
            if mm.group(0).startswith("include"):
                # literal include!: the included file joins this same module; its own
                # `mod x;` children live next to it (mod-rs-like).
                q = mm.end()
                qe = raw[file].find('"', q)
                inc = (file.parent / raw[file][q:qe]).resolve()
                if inc in raw and inc not in _loading:
                    _loading.add(inc)
                    file_modules.setdefault(inc, []).insert(0, module) if inc not in file_modules else None
                    saved = module.child_dir
                    module.child_dir = inc.parent
                    scan(inc, module, 0, len(code[inc]), inc.parent, True)
                    module.child_dir = saved
                    _loading.discard(inc)
                i = mm.end()
                continue
            name = mm.group(2)
            attrs = preceding_attrs(c, _item_start(c, mm.start()))
            # read #[path] from the raw text over the attribute span (blank() wiped strings)
            span_start = _item_start(c, mm.start())
            pm = None
            for a in attrs:
                idx = c.rfind(a, 0, span_start + 1)
                seg = raw[file][idx:idx + len(a)]
                pmm = re.search(r'#\[\s*path\s*=\s*"([^"]*)"\s*\]', seg)
                if pmm:
                    pm = pmm.group(1)
            if mm.group(3) == ";":
                if pm is not None:
                    if module.rng is None:
                        target = (file_dir / pm)
                    else:
                        target = (module.child_dir / pm)
                    target = target.resolve()
                    cand = [target]
                    child_mod_rs = True
                else:
                    cand = [module.child_dir / f"{name}.rs", module.child_dir / name / "mod.rs"]
                    cand = [x.resolve() for x in cand]
                    child_mod_rs = None
                found = next((x for x in cand if x in raw), None)
                if found is not None and found not in _loading:
                    _loading.add(found)
                    is_mod_rs = child_mod_rs if child_mod_rs is not None else found.name == "mod.rs"
                    child = load_file(found, module.path + (name,), module, is_mod_rs)
                    module.children[name] = child
                    if found != file:
                        decl_edges.add((file, found))
                    _loading.discard(found)
                i = mm.end()
            else:
                brace = mm.end() - 1
                close = match_brace(c, brace)
                if pm is not None:
                    cdir = (module.child_dir / pm).resolve()
                else:
                    cdir = module.child_dir / name
                child = Module(module.path + (name,), file, module, cdir, (brace, close))
                module.children[name] = child
                file_modules.setdefault(file, []).append(child)
                scan(file, child, brace + 1, close - 1, file_dir, mod_rs_like)
                i = close


    _loading = set()


    def _item_start(c, i):
        """Step back over visibility before `mod`."""
        head = c[max(0, i - 120):i]
        vm = re.search(r"(pub\s*(\([^)]*\))?\s*)$", head)
        return i - len(vm.group(1)) if vm else i


    for root_file in [SRC / "lib.rs", SRC / "main.rs", *sorted((SRC / "bin").glob("*.rs"))]:
        root_file = root_file.resolve()
        _loading.add(root_file)
        crate_roots[root_file] = load_file(root_file, (), None, True)
    lib_root = crate_roots[(SRC / "lib.rs").resolve()]


    def module_at(file, offset):
        best = None
        for m in file_modules.get(file, []):
            if m.rng is None:
                if best is None:
                    best = m
            elif m.rng[0] <= offset < m.rng[1]:
                if best is None or best.rng is None or m.rng[0] >= best.rng[0]:
                    best = m
        return best


    def crate_root(m):
        while m.parent is not None:
            m = m.parent
        return m


    def resolve(cur, segs, _depth=0):
        if not segs:
            return None
        first = segs[0]
        if first == "crate":
            m, rest = crate_root(cur), segs[1:]
        elif first == "nyash_rust":
            m, rest = lib_root, segs[1:]
        elif first in ("self", "super"):
            m, k = cur, 0
            while k < len(segs) and segs[k] in ("self", "super"):
                if segs[k] == "super":
                    if m.parent is None:
                        return None
                    m = m.parent
                k += 1
            rest = segs[k:]
        elif first in cur.children:
            m, rest = cur, segs
        else:
            return None
        rest = [x[2:] if x.startswith("r#") else x for x in rest]
        k = 0
        while k < len(rest) and rest[k] in m.children:
            m = m.children[rest[k]]
            k += 1
        if k < len(rest) and _depth < 8:
            hit = follow_reexport(m, rest[k], rest[k + 1:], _depth)
            if hit is not None:
                return hit
        return m


    reexports = {}  # id(module) -> list of (name or "*", segs, declaring module)
    _defined = {}


    def defined_names(m):
        if m.file not in _defined:
            _defined[m.file] = set(re.findall(
                r"\b(?:struct|enum|fn|trait|type|const|static|union|mod)\s+(?:r#)?([A-Za-z_]\w*)", code[m.file]))
        return _defined[m.file]


    def follow_reexport(m, name, tail, depth):
        rows = reexports.get(id(m), ())
        for alias, segs, decl in rows:
            if alias == name:
                return resolve(decl, segs + tail, depth + 1)
        for alias, segs, decl in rows:
            if alias == "*":
                gm = resolve(decl, segs, depth + 1)
                if gm is None:
                    continue
                if name in gm.children or name in defined_names(gm) or any(
                        a == name for a, _, _ in reexports.get(id(gm), ())):
                    return resolve(decl, segs + [name] + tail, depth + 1)
        return None


    USE_RE = re.compile(r"\buse\s+")
    PATH_RE = re.compile(r"(?<![\w:])((?:r#)?[A-Za-z_]\w*(?:\s*::\s*(?:r#)?[A-Za-z_]\w*)+)")
    VIS_IN = re.compile(r"\bpub\s*\(\s*(?:in\s+[^)]*|crate|super|self)\s*\)")


    def expand_use(tree):
        """Expand a use tree string into lists of segments (prefix paths only)."""
        tree = re.sub(r"\s+", "", tree)
        out = []

        def rec(prefix, s):
            # split top-level commas
            parts, depth, cur = [], 0, ""
            for ch in s:
                if ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                if ch == "," and depth == 0:
                    parts.append(cur)
                    cur = ""
                else:
                    cur += ch
            if cur:
                parts.append(cur)
            for part in parts:
                alias = None
                if "{" not in part and re.search(r"[A-Za-z_0-9]as[A-Za-z_]\w*$", part) and "::" in part:
                    am = re.search(r"::([A-Za-z_]\w*?)as([A-Za-z_]\w*)$", part)
                    if am:
                        alias = am.group(2)
                        part = part[: am.start()] + "::" + am.group(1)
                if "{" in part:
                    head, _, inner = part.partition("{")
                    inner = inner[: inner.rfind("}")]
                    hs = [x for x in head.split("::") if x]
                    rec(prefix + hs, inner)
                else:
                    raw_segs = [x for x in part.split("::") if x]
                    glob = bool(raw_segs) and raw_segs[-1] == "*"
                    segs = [x for x in raw_segs if x != "*"]
                    segs = [x for x in segs if x != "self"] if prefix else segs
                    full = prefix + segs
                    name = "*" if glob else (alias or (full[-1] if full else None))
                    out.append((full, name))

        rec([], tree)
        return out


    PUB_BEFORE = re.compile(r"\bpub\s*(?:\([^)]*\))?\s*$")
    for f in files:
        if f not in file_modules:
            continue
        c = code[f]
        for um in USE_RE.finditer(c):
            if not PUB_BEFORE.search(c[max(0, um.start() - 80):um.start()]):
                continue
            semi = c.find(";", um.end())
            body = c[um.end():semi]
            if semi < 0 or not re.match(r"\s*(?:::)?[A-Za-z_{]", body) or len(body) > 5000:
                continue
            cur = module_at(f, um.start())
            for segs, name in expand_use(body.lstrip().lstrip(":")):
                if name and name != "self":
                    reexports.setdefault(id(cur), []).append((name, segs, cur))

    edges = {}
    for f in files:
        if f not in file_modules:
            continue
        c = VIS_IN.sub(lambda m: " " * len(m.group(0)), code[f])
        targets = set()
        use_spans = []
        for um in USE_RE.finditer(c):
            semi = c.find(";", um.end())
            if semi < 0:
                continue
            body = c[um.end():semi]
            if not re.match(r"\s*(?:::)?[A-Za-z_{]", body) or len(body) > 5000:
                continue
            use_spans.append((um.start(), semi))
            cur = module_at(f, um.start())
            body = body.lstrip().lstrip(":")
            for segs, _name in expand_use(body):
                m = resolve(cur, segs)
                if m is not None:
                    targets.add(m.file)
        for pm in PATH_RE.finditer(c):
            o = pm.start()
            if any(a <= o < b for a, b in use_spans):
                continue
            segs = [s for s in re.split(r"\s*::\s*", pm.group(1))]
            cur = module_at(f, o)
            if cur is None:
                continue
            m = resolve(cur, segs)
            if m is not None:
                targets.add(m.file)
        targets.discard(f)
        edges[f] = targets

    nodes = list(files)
    node_set = set(nodes)
    graph = {f: sorted(t for t in edges.get(f, ()) if t in node_set) for f in nodes}

    # iterative Tarjan
    index, low, onstack, stack, comps = {}, {}, set(), [], []
    counter = 0
    for v0 in nodes:
        if v0 in index:
            continue
        work = [(v0, 0)]
        while work:
            v, pi = work.pop()
            if pi == 0:
                index[v] = low[v] = counter
                counter += 1
                stack.append(v)
                onstack.add(v)
            recurse = False
            succ = graph[v]
            for i in range(pi, len(succ)):
                w = succ[i]
                if w not in index:
                    work.append((v, i + 1))
                    work.append((w, 0))
                    recurse = True
                    break
                elif w in onstack:
                    low[v] = min(low[v], index[w])
            if recurse:
                continue
            if low[v] == index[v]:
                comp = []
                while True:
                    w = stack.pop()
                    onstack.discard(w)
                    comp.append(w)
                    if w == v:
                        break
                comps.append(comp)
            if work:
                u = work[-1][0]
                low[u] = min(low[u], low[v])

    comps.sort(key=len, reverse=True)
    unreached = [f for f in nodes if f not in file_modules]
    by_dir = {}
    for f in comps[0]:
        key = "/".join(f.relative_to(SRC).parts[:2])
        by_dir[key] = by_dir.get(key, 0) + 1
    return dict(files=len(nodes), unreached=len(unreached), edges=sum(len(v) for v in graph.values()),
                largest=len(comps[0]), second=len(comps[1]) if len(comps) > 1 else 0,
                cyclic=sum(1 for c in comps if len(c) > 1),
                largest_by_dir=sorted(by_dir.items(), key=lambda kv: -kv[1]))


if __name__ == "__main__":
    result = measure(sys.argv[1])
    for key in ("files", "unreached", "edges", "largest", "second", "cyclic"):
        print(f"{key}\t{result[key]}")
    print("largest_by_dir\t" + " ".join(f"{k}={v}" for k, v in result["largest_by_dir"][:12]))
