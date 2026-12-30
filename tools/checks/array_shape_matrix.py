#!/usr/bin/env python3
"""Compare two compilers on generated `static box Main` programs that use an Array.

Every program is either (how the Array is made) x (body) x (how main ends), or,
without that Array, (what main holds) x (operator statement) x (end). Both sides
build a closed EXE and run it; the report sorts each program into: success that
became a refusal, changed output or exit, refusal that became a success, changed
refusal name, or the same. There are no expected values: a new success is only
listed, never counted as right.

  array_shape_matrix.py --base-bin B --base-runtime DIR --bin C --runtime DIR
                        --out rows.tsv [--jobs N] [--filter TEXT]

Exit status 1 for a regression or a nested-call case that fails to run successfully.
"""
import argparse
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

ARRAYS = {
    'text': ['local a = ["p", "q"]'],
    'int': ['local a = [1, 2]'],
    'empty': ['local a = []'],
    'push-text': ['local a = new ArrayBox()', 'a.push("p")', 'a.push("q")'],
    'push-int': ['local a = new ArrayBox()', 'a.push(1)', 'a.push(2)'],
    'mixed': ['local a = ["p", 1]'],
    'int-push-text': ['local a = [7]', 'a.push("p")'],
    'push-mixed': ['local a = new ArrayBox()', 'a.push("p")', 'a.push(1)'],
    'bool-null': ['local a = [true, null]'],
    'true': ['local a = [true]'],
    'false': ['local a = [false]'],
    'null': ['local a = [null]'],
}

