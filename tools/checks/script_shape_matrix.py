#!/usr/bin/env python3
"""Compare two compilers on generated Script programs (no `static box Main`).

Every program is (what the Script holds) x (body) x (tail), built and run by
both sides as array_shape_matrix.py does, with the same report and exit status.

  script_shape_matrix.py --base-bin B --base-runtime DIR --bin C --runtime DIR
                         --out rows.tsv [--jobs N] [--filter TEXT]
"""
import argparse, importlib.util, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
spec = importlib.util.spec_from_file_location('m', Path(__file__).with_name('array_shape_matrix.py'))
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)

HEADS = {'none': [], 'int': ['local x = 4'], 'text': ['local x = "s"'], 'bool': ['local x = true'],
         'null': ['local x = null'], 'float': ['local x = 1.5'], 'array': ['local a = [1, 2]'],
         'text-array': ['local a = ["p"]'], 'map': ['local m = %{ "k" => 1 }'], 'box': ['local b = new B()'],
         'two-int': ['local x = 4', 'local y = x + 1'], 'rebind': ['local x = 4', 'x = x + 1'],
         'static-call': [], 'free-call': [],
         'empty-array': ['local a = []'], 'new-array': ['local a = new ArrayBox()'],
         'mixed-array': ['local a = [1, "p", true, 1.5, null]'],
         'true-array': ['local a = [true]'], 'false-array': ['local a = [false]'], 'null-array': ['local a = [null]']}
BODIES = {
    'none': [], 'bool': ['print(true)'], 'false': ['print(false)'], 'eq': ['print(1 == 1)'], 'less': ['print(2 < 1)'],
    'concat-bool': ['print("v=" + true)'], 'concat-int': ['print("v=" + 7)'], 'concat': ['print("a" + "b")'],
    'null': ['print(null)'], 'void': ['print(void)'], 'text': ['print("p")'], 'int': ['print(7)'],
    'sum': ['print(1 + 2)'], 'neg': ['print(0 - 5)'], 'big': ['print(9223372036854775807)'],
    'float': ['print(1.5)'], 'local': ['print(x)'], 'local-concat': ['print("v=" + x)'], 'local-add': ['print(x + 1)'],
    'local-eq': ['print(x == x)'], 'two': ['print(true)', 'print("p")', 'print(null)', 'print(3)'],
    'order': ['print(1)', 'print("p")', 'print(2)', 'print("q")'],
    'divide-zero': ['print(1)', 'print(1 / 0)', 'print(2)'], 'overflow': ['print(9223372036854775807 + 1)'],
    'if': ['if true { print(true) } else { print(false) }'], 'if-local': ['local z = 1', 'if z == 1 { print(z == 1) }'],
    'loop': ['local i = 0', 'loop(i < 3) {', '  print(i == 1)', '  i = i + 1', '}'],
    'array-get': ['print(a.get(0))'], 'array-length': ['print(a.length())'], 'not': ['print(not true)'],
    'and': ['print(true && false)'], 'rebind-print': ['local q = false', 'q = true', 'print(q)'],
    'array-if': ['if a.get(0) { print("y") } else { print("n") }'],
    'array-if-held': ['local s = a.get(0)', 'if s { print("y") } else { print("n") }'],
    'array-if-not': ['if not a.get(0) { print("y") } else { print("n") }'],
    'array-if-and': ['if a.get(0) and 1 == 1 { print("y") } else { print("n") }'],
    'array-index': ['print(a[0])'], 'array-local': ['local v = a.get(0)', 'print(v)'],
    'array-concat': ['print("v=" + a.get(0))'], 'array-add': ['print(a.get(0) + 1)'],
    'array-eq': ['print(a.get(0) == 1)'], 'array-less': ['print(a.get(0) < 2)'], 'array-oob': ['print(a.get(9))'],
    'array-push': ['a.push(3)', 'print(a.length())'], 'array-push-text': ['a.push("z")', 'print(a.length())'],
    'array-set': ['a.set(0, 9)', 'print(a.get(0))'], 'array-index-set': ['a[0] = 9', 'print(a[0])'],
    'array-if-push': ['if a.length() == 1 { a.push(3) }', 'print(a.length())'],
    'array-loop': ['local i = 0', 'loop(i < a.length()) {', '  print(a.get(i))', '  i = i + 1', '}'],
    'static': ['print(H.f())'], 'free': ['print(g())'], 'static-bool': ['print(H.b())'], 'discard': ['1 + 2', 'print(true)'],
}
TAILS = {'none': [], 'int': ['7'], 'thirty': ['30'], 'zero': ['0'], 'big': ['256'], 'neg': ['0 - 1'], 'bool': ['true'],
         'null': ['null'], 'text': ['"s"'], 'float': ['1.5'], 'sum': ['3 + 4'], 'ret': ['return 5'],
         'max': ['9223372036854775807'], 'over': ['9223372036854775807 + 1'],
         'ret-bare': ['return'], 'print': ['print("end")'], 'local': ['local t = 9', 't'], 'cmp': ['1 == 2']}
