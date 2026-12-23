#!/usr/bin/env python3
"""An Array literal of Text, I64, Bool and null releases once on every path."""
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from published_lifecycle_v4_array_print_test import at, graph, jump, release
from published_lifecycle_v4_materialization_test import block, invoke
from published_lifecycle_v4_test_support import ARCHIVE, TESTS, env, checked, release_driver, run


def literal(second, through_copy=False, first_element='p', set_index=None):
    """`[first_element, second]`, then print element 1."""
    data = graph(first_element, 1)
    blocks = data['functions'][0]['blocks']
    first = at(data, 2)
    first['terminator']['instruction']['normal'] = 25
    first['edges'][0]['target'] = 25
    array, rows = 2, []
    if through_copy:
        array = 8
        rows.append({'op': 'copy', 'dst': 8, 'src': 2})
    append = {'kind': 'array_append', 'array': array, 'site': 11}
    if isinstance(second, str):
        append.update(representation='text', value={'kind': 'static_text', 'utf8': second})
    elif second is None or isinstance(second, bool):
        append.update(representation='null' if second is None else 'bool', value=9)
        rows.append({'op': 'const_null', 'dst': 9} if second is None
                    else {'op': 'const_bool', 'dst': 9, 'value': second})
    else:
        append.update(representation='i64', value=9)
        rows.append({'op': 'const_i64', 'dst': 9, 'value': second})
    if set_index is not None:
        # The second write replaces (or appends at) a written index instead.
        append.update(kind='array_indexed_write', action='set', index=10)
        rows.append({'op': 'const_i64', 'dst': 10, 'value': set_index})
    extra = [invoke(25, rows, append, 3, 26), invoke(26, [], release(12), 27, 28),
             jump(27, 90), jump(28, 90)]
    for row in extra:
        term = row['terminator']['instruction']
        if term['op'] == 'invoke':
            term['fault_frame'] = 1
    blocks[-1:-1] = extra
    data['process_result_site'] = 14
    return data


def main():
    ffi = os.environ.get('HAKO_AOT_FFI_LIB')
    if not ffi or not Path(ffi).is_file():
        raise SystemExit(f'array literal test: HAKO_AOT_FFI_LIB must name the built FFI library; got {ffi!r}')
    with TemporaryDirectory(prefix='hako array literal ') as directory:
        work = Path(directory)
        driver = release_driver(work, Path(ffi).resolve().parent)
        runtime = env(NYASH_DISABLE_PLUGINS='1')
        probe = TESTS / 'published_lifecycle_v4_array_literal_probe.c'

        def build(data, defines=()):
            source, obj, exe = [work / f'program{suffix}' for suffix in ('.json', '.o', '')]
            source.write_text(json.dumps(data))
            checked([driver, source, obj], env=runtime)
            checked(['cc', *defines, obj, probe, ARCHIVE,
                     '-Wl,--wrap=nyash.array.checked_append_text_v1', '-Wl,--wrap=nyrt_handle_release_h',
                     '-Wl,--wrap=nyash.array.checked_append_bool_v1',
                     '-Wl,--wrap=nyash.array.checked_append_null_v1',
                     '-Wl,--wrap=nyash.array.checked_set_bool_v1',
                     '-Wl,--wrap=nyash.array.checked_set_null_v1',
                     '-lpthread', '-ldl', '-lm', '-o', exe])
            return run([exe], env=runtime, timeout=20)

        actual = build(literal('q'))
        assert (actual.returncode, actual.stdout) == (0, 'q\n'), actual
        assert actual.stderr.count('RELEASE') == 1, actual
        print('two Text elements PASS')
        # The same shape with two I64 elements is accepted.
        actual = build(literal(9, first_element=7))
        assert (actual.returncode, actual.stdout) == (0, '9\n'), actual
        print('two I64 elements PASS')
        for child in (1, 2):
            actual = build(literal('q'), [f'-DTEST_FAIL_APPEND={child}'])
            assert (actual.returncode, actual.stdout) == (70, ''), (child, actual)
            assert actual.stderr.count('RELEASE') == 1 and 'reason=9403' in actual.stderr, actual
            print(f'element {child} Fault PASS')
        for label, second, printed, fail in (('I64', 9, '9', None), ('Bool', True, 'true', 'BOOL'),
                                            ('null', None, 'null', 'NULL')):
            actual = build(literal(second))
            assert (actual.returncode, actual.stdout) == (0, printed + '\n'), (label, actual)
            assert actual.stderr.count('RELEASE') == 1, (label, actual)
            if fail:
                actual = build(literal(second), [f'-DTEST_FAIL_{fail}=1'])
                assert (actual.returncode, actual.stdout) == (70, ''), (label, actual)
                assert actual.stderr.count('RELEASE') == 1 and 'reason=9403' in actual.stderr, actual
            print(f'Text then {label} PASS')
        for label, value, printed, fail in (('Bool', False, 'false', 'BOOL'), ('null', None, 'null', 'NULL')):
            actual = build(literal(value, set_index=1))
            assert (actual.returncode, actual.stdout) == (0, printed + '\n'), (label, actual)
            assert actual.stderr.count('RELEASE') == 1, (label, actual)
            for defines, index in (([f'-DTEST_FAIL_SET_{fail}=1'], 1), ([], 5)):
                actual = build(literal(value, set_index=index), defines)
                assert (actual.returncode, actual.stdout) == (70, ''), (label, index, actual)
                assert actual.stderr.count('RELEASE') == 1, (label, index, actual)
            print(f'set {label} and its Faults PASS')
        # A mixed Array reached through a copy has no slot class and is refused.
        source, obj = work / 'invalid.json', work / 'invalid.o'
        source.write_text(json.dumps(literal(9, through_copy=True)))
        actual = run([driver, source, obj], env=runtime)
        assert actual.returncode == 1 and 'freeze:contract' in actual.stderr, actual
        assert not obj.exists()
        print('mixed through a copy PASS', actual.stderr.strip().splitlines()[-1][:160])


if __name__ == '__main__':
    main()
