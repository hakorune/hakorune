#!/usr/bin/env python3
"""A local I64 Array through checked Append, Set and Insert, ended once.

The program is the physical form of AW-I0 (`[1]`, push 1, set(0,3),
insert(1,4), [0]=5, [1]=6). A probe reads the Array back after every write
and at its End. Both Array placements are exercised: a direct counted
allocation ends through the mixed handle End, a local value Array through
`array_residence_release`. Insert outside 0..n, an injected Append Fault and
an InvalidContract status are checked separately.

Block order is not meaning: the same program with only its blocks listed in
another order must run, fault and refuse exactly the same way.
"""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from published_lifecycle_v4_test_support import ARCHIVE, TESTS, checked, compile_driver, env, release_driver, run

FRAME = 1
ARRAY = 2
WRITES = [('append', None, 1), ('append', None, 1), ('set', 0, 3), ('insert', 1, 4), ('set', 0, 5), ('set', 1, 6)]
EXPECTED = ['[1]', '[1,1]', '[3,1]', '[3,4,1]', '[5,4,1]', '[5,6,1]']


def block(number, rows, terminator, targets=()):
    return {'id': number, 'instructions': [
        {'index': i, 'instruction': row} for i, row in enumerate(rows)],
        'terminator': {'index': len(rows), 'instruction': terminator},
        'edges': [{'target': target, 'args': None} for target in targets]}


def invoke(number, rows, operation, normal, fault):
    return block(number, rows, {'op': 'invoke', 'operation': operation,
                               'fault_frame': FRAME, 'normal': normal, 'fault': fault}, (normal, fault))


def failed(number):
    return block(number, [], {'op': 'return_fault', 'fault_frame': FRAME})


def program(counted, writes=WRITES):
    """Sites: allocation 0, writes 1.., the Normal End 20, each write's Fault End 30.."""
    new = {'kind': 'array_new', 'site': 0}
    if counted:
        new['placement'] = 'direct_counted'

    def end(number, site, then, fault):
        if counted:
            return invoke(number, [], {'kind': 'counted_box_release', 'builtin_target': 'array', 'end': [],
                                       'nullable': False, 'site': site, 'value': ARRAY}, then, fault)
        return block(number, [{'op': 'array_residence_release', 'value': ARRAY}], {'op': 'jump', 'target': then, 'args': None}, (then,))

    blocks = [invoke(0, [{'op': 'fault_frame_enter', 'dst': FRAME, 'mode': 'root_owned'}], new, 10, 1), failed(1)]
    value = 3
    for k, (action, index, element) in enumerate(writes):
        rows = [{'op': 'invoke_normal_result', 'invoke_block': 0, 'dst': ARRAY}] if k == 0 else []
        operation = {'array': ARRAY, 'representation': 'i64', 'site': 1 + k}
        if index is not None:
            rows.append({'op': 'const_i64', 'dst': value, 'value': index})
            operation.update(kind='array_indexed_write', action=action, index=value)
            value += 1
        else:
            operation['kind'] = 'array_append'
        rows.append({'op': 'const_i64', 'dst': value, 'value': element})
        operation['value'] = value
        value += 1
        normal = 10 + k + 1 if k + 1 < len(writes) else 20
        blocks.append(invoke(10 + k, rows, operation, normal, 40 + k))
        blocks.append(end(40 + k, 30 + k, 50, 50))
    blocks.append(block(20, [{'op': 'const_i64', 'dst': 99, 'value': 0}], {'op': 'jump', 'target': 22, 'args': None}, (22,)))
    blocks.append(end(22, 21, 23, 50))
    blocks.append(block(23, [], {'op': 'return', 'value': 99}))
    blocks.append(failed(50))
    root = {'name': 'main', 'role': 'root_i64', 'receiver': None, 'receiver_object': None,
            'params': [], 'entry': 0, 'blocks': sorted(blocks, key=lambda row: row['id'])}
    return {'schema': 'hako.published-lifecycle-physical-program.v2', 'fault_abi_version': 1,
            'process_result_site': 60, 'storage_profile': 1, 'functions': [root], 'layouts': []}


def reordered(physical):
    """The same program with its blocks listed out of id order."""
    other = json.loads(json.dumps(physical))
    for function in other['functions']:
        function['blocks'].reverse()
    return other


def with_insert_index(index):
    return [row if row[0] != 'insert' else ('insert', index, row[2]) for row in WRITES]