PRELUDE = {'box': 'box B { }\n', 'static-call': 'static box H { f() { return 3 } b() { return true } }\n',
           'free-call': 'function g() { return 3 }\n'}

def programs(wanted):
    for h, head in HEADS.items():
        for b, body in BODIES.items():
            text = ' '.join(body)
            if ('x' in b.split('-')[0] or b.startswith('local')) and not any(l.startswith('local x') for l in head): continue
            if b.startswith('array') and 'array' not in h: continue
            if b.startswith('static') and h != 'static-call': continue
            if b == 'free' and h != 'free-call': continue
            tails = TAILS if h in ('none', 'int', 'array') else {k: TAILS[k] for k in ('none', 'thirty', 'ret', 'bool')}
            if h == 'none' or b in ('none', 'bool', 'int', 'text', 'null', 'two'):
                pass
            else:
                tails = {k: tails[k] for k in ('none', 'thirty') if k in tails}
            for t, tail in tails.items():
                name = f'{h}.{b}.{t}'
                if wanted in name:
                    yield name, PRELUDE.get(h, '') + ''.join(l + '\n' for l in head + body + tail)

def main():
    p = argparse.ArgumentParser()
    for f in ('--base-bin', '--base-runtime', '--bin', '--runtime', '--out'):
        p.add_argument(f, required=True, type=lambda v: Path(v).resolve())
    p.add_argument('--jobs', type=int, default=16); p.add_argument('--filter', default='')
    a = p.parse_args()
    sides = ((a.base_bin, a.base_runtime), (a.bin, a.runtime))
    selected = list(programs(a.filter))
    with TemporaryDirectory(prefix='script-shapes-') as work:
        def one(item):
            i, (name, source) = item
            r = [m.observe(s, source, Path(work) / f'{i}-{n}') for n, s in enumerate(sides)]
            return (m.kind(*r), name, *r)
        m.require_tools(sides)
        with ThreadPoolExecutor(a.jobs) as pool:
            rows = list(pool.map(one, enumerate(selected)))
    a.out.write_text(''.join(f'{k}\t{n}\t{b[0]}\t{b[1]}\t{c[0]}\t{c[1]}\n' for k, n, b, c in rows))
    counts = {}
    for row in rows: counts[row[0]] = counts.get(row[0], 0) + 1
    print(f'programs={len(rows)} base_ran={sum(r[2][0]=="ran" for r in rows)} new_ran={sum(r[3][0]=="ran" for r in rows)} ' + ' '.join(f'{k}={v}' for k, v in sorted(counts.items())))
    return 1 if counts.get('success-to-refusal') or counts.get('value-changed') else 0
if __name__ == '__main__': sys.exit(main())
