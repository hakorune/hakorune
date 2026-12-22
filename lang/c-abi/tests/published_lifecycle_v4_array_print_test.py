#!/usr/bin/env python3
"""Print borrows the carrier read from an Array: one End on every path."""
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from published_lifecycle_v4_materialization_test import (
    block, failed, frame, function, invoke, result, returned,
)
from published_lifecycle_v4_test_support import ARCHIVE, TESTS, env, checked, release_driver, run


def release(site):
    return {'kind': 'counted_box_release', 'builtin_target': 'array', 'end': [],
            'nullable': False, 'value': 2, 'site': site}


def end(site):
    return {'kind': 'dynamic_carrier_end', 'carrier': 5, 'site': site}


def jump(number, target):
    return block(number, [], {'op': 'jump', 'target': target, 'args': None}, (target,))


def graph(element, index=0):
    """`element` is the appended Integer, or the appended Text literal."""
    append = {'kind': 'array_append', 'array': 2, 'site': 1}
    rows = [result(0, 2)]
    if isinstance(element, str):
        append.update(representation='text', value={'kind': 'static_text', 'utf8': element})
    else:
        append.update(representation='i64', value=3)
        rows.append({'op': 'const_i64', 'dst': 3, 'value': element})
    blocks = [
        invoke(0, [{'op': 'fault_frame_enter', 'dst': 1, 'mode': 'root_owned'}],
               {'kind': 'array_new', 'placement': 'direct_counted', 'site': 0}, 1, 2),
        invoke(2, rows, append, 3, 4),
        invoke(3, [{'op': 'const_i64', 'dst': 4, 'value': index}],
               {'kind': 'dynamic_array_get', 'array': 2, 'index': 4, 'site': 2}, 5, 6),
        invoke(5, [result(3, 5)], {'kind': 'string_print', 'site': 4,
               'value': {'kind': 'dynamic_carrier', 'value': 5}}, 7, 8),
        invoke(7, [], end(7), 9, 10),
        invoke(9, [{'op': 'const_i64', 'dst': 7, 'value': 0}], release(8), 11, 12),
        returned(11, 7),
        # Normal-only landings stay exclusive; every Fault edge ends what it holds.
        invoke(8, [], end(9), 13, 14),
        invoke(4, [], release(3), 15, 16),
        invoke(6, [], release(5), 17, 18),
        invoke(10, [], release(6), 19, 20),
        jump(13, 10), jump(14, 10), jump(15, 90), jump(16, 90), jump(17, 90),
        jump(18, 90), jump(19, 90), jump(20, 90), jump(12, 90),
        failed(90),
    ]
    # `array_new` owns nothing on its Fault edge.
    blocks[0]['terminator']['instruction']['fault'] = 90
    blocks[0]['edges'][1]['target'] = 90
    blocks[0]['terminator']['instruction']['normal'] = 2
    blocks[0]['edges'][0]['target'] = 2
    for row in blocks + [returned(0, 0)]:
        term = row['terminator']['instruction']
        if term['op'] in ('invoke', 'return_fault'):
            term['fault_frame'] = 1
    return {'schema': 'hako.published-lifecycle-physical-program.v2', 'fault_abi_version': 1,
            'process_result_site': 10, 'storage_profile': 1, 'layouts': [],
            'functions': [function('main', 'root_i64', [], blocks)]}


def at(data, number):
    return next(row for row in data['functions'][0]['blocks'] if row['id'] == number)