BODIES = {
    'nothing': [],
    'print-literal': ['print("x")'],
    'discard-add': ['1 + 2'],
    'discard-get': ['a.get(0)'],
    'discard-get-missing': ['a.get(9)'],
    'discard-length': ['a.length()'],
    'print-length': ['print(a.length())'],
    'print-get': ['print(a.get(0))'],
    'print-get-twice': ['print(a.get(0))', 'print(a.get(1))'],
    'print-missing': ['print(a.get(9))'],
    'print-length-add': ['print(a.length() + 1)'],
    'eq-two-gets': ['if a.get(0) == a.get(1) { print("y") } else { print("n") }'],
    'eq-get-text': ['if a.get(0) == "p" { print("y") } else { print("n") }'],
    'eq-get-int': ['if a.get(0) == 1 { print("y") } else { print("n") }'],
    'print-get-add-get': ['print(a.get(0) + a.get(1))'],
    'print-get-add-text': ['print(a.get(0) + "v")'],
    'print-get-add-int': ['print(a.get(0) + 1)'],
    'print-text-add-get': ['print("v=" + a.get(0))'],
    'local-get-unused': ['local s = a.get(0)'],
    'local-get-print': ['local s = a.get(0)', 'print(s)'],
    'local-get-eq': ['local s = a.get(0)', 'if s == "p" { print("y") } else { print("n") }'],
    'local-get-concat': ['local s = a.get(0)', 'print("v=" + s)'],
    'local-get-rebind': ['local s = a.get(0)', 's = "r"', 'print(s)'],
    'local-sum': ['local s = a.get(0) + a.get(1)'],
    'local-sum-print': ['local s = a.get(0) + a.get(1)', 'print(s)'],
    'local-length': ['local n = a.length()', 'print(n)'],
    'print-int-add-get': ['print(1 + a.get(0))'],
    'print-sum-chain': ['print(a.get(0) + a.get(1) + a.get(0))'],
    'print-sum-missing': ['print(a.get(0) + a.get(9))'],
    'discard-get-add': ['a.get(0) + 1'],
    'local-concat-print': ['local s = a.get(0) + "v"', 'print(s)', 'print(s)'],
    'local-sum-reuse': ['local s = a.get(0) + a.get(1)', 'local u = s + s', 'print(u)', 'print(s)'],
    'local-sum-rebind': ['local s = a.get(0) + a.get(1)', 's = "r"', 'print(s)'],
    'local-sum-self': ['local s = a.get(0) + a.get(1)', 's = s + 1', 'print(s)'],
    'local-sum-eq': ['local s = a.get(0) + a.get(1)', 'if s == 3 { print("y") } else { print("n") }'],
    'held-add': ['local s = a.get(0)', 'print(s + 1)', 'print(s)'],
    'held-add-held': ['local s = a.get(0)', 'local t = a.get(1)', 'print(s + t)'],
    'eq-sum': ['if a.get(0) + a.get(1) == 3 { print("y") } else { print("n") }'],
    'held-print-twice': ['local s = a.get(0)', 'print(s)', 'print(s)'],
    'held-missing': ['local s = a.get(9)', 'print(s)'],
    'held-eq-get': ['local s = a.get(0)', 'if s == a.get(1) { print("y") } else { print("n") }'],
    'held-eq-held': ['local s = a.get(0)', 'local t = a.get(1)',
                     'if s != t { print("y") } else { print("n") }'],
    'held-rebind-int': ['local s = a.get(0)', 's = 7', 'print(s)'],
    'held-rebind-get': ['local s = a.get(0)', 's = a.get(1)', 'print(s)'],
    'held-rebind-twice': ['local s = a.get(0)', 's = "r"', 's = "u"', 'print(s)'],
    'held-rebind-missing': ['local s = a.get(0)', 's = a.get(9)', 'print(s)'],
    'held-rebind-after-use': ['local s = a.get(0)', 'print(s)', 's = "r"', 'print(s)'],
    'held-rebind-then-read': ['local s = a.get(0)', 's = "r"', 'print(a.get(0))', 'print(s)'],
    'held-alias': ['local s = a.get(0)', 'local t = s', 'print(t)'],
    'held-alias-rebind': ['local s = a.get(0)', 'local t = s', 's = "r"', 'print(t)', 'print(s)'],
    'held-across-push': ['local s = a.get(0)', 'a.push("z")', 'print(s)', 'print(a.length())'],
    'held-in-if': ['local s = a.get(0)', 'if 1 == 1 { print(s) }'],
    'held-in-loop': ['local s = a.get(0)', 'local i = 0', 'loop(i < 2) {', '  print(s)', '  i = i + 1', '}'],
    'held-rebind-in-if': ['local s = a.get(0)', 'if 1 == 1 { s = "r" }', 'print(s)'],
    'held-return': ['local s = a.get(0)', 'return s'],
    'push-get': ['a.push("z")', 'print(a.get(2))'],
    'push-int-get': ['a.push(3)', 'print(a.get(2))'],
    'alias-push': ['local b = a', 'b.push("z")', 'print(a.length())'],
    'set-text': ['a.set(0, "r")', 'print(a.get(0))'],
    'set-int': ['a.set(0, 9)', 'print(a.get(0))'],
    'insert-int': ['a.insert(0, 9)', 'print(a.get(0))'],
    'index-assign': ['a[0] = 9', 'print(a.get(0))'],
    'if-push': ['if 1 == 1 { a.push("z") }', 'print(a.length())'],
    'if-get': ['if 1 == 1 { print(a.get(0)) }'],
    'else-discard': ['if 1 == 2 { print("y") } else { a.get(0) }'],
    'loop-print': ['local i = 0', 'loop(i < 2) {', '  print(a.get(i))', '  i = i + 1', '}'],
    'loop-push': ['local i = 0', 'loop(i < 2) {', '  a.push("z")', '  i = i + 1', '}', 'print(a.length())'],
    'set-over-text': ['a.set(0, "r")', 'print(a.get(0))', 'print(a.get(1))'],
    'index-assign-text': ['a[1] = "w"', 'print(a.get(1))'],
    'index-assign-int-over-text': ['a[0] = 7', 'print(a.get(0))'],
    'set-missing-text': ['a.set(9, "r")', 'print("after")'],
    'push-element': ['a.push(a.get(0))', 'print(a.get(2))'],
    'push-held': ['local s = a.get(0)', 'a.push(s)', 'print(s)', 'print(a.get(2))'],
    'set-held': ['local s = a.get(1)', 'a.set(0, s)', 'print(a.get(0))', 'print(s)'],
    'set-element': ['a[1] = a.get(0)', 'print(a.get(1))'],
    'set-text-expression': ['local t = "u"', 'a.set(0, t + "x")', 'print(a.get(0))', 'print(t)'],
    'held-rebind-twice-get': ['local s = a.get(0)', 's = a.get(1)', 's = "r"', 'print(s)'],
    'loop-push-element': ['local i = 0', 'loop(i < 2) {', '  a.push(a.get(i))', '  i = i + 1', '}',
                          'print(a.get(2))', 'print(a.get(3))'],
    'set-then-eq': ['a.set(0, "r")', 'if a.get(0) == "r" { print("y") } else { print("n") }'],
    'set-then-add': ['a.set(0, "r")', 'print(a.get(0) + a.get(1))'],
    'set-in-if': ['if 1 == 1 { a.set(0, "r") }', 'print(a.get(0))'],
    'set-in-loop': ['local i = 0', 'loop(i < 2) {', '  a.set(i, "r")', '  i = i + 1', '}',
                    'print(a.get(1))'],
    'print-bool': ['print(true)', 'print(1 == 1)', 'print(a.get(0))'],
    'print-null': ['print(null)', 'print(a.get(0))'],
    'print-bool-concat': ['print("v=" + true)', 'local b = false', 'print("v=" + b)'],
    'push-bool': ['a.push(true)', 'print(a.get(2))'],
    'push-null': ['a.push(null)', 'print(a.get(2))'],
    'eq-get-bool': ['if a.get(0) == true { print("y") } else { print("n") }'],
    'eq-get-null': ['if a.get(1) == null { print("y") } else { print("n") }'],
    'set-bool': ['a.set(0, false)', 'print(a.get(0))'],
    'set-null': ['a.set(0, null)', 'print(a.get(0))'],
    'index-assign-null': ['a[0] = null', 'print(a.get(0))'],
    'bool-local-element': ['local x = true', 'local b = [x]', 'print(b.get(0))'],
    'if-element': ['if a.get(0) { print("y") } else { print("n") }'],
    'if-held-element': ['local s = a.get(0)', 'if s { print("y") } else { print("n") }'],
    'if-not-element': ['if not a.get(0) { print("y") } else { print("n") }'],
    'if-element-and': ['if a.get(0) and 1 == 1 { print("y") } else { print("n") }'],
    'second-array': ['local b = [3]', 'print(b.get(0))', 'print(a.get(0))'],
    'arithmetic': ['local x = 1', 'x = x + 1', 'print(x)'],
}

