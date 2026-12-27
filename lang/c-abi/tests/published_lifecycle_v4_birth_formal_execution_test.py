#!/usr/bin/env python3
"""Execute the Birth-formal JSON emitted by the original-source Rust test.

A lent value forwarded into `new` owes no guard. An unannotated formal takes
the pair as it is and the i64 field store refuses a non-Integer (103, with the
actual tag). A declared `x: i64` formal is checked at the call edge (302).
"""
from pathlib import Path
import subprocess
import sys
import tempfile
from published_lifecycle_v4_test_support import TESTS, ARCHIVE, env, checked, release_driver

ENV = env()
ENV.pop('V4_PROBE_FAULT_AT', None)
ENV['V4_PROBE_MODE'] = 'normal'
DIRECTORY = Path(sys.argv[1])

# label: (exit status, fault reason, detail0, detail1)
CASES = {
    'unguarded-int': (1, None),
    'unguarded-bool': (70, (103, 1, 2)),
    'used-int': (1, None),
    'used-bool': (70, (103, 1, 2)),
    'unused-int': (0, None),
    'unused-bool': (70, (103, 1, 2)),
    'pre-guard-int': (1, None),
    'bypass-int': (1, None),
    'declared-int': (1, None),
    'declared-bool': (70, (302, 0, 0)),
}


with tempfile.TemporaryDirectory(prefix='hako birth formal ') as directory:
    work = Path(directory)
    obj, exe = work / 'source.o', work / 'source'
    driver = release_driver(work)
    wraps = ['fault.frame_init', 'fault.frame_dispose', 'fault.report_final',
             'object.checked_field_set', 'object.checked_residence_set', 'object.home_release_plain_i64',
             'object.reclaim_unpublished']
    for label, (status, fault) in CASES.items():
        checked([driver, DIRECTORY / ('hako-issued-birth-formal-' + label + '.json'), obj], env=ENV)
        assert not list(work.glob('source.o.*')), 'temporary artifact leak'
        checked(['cc', obj, TESTS / 'published_lifecycle_v4_runtime_probe.c', ARCHIVE,
                 *['-Wl,--wrap=nyash.' + name + '_v1' for name in wraps],
                 '-lpthread', '-ldl', '-lm', '-o', exe])
        run = subprocess.run([str(exe)], env=ENV, capture_output=True, text=True)
        assert run.returncode == status, (label, run.returncode, run.stdout, run.stderr)
        faults = [line.split() for line in run.stdout.splitlines() if line.startswith('FAULT ')]
        if fault is None:
            assert not faults, (label, run.stdout)
        else:
            assert len(faults) == 1, (label, run.stdout)
            assert (int(faults[0][1]), int(faults[0][3]), int(faults[0][4])) == fault, (label, run.stdout)
        print(label, 'executes')
    print(len(CASES), 'Birth formal inputs execute')