def build(work, driver, archive, runtime, label, physical):
    source, obj, exe = [work / (label + suffix) for suffix in ('.json', '.o', '')]
    source.write_text(json.dumps(physical))
    checked([driver, source, obj], env=runtime)
    wraps = ['nyash.array.checked_append_i64_v1', 'nyash.array.checked_set_i64_v1',
             'nyash.array.checked_insert_i64_v1', 'nyrt_handle_release_h']
    checked(['cc', obj, TESTS / 'published_lifecycle_v4_array_write_probe.c',
             *('-Wl,--wrap=' + name for name in wraps), archive, '-lpthread', '-ldl', '-lm', '-o', exe])
    return exe


def lines(result, prefix):
    return [line.split('[', 1)[1].rstrip(']') for line in result.stdout.splitlines() if line.startswith(prefix)]


def main(archive):
    runtime = env(NYASH_DISABLE_PLUGINS='1')
    with TemporaryDirectory(prefix='hako local array write ') as directory:
        work = Path(directory)
        ffi = os.environ.get('HAKO_AOT_FFI_LIB')
        driver = release_driver(work, Path(ffi).resolve().parent) if ffi else compile_driver(work)
        for counted, order in ((True, None), (False, None), (True, reordered), (False, reordered)):
            placement = ('counted' if counted else 'value') + ('-reordered' if order else '')
            listed = order or (lambda physical: physical)
            exe = build(work, driver, archive, runtime, f'{placement}-normal', listed(program(counted)))
            result = run([exe], env=runtime, timeout=20)
            reads = [line.split('[', 1)[1].rstrip(']') for line in result.stdout.splitlines()
                     if line.split(' ', 1)[0] in ('APPEND', 'SET', 'INSERT')]
            assert result.returncode == 0, (placement, result)
            assert ['[' + r + ']' for r in reads] == EXPECTED, (placement, result.stdout)
            assert lines(result, 'END') == ['5,6,1'], (placement, result.stdout)
            assert '[fault:primary]' not in result.stderr, (placement, result)
            print(placement, 'normal PASS')

            for index in (-1, 3):
                exe = build(work, driver, archive, runtime, f'{placement}-insert{index}',
                            listed(program(counted, with_insert_index(index))))
                result = run([exe], env=runtime, timeout=20)
                assert result.returncode == 70, (placement, index, result)
                assert lines(result, 'INSERT') == ['3,1'], (placement, index, result.stdout)
                assert not lines(result, 'SET site=5') and not lines(result, 'SET site=6'), (placement, index, result.stdout)
                assert lines(result, 'END') == ['3,1'], (placement, index, result.stdout)
                assert result.stderr.count('[fault:primary]') == 1, (placement, index, result)
                assert f'reason=206 site=4 details={index},0' in result.stderr, (placement, index, result)
                print(placement, f'insert {index} PASS')

            exe = build(work, driver, archive, runtime, f'{placement}-append-fault', listed(program(counted)))
            result = run([exe], env=dict(runtime, HAKO_TEST_APPEND_FAULT='2'), timeout=20)
            assert result.returncode == 70, (placement, result)
            assert lines(result, 'APPEND') == ['1', '1'] and not lines(result, 'SET'), (placement, result.stdout)
            assert lines(result, 'END') == ['1'], (placement, result.stdout)
            assert 'reason=900 site=2 details=1,0' in result.stderr, (placement, result)
            print(placement, 'append fault PASS')

            result = run([exe], env=dict(runtime, HAKO_TEST_WRITE_INVALID='2'), timeout=20)
            assert result.returncode == 70, (placement, result)
            assert '[fault:primary]' not in result.stderr, (placement, result)
            assert not lines(result, 'SET site=5'), (placement, result.stdout)
            print(placement, 'invalid contract PASS')

        refused = program(True)
        next(b for b in refused['functions'][0]['blocks'] if b['id'] == 10)['terminator']['instruction']['operation']['representation'] = 'text'
        # A flow refusal names one block: the second Append reads an undefined value.
        unflowed = program(True)
        next(b for b in unflowed['functions'][0]['blocks'] if b['id'] == 11)['terminator']['instruction']['operation']['array'] = 98
        for label, physical in [('text-representation', refused), ('undefined-array', unflowed)]:
            messages = []
            for suffix, listed in (('', physical), ('-reordered', reordered(physical))):
                source, obj = work / (label + suffix + '.json'), work / (label + suffix + '.o')
                source.write_text(json.dumps(listed))
                refusal = run([driver, source, obj], env=runtime)
                assert refusal.returncode == 1 and 'freeze:contract' in refusal.stderr, (label, refusal)
                assert not obj.exists(), (label, suffix)
                messages.append(refusal.stderr)
            assert messages[0] == messages[1], (label, messages)
            print(label, 'refused PASS')


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else ARCHIVE)