ENDS = {'implicit': [], 'return-0': ['return 0'], 'return-length': ['return a.length()']}

# What `main` holds before an operator statement whose value may be dropped.
HOLDINGS = {
    'none': [], 'int-local': ['local x = 4'], 'text-local': ['local x = "s"'],
    'null-local': ['local n = null'], 'array': ['local a = [1, 2]'], 'map': ['local m = %{ "k" => 1 }'], 'box': ['local b = new B()'],
}

OPERATORS = {
    'add': ['1 + 2'], 'less': ['1 < 2'], 'equal': ['"a" == "a"'], 'concat': ['"a" + "b"'],
    'and': ['true && false'], 'divide-zero': ['1 / 0'], 'add-mixed': ['1 + "a"'],
    'add-mixed-local': ['local z = 1 + "a"'], 'add-mixed-print': ['print(1 + "a")'],
    'subtract-text': ['"a" - 1'], 'in-if': ['if true { 1 + 2 }'],
    'in-loop': ['local i = 0', 'loop(i < 2) {', '  i = i + 1', '  i + 1', '}'],
    'on-local': ['local y = 3', 'y + y'], 'print-null-local': ['local z = null', 'print(z)'],
    'concat-null-local': ['local z = null', 'print("v=" + z)'], 'add-null-local': ['local z = null', 'print(z + 1)'], 'then-print': ['1 + 2', 'print("z")'],
}

NESTED_CALL_METHODS = (
    'f(a: i64): i64 { return a + 1 }',
    'g(a: i64, b: i64): i64 { return a * 10 + b }',
)
NESTED_CALL_BODIES = {
    'print': ([], ['print(Main.f(Main.f(i)))'], []),
    'assign': (['local x = 0'], ['x = Main.f(Main.f(i))'], ['print(x)']),
    'condition': ([], ['if Main.f(Main.f(i)) > 2 { print(1) } else { print(0) }'], []),
    'deep': ([], ['print(Main.f(Main.f(Main.f(i))))'], []),
    'two-arguments': ([], ['print(Main.g(Main.f(i), Main.f(2)))'], []),
}

REFUSAL = re.compile(r'\[([a-z][A-Za-z0-9_.:/ -]*/[^\]\n]*|freeze:contract)\](?:\[[^\]\n]*\])*')


def program(lines, before='', methods=()):
    text = ''.join(f'    {line}\n' for line in lines)
    members = ''.join(f'  {method}\n' for method in methods)
    return before + 'static box Main {\n' + members + '  main() {\n' + text + '  }\n}\n'


def programs(wanted):
    for array, made in ARRAYS.items():
        for body, lines in BODIES.items():
            for end, tail in ENDS.items():
                name = f'{array}.{body}.{end}'
                if wanted in name:
                    yield name, program(made + lines + tail)
    for holding, made in HOLDINGS.items():
        for operator, lines in OPERATORS.items():
            for end in ('implicit', 'return-0'):
                name = f'holds-{holding}.{operator}.{end}'
                if wanted in name:
                    yield name, program(made + lines + ENDS[end], 'box B { }\n' if holding == 'box' else '')
    for name, (setup, statement, tail) in NESTED_CALL_BODIES.items():
        for scope in ('body', 'loop'):
            case = f'nested-call.{scope}.{name}'
            if wanted not in case:
                continue
            body = statement
            if scope == 'loop':
                body = ['loop(i < 2) {', *[f'  {line}' for line in statement], '  i = i + 1', '}']
            yield case, program(['local i = 0', *setup, *body, *tail, 'return 0'],
                                methods=NESTED_CALL_METHODS)


