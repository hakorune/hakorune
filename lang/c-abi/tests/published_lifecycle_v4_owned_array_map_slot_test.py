#!/usr/bin/env python3
"""An Array that holds Maps admits a counted Map child, never a counted Array.

The append takes a retained lease of `slot_target` value: the Map (accepted) or
the counted Array that is live in the same frame (refused by the V4 flow).
"""
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from published_lifecycle_v4_local_array_write_test import FRAME, block, failed, invoke
from published_lifecycle_v4_test_support import compile_driver, env, release_driver, run

OUTER, MAP, HOLDER, LEASE, RESULT = 2, 5, 9, 10, 13


def program(slot_target):
    child = MAP if slot_target == 'map' else OUTER
    sites = iter(range(100))

    def call(number, rows, kind, normal, fault, **fields):
        return invoke(number, rows, dict(fields, kind=kind, site=next(sites)), normal, fault)

    def release(number, value, target, normal, fault):
        return call(number, [], 'counted_box_release', normal, fault,
                    builtin_target=target, end=[], nullable=False, value=value)

    def slots(number, rows, kind, normal, fault, **fields):
        return call(number, rows, kind, normal, fault, array=fields.pop('array'),
                    builtin_target=fields.pop('target'), nullable=False, **fields)

    def result(dst, of):
        return {'op': 'invoke_normal_result', 'invoke_block': of, 'dst': dst}

    blocks = [
        call(0, [{'op': 'fault_frame_enter', 'dst': FRAME, 'mode': 'root_owned'}],
             'array_new', 2, 1, placement='direct_counted'),
        failed(1),
        slots(2, [result(OUTER, 0)], 'array_owned_claim', 3, 4, array=OUTER, target='array'),
        call(3, [], 'map_new', 5, 4, placement='direct_counted'),
        release(4, OUTER, 'array', 1, 1),
        call(5, [result(MAP, 3)], 'array_new', 6, 7),
        slots(6, [result(HOLDER, 5)], 'array_owned_claim', 8, 10, array=HOLDER, target='map'),
        release(7, MAP, 'map', 4, 4),
        call(8, [{'op': 'copy', 'dst': LEASE, 'src': child}], 'counted_box_retain', 11, 12,
             builtin_target=slot_target, nullable=False, value=LEASE),
        block(10, [{'op': 'array_residence_release', 'value': HOLDER}],
              {'op': 'jump', 'target': 7, 'args': None}, (7,)),
        slots(11, [], 'array_owned_append', 13, 14, array=HOLDER, target='map', value=LEASE),
        slots(12, [], 'array_owned_end', 7, 7, array=HOLDER, target='map'),
        slots(13, [], 'array_owned_end', 15, 7, array=HOLDER, target='map'),
        release(14, LEASE, slot_target, 12, 12),
        release(15, MAP, 'map', 17, 4),
        release(17, OUTER, 'array', 19, 1),
        block(19, [{'op': 'const_i64', 'dst': RESULT, 'value': 0}],
              {'op': 'return', 'value': RESULT}),
    ]
    function = {'name': 'main', 'role': 'root_i64', 'entry': 0, 'params': [],
                'receiver': None, 'receiver_object': None, 'blocks': blocks}
    return {'schema': 'hako.published-lifecycle-physical-program.v2', 'fault_abi_version': 1,
            'storage_profile': 1, 'layouts': [], 'process_result_site': 100,
            'functions': [function]}


def main():
    runtime = env(NYASH_DISABLE_PLUGINS='1')
    with TemporaryDirectory(prefix='hako owned array map slot ') as directory:
        work = Path(directory)
        ffi = os.environ.get('HAKO_AOT_FFI_LIB')
        driver = release_driver(work, Path(ffi).resolve().parent) if ffi else compile_driver(work)
        for target, accepted in (('map', True), ('array', False)):
            source, obj = work / (target + '.json'), work / (target + '.o')
            source.write_text(json.dumps(program(target)))
            result = run([driver, source, obj], env=runtime)
            if accepted:
                assert result.returncode == 0 and obj.is_file(), result
            else:
                assert result.returncode == 1 and not obj.exists(), result
                assert '[published-lifecycle-v4/unsupported-cohort]' in result.stderr, result
            print(target, 'child', 'accepted PASS' if accepted else 'refused PASS')


if __name__ == '__main__':
    main()