def printed_twice(after_end):
    """A second Print of the same carrier, placed before or after its one End."""
    data = graph(7)
    blocks = data['functions'][0]['blocks']
    first, ending = at(data, 5), at(data, 7)
    second = {'kind': 'string_print', 'site': 10, 'value': {'kind': 'dynamic_carrier', 'value': 5}}
    if after_end:
        # End Normal lands on the second Print, which then continues the release.
        ending['terminator']['instruction']['normal'] = 21
        ending['edges'][0]['target'] = 21
        late = invoke(21, [], second, 9, 22)
        extra = [late, invoke(22, [], release(11), 23, 24), jump(23, 90), jump(24, 90)]
    else:
        first['terminator']['instruction']['normal'] = 21
        first['edges'][0]['target'] = 21
        extra = [invoke(21, [], second, 7, 22), invoke(22, [], end(11), 23, 24),
                 invoke(23, [], release(12), 25, 26), invoke(24, [], release(13), 27, 28),
                 *[jump(number, 90) for number in (25, 26, 27, 28)]]
    for row in extra:
        term = row['terminator']['instruction']
        if term['op'] == 'invoke':
            term['fault_frame'] = 1
    blocks[-1:-1] = extra
    data['process_result_site'] = 14
    return data


def rejected():
    tagged = graph(7)
    at(tagged, 5)['terminator']['instruction']['operation']['value'] = {
        'kind': 'tagged_dynamic', 'value': 4}
    yield 'raw dynamic', tagged
    forged = graph(7)
    at(forged, 5)['terminator']['instruction']['operation']['value']['value'] = 4
    yield 'not a carrier', forged
    yield 'print after End', printed_twice(after_end=True)


def main():
    ffi = os.environ.get('HAKO_AOT_FFI_LIB')
    if not ffi or not Path(ffi).is_file():
        raise SystemExit(f'array print test: HAKO_AOT_FFI_LIB must name the built FFI library; got {ffi!r}')
    with TemporaryDirectory(prefix='hako array print ') as directory:
        work = Path(directory)
        driver = release_driver(work, Path(ffi).resolve().parent)
        runtime = env(NYASH_DISABLE_PLUGINS='1')
        probe = TESTS / 'published_lifecycle_v4_array_print_probe.c'

        def build(name, data, defines=()):
            source, obj, exe = [work / f'{name}{suffix}' for suffix in ('.json', '.o', '')]
            source.write_text(json.dumps(data))
            checked([driver, source, obj], env=runtime)
            checked(['cc', *defines, obj, probe, ARCHIVE,
                     *['-Wl,--wrap=nyash.' + symbol for symbol in (
                         'dynamic.checked_array_get_v1', 'string.checked_print_v1',
                         'dynamic.checked_end_v1')],
                     '-lpthread', '-ldl', '-lm', '-o', exe])
            return run([exe], env=runtime, timeout=20)

        for name, element, index, shown in (('integer', 7, 0, '7\n'), ('text', 'p', 0, 'p\n'),
                                             ('missing', 7, 1, 'null\n')):
            actual = build(name, graph(element, index))
            assert (actual.returncode, actual.stdout) == (0, shown), (name, actual)
            assert actual.stderr.count('END 0') == actual.stderr.count('END ') == 1, actual
            for define, ends, reason in (('-DTEST_FAIL_PRINT', 1, 9402), ('-DTEST_FAIL_GET', 0, 9401)):
                actual = build(name, graph(element, index), [define])
                assert (actual.returncode, actual.stdout) == (70, ''), (name, define, actual)
                assert actual.stderr.count('END 0') == actual.stderr.count('END ') == ends, actual
                assert f'reason={reason}' in actual.stderr, actual
            print(name, 'PASS')
        # The same second Print is accepted while the carrier is still live.
        actual = build('twice', printed_twice(after_end=False))
        assert (actual.returncode, actual.stdout) == (0, '7\n7\n'), actual
        assert actual.stderr.count('END ') == 1, actual
        print('print twice PASS')
        for label, data in rejected():
            source, obj = work / 'invalid.json', work / 'invalid.o'
            source.write_text(json.dumps(data))
            actual = run([driver, source, obj], env=runtime)
            assert actual.returncode == 1 and 'freeze:contract' in actual.stderr, (label, actual)
            assert not obj.exists(), label
            print(label, 'PASS')


if __name__ == '__main__':
    main()
