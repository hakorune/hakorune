#!/usr/bin/env python3
"""Exercise synchronous borrowing on a hand-authored physical call graph."""

import json
import os
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory

from published_lifecycle_v4_materialization_test import (
    failed, frame, function, invoke, program, result, returned,
)
from published_lifecycle_v4_test_support import (
    ARCHIVE, TESTS, YYJSON, checked, env, release_driver, run,
)


def graph(kind, integer_view=False, spent=False, scalar_forgery=False,
          second_integer_view=None):
    data = program()
    root, materialize = data['functions']
    initial = {'op': 'const_i64', 'dst': 1, 'value': 7}
    call = root['blocks'][0]['terminator']['instruction']['operation']
    if kind == 'text':
        initial = None
        call['call']['args'] = [{
            'kind': 'borrowed_text', 'operand': {'kind': 'static_text', 'utf8': '猫é'},
        }]
        param = materialize['params'][0]
        del param['integer_view']
        param['text_view'] = True
    elif kind in ('null', 'bool'):
        call['call']['args'] = []
        materialize['params'] = []
        scalar = {'op': 'const_null', 'dst': 1} if kind == 'null' else {
            'op': 'const_bool', 'dst': 1, 'value': True,
        }
        materialize['blocks'][0] = invoke(0, [frame('borrowed'), scalar], {
            'kind': 'dynamic_materialize_borrowed', 'scalar': {'kind': kind, 'value': 1}, 'site': 6,
        }, 1, 2)
        initial = None
    end = {'kind': 'dynamic_carrier_end', 'carrier': 3, 'site': 10}
    borrow = {'kind': 'ordinary_call', 'result': 'i64', 'call': {
        'target': 2, 'args': [{'kind': 'borrowed_carrier', 'value': 3}], 'dst': None,
    }}
    enters = [frame('root_owned')] + ([initial] if initial else [])
    rows = [result(0, 3)]
    if scalar_forgery:
        borrow['call']['args'][0]['value'] = 9
        rows += [{'op': 'const_i64', 'dst': 9, 'value': 7}]
    root['blocks'] = [
        invoke(0, enters, call, 1, 5),
        invoke(1, rows, borrow, 2, 4),
        invoke(2, [result(1, 4)], end, 3, 5),
        returned(3, 4),
        invoke(4, [], end, 5, 5),
        failed(5),
    ]
    if spent:
        root['blocks'][1] = invoke(1, rows, end, 6, 5)
        root['blocks'][2] = returned(2, 4, [result(6, 4)])
        root['blocks'][4] = invoke(6, [], borrow, 2, 5)
    param = {'value': 1, 'representation': 'borrowed_kind_payload_v1', 'object_view': None}
    if integer_view:
        param['integer_view'] = True
    params = [param]
    if second_integer_view is not None:
        second = dict(param, value=3)
        if second_integer_view:
            second['integer_view'] = True
        params.append(second)
        borrow['call']['args'].append(dict(borrow['call']['args'][0]))
    data['functions'].append(function(f'Sink.apply/{len(params)}', 'ordinary_i64', params, [
        returned(0, 7, [frame('borrowed'), {'op': 'const_i64', 'dst': 7, 'value': 7}]),
    ]))
    return data


def main():
    ffi = os.environ.get('HAKO_AOT_FFI_LIB')
    if not ffi or not Path(ffi).is_file():
        raise SystemExit('carrier borrow test: HAKO_AOT_FFI_LIB must name the built FFI library '
                         f'(the release driver links against its directory); got {ffi!r}')
    with TemporaryDirectory(prefix='hako carrier borrow ') as directory:
        work = Path(directory)
        driver = release_driver(work, Path(ffi).resolve().parent)
        runtime = env(NYASH_DISABLE_PLUGINS='1')
        probe = TESTS / 'published_lifecycle_v4_carrier_borrow_probe.c'
        generator, llvm, reader = [work / name for name in ('generator', 'text.ll', 'text.o')]
        checked(['cc', '-DHAKO_EMIT_CARRIER_TEXT_PROBE', '-ffunction-sections',
                 '-Wl,--gc-sections', '-I' + str(YYJSON), probe, YYJSON / 'yyjson.c',
                 '-o', generator])
        llvm.write_text(checked([generator]).stdout)
        assert 'struse0_0:' in llvm.read_text()
        clang = shutil.which('clang-18') or shutil.which('clang')
        assert clang, 'clang is required to exercise the generated Text reader'
        checked([clang, '-Wno-override-module', '-c', llvm, '-o', reader])
        cases = [('text', False, None, 4, 7), ('null', False, None, 0, 7),
                 ('bool', False, None, 2, 7), ('i64', True, None, 1, 7),
                 ('text', True, None, 4, 70), ('null', True, None, 0, 70),
                 ('text', False, False, 4, 7), ('text', False, True, 4, 70)]
        for number, (kind, integer_view, second_integer_view, tag, expected) in enumerate(cases):
            source, obj, exe = [work / f'case-{number}{suffix}' for suffix in ('.json', '.o', '')]
            source.write_text(json.dumps(graph(kind, integer_view,
                                               second_integer_view=second_integer_view)))
            checked([driver, source, obj], env=runtime)
            checked(['cc', obj, probe, reader, ARCHIVE,
                     '-Wl,--wrap=nyash.dynamic.checked_borrow_tagged_v1',
                     '-Wl,--wrap=nyash.dynamic.checked_end_v1', '-lpthread', '-ldl', '-lm', '-o', exe])
            actual = run([exe], env=runtime, timeout=20)
            assert actual.returncode == expected, (kind, integer_view, actual)
            observations = [line for line in actual.stderr.splitlines()
                            if line.startswith(('BORROW ', 'END '))]
            borrow_count = 1 if second_integer_view is None else 2
            assert observations == [f'BORROW {tag}'] * borrow_count + ['END 0'], actual
            assert ('reason=302' in actual.stderr) == (expected == 70), actual
            print(kind, 'integer_view' if integer_view else 'opaque',
                  f'second_integer_view={second_integer_view}', 'PASS')
        for label, program_input in [('spent', graph('i64', spent=True)),
                                     ('scalar forgery', graph('i64', scalar_forgery=True))]:
            source, obj = work / 'invalid.json', work / 'invalid.o'
            source.write_text(json.dumps(program_input))
            actual = run([driver, source, obj], env=runtime)
            assert actual.returncode == 1 and 'freeze:contract' in actual.stderr, (label, actual)
            assert not obj.exists(), label
            print(label, 'PASS')


if __name__ == '__main__':
    main()
