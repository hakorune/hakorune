#!/usr/bin/env python3
"""Exercise the public carrier acquisition with old and typed operands."""
from copy import deepcopy
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from published_lifecycle_v4_test_support import checked, compile_driver, env, release_driver, run


def frame(mode):
    return {'op': 'fault_frame_enter', 'dst': 2, 'mode': mode}


def result(block, dst):
    return {'op': 'invoke_normal_result', 'invoke_block': block, 'dst': dst}


def block(number, rows, terminator, targets=()):
    return {'id': number, 'instructions': [
        {'index': i, 'instruction': row} for i, row in enumerate(rows)],
        'terminator': {'index': len(rows), 'instruction': terminator},
        'edges': [{'target': target, 'args': None} for target in targets]}


def invoke(number, rows, operation, normal, fault):
    return block(number, rows, {'op': 'invoke', 'operation': operation,
                               'fault_frame': 2, 'normal': normal, 'fault': fault}, (normal, fault))


def returned(number, value, rows=()):
    return block(number, rows, {'op': 'return', 'value': value})


def failed(number):
    return block(number, [], {'op': 'return_fault', 'fault_frame': 2})


def function(name, role, params, blocks):
    return {'name': name, 'role': role, 'receiver': None, 'receiver_object': None,
            'params': params, 'entry': 0, 'blocks': blocks}


def program():
    root_call = {'kind': 'ordinary_call', 'result': 'dynamic_carrier',
                 'call': {'target': 1, 'args': [{'kind': 1, 'value': 1}], 'dst': None}}
    root = function('main', 'root_i64', [], [
        invoke(0, [frame('root_owned'), {'op': 'const_i64', 'dst': 1, 'value': 7}], root_call, 1, 5),
        invoke(1, [result(0, 3)], {'kind': 'dynamic_carrier_integer', 'carrier': 3, 'site': 3}, 2, 4),
        invoke(2, [result(1, 4)], {'kind': 'dynamic_carrier_end', 'carrier': 3, 'site': 4}, 3, 5),
        returned(3, 4),
        invoke(4, [], {'kind': 'dynamic_carrier_end', 'carrier': 3, 'site': 5}, 5, 5),
        failed(5),
    ])
    callee = function('Transport.probe/1', 'ordinary_dynamic_carrier', [
        {'integer_view': True, 'object_view': None, 'representation': 'borrowed_kind_payload_v1', 'value': 1},
    ], [
        invoke(0, [frame('borrowed')], {'kind': 'dynamic_materialize_borrowed', 'tagged': 1, 'site': 6}, 1, 2),
        returned(1, 3, [result(0, 3)]),
        failed(2),
    ])
    return {'schema': 'hako.published-lifecycle-physical-program.v2', 'fault_abi_version': 1,
            'process_result_site': 7, 'storage_profile': 1, 'functions': [root, callee], 'layouts': []}


def variants():
    yield 'tagged', program(), 7
    integer = {'op': 'const_i64', 'dst': 4, 'value': 7}
    for label, kind, producer, expected in [
        ('i64', 'i64', integer, 7),
        ('bool', 'bool', {'op': 'const_bool', 'dst': 4, 'value': True}, 70),
        ('null', 'null', {'op': 'const_null', 'dst': 4}, 70),
        ('both', 'i64', integer, None),
        ('neither', None, integer, None),
        ('wrong-kind', 'bool', integer, None),
        ('missing-definition', 'i64', None, None),
        ('null-vs-zero', 'null', dict(integer, value=0), None),
        ('unsupported-kind', 'f64', integer, None),
        ('late-definition', 'i64', integer, None),
    ]:
        graph = program()
        blocks = graph['functions'][1]['blocks']
        operation = blocks[0]['terminator']['instruction']['operation']
        if label != 'both':
            del operation['tagged']
        if kind is not None:
            operation['scalar'] = {'kind': kind, 'value': 4}
        if producer is not None:
            location = blocks[1] if label == 'late-definition' else blocks[0]
            index = len(location['instructions'])
            location['instructions'].append({'index': index, 'instruction': deepcopy(producer)})
            location['terminator']['index'] = index + 1
        yield label, graph, expected