def refusal(stderr):
    tags = [m.group(0) for m in REFUSAL.finditer(stderr)]
    named = [t for t in tags if not t.startswith(('[WARN', '[plugin'))]
    detail = re.search(r'\b(?:[A-Z][a-z]+){2,}(?=[ ({])', stderr)
    if not named:
        reason = re.search(r'\breason=\S+|error: [^;\n]{0,80}', stderr)
        return reason.group(0) if reason else ''
    return ''.join(dict.fromkeys(named))[:160] + (f' {detail.group(0)}' if detail else '')


def observe(side, source, directory):
    binary, runtime = side
    directory.mkdir()
    (directory / 'main.hako').write_text(source)
    env = dict(os.environ, NYASH_DISABLE_PLUGINS='1', TMPDIR=str(directory),
               HAKO_AOT_FFI_LIB=str(runtime / 'libhako_llvmc_ffi.so'),
               NYASH_NY_LLVM_COMPILER=str(runtime / 'ny-llvmc'))
    env.setdefault('NYASH_NY_LLVM_OPT_TOOL', 'opt-18')
    env.setdefault('NYASH_NY_LLVM_LLC_TOOL', 'llc-18')
    built = subprocess.run([binary, '--emit-exe', 'main.exe', '--emit-exe-nyrt', str(runtime), 'main.hako'],
                           cwd=directory, env=env, capture_output=True, text=True, errors='replace', timeout=300)
    if built.returncode != 0 or not (directory / 'main.exe').is_file():
        return ('refused', refusal(built.stderr))
    try:
        ran = subprocess.run([directory / 'main.exe'], cwd=directory, env=env, capture_output=True,
                             text=True, errors='replace', timeout=20)
    except subprocess.TimeoutExpired:
        return ('ran', 'timeout')
    return ('ran', f'exit={ran.returncode} out={ran.stdout!r}')


def require_tools(sides):
    """A missing tool would refuse both sides alike and hide every difference."""
    for _, runtime in sides:
        for name in ('libhako_llvmc_ffi.so', 'ny-llvmc'):
            if not (runtime / name).is_file():
                sys.exit(f'{runtime / name}: not found')


def kind(base, new):
    if base == new:
        return 'same'
    if base[0] == 'ran':
        return 'success-to-refusal' if new[0] == 'refused' else 'value-changed'
    return 'refusal-to-success' if new[0] == 'ran' else 'refusal-name'


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for flag in ('--base-bin', '--base-runtime', '--bin', '--runtime', '--out'):
        parser.add_argument(flag, required=True, type=lambda p: Path(p).resolve())
    parser.add_argument('--jobs', type=int, default=16)
    parser.add_argument('--filter', default='')
    args = parser.parse_args()
    sides = ((args.base_bin, args.base_runtime), (args.bin, args.runtime))
    require_tools(sides)
    selected = list(programs(args.filter))
    with TemporaryDirectory(prefix='array-shapes-') as work:
        def one(item):
            index, (name, source) = item
            results = [observe(side, source, Path(work) / f'{index}-{n}') for n, side in enumerate(sides)]
            result = kind(*results)
            if name.startswith('nested-call.') and any(
                side[0] != 'ran' or not side[1].startswith('exit=0 ') for side in results
            ):
                result = 'nested-call-failed'
            return (result, name, *results)
        with ThreadPoolExecutor(args.jobs) as pool:
            rows = list(pool.map(one, enumerate(selected)))
    args.out.write_text(''.join(
        f'{k}\t{name}\t{base[0]}\t{base[1]}\t{new[0]}\t{new[1]}\n' for k, name, base, new in rows))
    counts = {}
    for row in rows:
        counts[row[0]] = counts.get(row[0], 0) + 1
    ran = [sum(row[side][0] == 'ran' for row in rows) for side in (2, 3)]
    print(f'programs={len(rows)} base_ran={ran[0]} new_ran={ran[1]} ' + ' '.join(
        f'{k}={v}' for k, v in sorted(counts.items())))
    failures = ('success-to-refusal', 'value-changed', 'nested-call-failed')
    for label in failures:
        for k, name, base, new in rows:
            if k == label:
                print(f'{label}\t{name}\t{base[1]}\t=>\t{new[1]}')
    return int(any(counts.get(label) for label in failures))


if __name__ == '__main__':
    sys.exit(main())