def static_text_program(text):
    def acquire(kind, value, site):
        return {'kind': 'dynamic_materialize_borrowed', 'scalar': {'kind': kind, 'value': value}, 'site': site}

    def end(value, site):
        return {'kind': 'dynamic_carrier_end', 'carrier': value, 'site': site}

    return dict(program(), functions=[function('main', 'root_i64', [], [
        invoke(0, [frame('root_owned'), {'op': 'const_i64', 'dst': 1, 'value': 7}], acquire('i64', 1, 2), 1, 6),
        invoke(1, [result(0, 3), {'op': 'const_string', 'dst': 4, 'value': text}], acquire('static_text', 4, 3), 2, 5),
        invoke(2, [result(1, 5)], end(5, 4), 3, 5),
        invoke(3, [], end(3, 5), 4, 6),
        returned(4, 1),
        invoke(5, [], end(3, 6), 6, 6),
        failed(6),
    ])])


def static_text_cases(work, driver, archive, runtime):
    probe = Path(__file__).with_name('published_lifecycle_v4_runtime_probe.c')
    wraps = ('malloc', 'nyash.dynamic.checked_materialize_borrowed_v1', 'nyash.dynamic.checked_end_v1')
    for label, value in [('static-empty', ''), ('static-nonempty', 'retained literal')]:
        stem = work / label
        source, obj = stem.with_suffix('.json'), stem.with_suffix('.o')
        graph = static_text_program(value)
        source.write_text(json.dumps(graph))
        checked([driver, source, obj], env=runtime)
        checked(['cc', '-DHAKO_TEST_STATIC_TEXT_ACQUIRE', '-ffunction-sections',
                 '-Wl,--gc-sections', *[f'-Wl,--wrap={name}' for name in wraps],
                 probe, obj, archive, '-lpthread', '-ldl', '-lm', '-o', stem])
        result = run([stem], env=runtime, timeout=20)
        assert (result.returncode, result.stdout) == (7, 'STATIC_TEXT 2 2 0\n'), (label, result)
        if value:
            fault = run([stem], env=dict(runtime, V4_STATIC_TEXT_OOM='1'), timeout=20)
            assert (fault.returncode, fault.stdout) == (70, 'STATIC_TEXT 2 1 1\n'), fault
            assert 'reason=400 site=3 details=5,0' in fault.stderr, fault
            invalid = deepcopy(graph)
            invalid['functions'][0]['blocks'][1]['instructions'][1]['instruction'] = {
                'op': 'const_i64', 'dst': 4, 'value': 0}
            source.write_text(json.dumps(invalid))
            refused = run([driver, source, stem.with_suffix('.invalid.o')], env=runtime)
            assert refused.returncode == 1 and 'freeze:contract' in refused.stderr, refused
            assert not stem.with_suffix('.invalid.o').exists()
        print(label, 'PASS')


def main(archive):
    runtime = env(NYASH_DISABLE_PLUGINS='1')
    with TemporaryDirectory(prefix='hako carrier materialization ') as directory:
        work = Path(directory)
        ffi = os.environ.get('HAKO_AOT_FFI_LIB')
        driver = release_driver(work, Path(ffi).resolve().parent) if ffi else compile_driver(work)
        for label, graph, expected in variants():
            source, obj, exe = [work / (label + suffix) for suffix in ('.json', '.o', '')]
            source.write_text(json.dumps(graph))
            if expected is None:
                refusal = run([driver, source, obj], env=runtime)
                assert refusal.returncode == 1 and 'freeze:contract' in refusal.stderr, (label, refusal)
                assert not obj.exists(), label
            else:
                checked([driver, source, obj], env=runtime)
                checked(['cc', obj, archive, '-lpthread', '-ldl', '-lm', '-o', exe])
                result = run([exe], env=runtime, timeout=20)
                assert result.returncode == expected, (label, result)
                if expected == 70:
                    assert 'reason=302 site=3 ' in result.stderr, (label, result)
            print(label, 'PASS')
        static_text_cases(work, driver, archive, runtime)


if __name__ == '__main__':
    main(Path(sys.argv[1]))
