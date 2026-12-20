#!/usr/bin/env python3
"""Compare corpus receipts from standalone MIR, public JSON, and the closed EXE route.

Run with the compiler environment used for the suite, in a scoped process; the
runtime directory is given with --runtime and reaches the compiler only as
--emit-exe-nyrt. The input plan contains a list of {path, sha256, settings?} rows. Prior
receipts and their artifacts must remain available. See --help for the comparison
and executable reuse inputs.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
import csv
from functools import partial
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
from threading import Event, Timer
from time import monotonic

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/mir_map'))
from comparison_policy import env_fingerprint
from loop_measurement import measurement_configuration, parse_evidence
from loop_mir_text import extract, normalize
from support import RETIRED_RUNTIME_VARS, write
from lib.corpus_sweep_report import (
    check_base, fixture_directories, fixture_directory, import_snapshot, read, report_receipts, result_rows,
)

STAGES = ('dump', 'public_json', 'executable_mir')
TOOL_ENV = ('PATH', 'LD_LIBRARY_PATH', 'LD_PRELOAD', 'CC', 'CFLAGS', 'LDFLAGS')
ARTIFACT_VARS = {'HAKO_ROOT', 'NYASH_ROOT', 'NYASH_BIN', 'HAKO_AOT_FFI_LIB', 'NYASH_NY_LLVM_COMPILER'}
PHYSICAL_ROUTE = re.compile(r'^\[physical-program\] route=([a-z0-9-]+)$', re.MULTILINE)
NATIVE_OVERRIDES = ARTIFACT_VARS | set(TOOL_ENV) | {
    'NYASH_NY_LLVM_OPT_TOOL', 'NYASH_NY_LLVM_LLC_TOOL', 'HAKO_AOT_FUSE_LD',
}
CACHEABLE_ROUTES = {'lifecycle-v4', 'compat-process'}
FREEZE = re.compile(r'\[(?:freeze:contract|plan/freeze(?::[^]]+)?)\]\[([^\]\n]+)\]')
TAG = re.compile(r'\[([a-z][a-z0-9_.-]*/[^\]\n]+)\]')
REASON = re.compile(r'\b(?:cause|issue): ([A-Z][a-zA-Z0-9_]+)\b')
PLAIN_REFUSAL = re.compile(
    r'unsupported (?:terminator|instruction) [A-Za-z0-9_]+|'
    r'MIR source (?:transform|lineage|admission|compatibility origin) error: [^\n]+|'
    r'env method not supported: [A-Za-z0-9_]+|'
    r'failed to compile MIR JSON via selected driver|'
    r'UnsupportedBeforeObject: [^\n]+|typed row was not consumed'
)
ANCHOR = re.compile(
    r'SourceNodeSiteV1\(\[[^\n]*?\]\)'
    r'|FunctionOwnerIdV1 \{ compilation: \d+, slot: \d+ \}'
    r'|(?i:\b(?:at )?line[: ]+\d+(?:[, :]+(?:column[: ]+)?\d+)?)\b'
    r'|[^\s():]+\.hako:\d+(?::\d+)?'
    r'|\b(?:source_)?(?:span|anchor|site)\s*[:=]\s*(?:\d+|(?:Source)?Span\s*\{[^}\n]*\})'
)

# Changes to the rest of the tree may affect emission, linking or the runtime.
# A reviewed, strictly test-only change can be exempted by exact path.
FRONTEND_PREFIXES = ('src/mir/', 'src/parser/', 'src/ast/', 'tools/checks/', 'tools/mir_map/', 'docs/')
NON_EXECUTABLE_PATHS = {'apps/tests/corpus/manifest.json'}


def sha(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def native_tools(env, artifacts):
    tool_names = {
        'cc': env.get('CC') or 'cc',
        'ld': 'ld',
        'mold': 'mold',
        'ld.lld': 'ld.lld',
        'opt-18': 'opt-18',
        'llc-18': 'llc-18',
        'opt': env.get('NYASH_NY_LLVM_OPT_TOOL') or 'opt',
        'llc': env.get('NYASH_NY_LLVM_LLC_TOOL') or 'llc',
    }
    if fuse := env.get('HAKO_AOT_FUSE_LD'):
        if fuse != 'default':
            tool_names['requested-linker'] = f'ld.{fuse}'
    tools = {f'tool:{role}': Path(path).resolve()
             for role, name in tool_names.items()
             if (path := shutil.which(name, path=env.get('PATH')))}
    for index, name in enumerate(re.split(r'[:\s]+', env.get('LD_PRELOAD', '').strip())):
        if name and Path(name).is_file():
            tools[f'preload:{index}'] = Path(name).resolve()
    for role in ('kernel', 'lifecycle'):
        for suffix in ('.so', '.dylib'):
            shim = artifacts[role].with_name('libhako_kernel_shim' + suffix)
            if shim.is_file():
                tools[f'{role}-shim{suffix}'] = shim
    return tools


def git(*args):
    return subprocess.check_output(['git', '-C', ROOT, *args]).decode()


def run_stage(args, directory, stage, env, timeout, *, cwd=ROOT):
    stdout, stderr = (directory / f'{stage}.{suffix}' for suffix in ('out', 'err'))
    start = monotonic()
    timed_out = Event()
    with stdout.open('wb') as out, stderr.open('wb') as err:
        with subprocess.Popen(args, cwd=cwd, env=env, stdout=out, stderr=err,
                              start_new_session=True) as child:
            def expire():
                if child.poll() is None:
                    timed_out.set()
                    try:
                        os.killpg(child.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass

            timer = Timer(timeout, expire)
            timer.start()
            try:
                code = child.wait()
            finally:
                timer.cancel()
                timer.join()
    return dict(exit=code, timeout=timed_out.is_set(), stdout=str(stdout),
                stderr=str(stderr), seconds=monotonic() - start)


def relocated(path, root):
    return str(ROOT / Path(path).relative_to(root)) if Path(path).is_relative_to(root) else path


def streams(obs, checkout):
    checkout = obs.get('observed_checkout', checkout)
    output = []
    for key in ('stdout', 'stderr'):
        file = Path(obs[key])
        text = file.read_text(errors='replace')
        text = text.replace(str(file.parent), '<stage-dir>')
        text = text.replace(str(checkout) + '/', '<checkout>/')
        text = re.sub(r'(nyash_cli_emit_)\d+(\.json\b)', r'\g<1>$PID\g<2>', text)
        output.append(text)
    return output


def mir_text(obs, checkout):
    stream = '\n'.join(streams(obs, checkout))
    return extract(stream) or (stream if obs['exit'] == 0 else None)


def refusal(obs, checkout):
    if not obs['exit']:
        return (), ()
    if obs['timeout']:
        return ('timeout',), ()
    return refusal_text('\n'.join(streams(obs, checkout)))


def refusal_text(text):
    labels, anchors = [], []
    for line in text.splitlines():
        if line.lstrip().startswith(('[WARN]', '[INFO]')):
            continue
        labels.extend(FREEZE.findall(line))
        labels.extend(REASON.findall(line))
        labels.extend(PLAIN_REFUSAL.findall(line))
        for item in TAG.finditer(line):
            if not item[1].startswith(('warn/', 'plugin/')):
                variant = re.match(r'\s+([A-Z][A-Za-z0-9_]+)\b', line[item.end():])
                labels.append(f'{item[1]}/{variant[1]}' if item[1].endswith('/issue') and variant else item[1])
        if re.search(r'Parse error|Parser error', line):
            labels.append('parser-refusal')
        anchors.extend(match.group() for match in ANCHOR.finditer(line))
    return tuple(dict.fromkeys(labels)), tuple(anchors)


def public_json(obs, checkout, *, distinguish_paths=False):
    if not obs.get('artifact'):
        return None
    document = read(obs['artifact'])
    functions = document.get('functions') if isinstance(document, dict) else None
    prefix = str(checkout).rstrip('/') + '/'
    relocated = []
    if isinstance(functions, list):
        for index, function in enumerate(functions):
            metadata = function.get('metadata') if isinstance(function, dict) else None
            contract = metadata.get('canonical_transport_v1') if isinstance(metadata, dict) else None
            if not isinstance(contract, dict):
                continue
            path = contract.get('source_file')
            if isinstance(path, str) and path.startswith(prefix) and '..' not in path.split('/'):
                relative = path.removeprefix(prefix)
                if distinguish_paths:
                    relocated.append((index, relative))
                    contract['source_file'] = None
                else:
                    contract['source_file'] = '<checkout>/' + relative
    if distinguish_paths:
        # Keep relocated paths separate from literal JSON values. Serialize
        # the remaining document so JSON booleans and numbers stay distinct.
        return json.dumps(document, sort_keys=True, separators=(',', ':')), relocated
    return document


def run_bytes(run):
    if run is None:
        return None
    return (run['exit'], run['timeout'], *(Path(run[key]).read_bytes() for key in ('stdout', 'stderr')))


def execution(row):
    return run_bytes(row.get('run'))


def closed_stage(row):
    stage = row['executable_mir']
    if 'emitted' in stage:
        return stage
    # Legacy receipts measured --emit-exe once without and once with dump.
    # Normalize only equivalent legacy stages. Some older EXE-MIR receipts
    # did not record the emitted bit, although the ordinary compile did.
    compile_result = row['compile']
    fields = ('exit', 'timeout', 'kind', 'verified')
    if any(stage.get(key) != compile_result.get(key) for key in fields):
        raise ValueError(f"legacy EXE stage status disagreement: {row['path']}")
    return stage | {'emitted': compile_result['emitted']}


def stage_record(row, stage):
    observed = closed_stage(row) if stage == 'executable_mir' else row[stage]
    if 'kind' not in observed and stage != 'public_json':
        return observed | parse_evidence(observed, 'compile' if stage == 'executable_mir' else stage)
    return observed


def observation_digest(row, checkout):
    observed = {'sha256': row['sha256'], 'settings': row.get('settings', {}), 'stages': {}}
    for stage in STAGES:
        value = stage_record(row, stage)
        signature = {name: value.get(name) for name in ('exit', 'timeout', 'kind', 'verified', 'emitted')}
        signature['refusal'] = refusal(value, checkout)
        signature['value'] = (public_json(value, checkout) if stage == 'public_json'
                              else mir_digest(mir_text(value, checkout)))
        observed['stages'][stage] = signature
    run = execution(row)
    if run is not None:
        observed['run'] = [run[0], run[1], *(hashlib.sha256(value).hexdigest() for value in run[2:])]
    return hashlib.sha256(json.dumps(observed, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def compare(old, new, old_root, approvals, *, exe_bytes=False):
    transition = approvals.get('observations')
    if transition and not exe_bytes:
        actual = {'before': observation_digest(old, old_root), 'after': observation_digest(new, ROOT)}
        if actual == transition:
            return
    if old['sha256'] != new['sha256'] or old.get('settings', {}) != new.get('settings', {}):
        yield 'input', 'source or per-input environment changed'
    if execution(old) != execution(new):
        yield 'run', 'stdout, stderr, exit or availability changed'
    old_runs = list(map(run_bytes, old.get('additional_observations', ())))
    new_runs = list(map(run_bytes, new.get('additional_observations', ())))
    if old_runs != new_runs:
        yield 'additional run', 'stdout, stderr, exit or availability changed'
    for stage in STAGES:
        left, right = stage_record(old, stage), stage_record(new, stage)
        if any(left.get(key) != right.get(key) for key in ('exit', 'timeout', 'kind', 'verified', 'emitted')):
            yield stage, 'status changed'
        if refusal(left, old_root) != refusal(right, ROOT):
            yield stage, 'refusal name or source anchor changed'
        elif left['exit'] and right['exit'] and streams(left, old_root) != streams(right, ROOT):
            yield stage, 'refusal rendered text changed'
        if stage == 'public_json':
            if public_json(left, old_root, distinguish_paths=True) != public_json(right, ROOT, distinguish_paths=True):
                yield stage, 'public MIR JSON changed'
            elif old_root.resolve() == ROOT and left.get('artifact') and right.get('artifact'):
                if sha(left['artifact']) != sha(right['artifact']):
                    yield stage, 'public MIR JSON bytes changed'
            continue
        if stage == 'executable_mir' and exe_bytes and left.get('emitted'):
            if not left.get('exe_sha256') or left['exe_sha256'] != right.get('exe_sha256'):
                yield stage, 'EXE bytes changed or disappeared'
        before, after = mir_text(left, old_root), mir_text(right, ROOT)
        if before != after:
            approved = approvals.get(stage, {})
            if (approved.get('before'), approved.get('after')) != (mir_digest(before), mir_digest(after)):
                yield stage, 'MIR changed'


def mir_digest(mir):
    return None if mir is None else hashlib.sha256(mir.encode()).hexdigest()


def executable_mir_digest(observation, checkout):
    text = extract('\n'.join(streams(observation, checkout)))
    if not text:
        return None
    normalized = normalize(text)
    return mir_digest(json.dumps(normalized, sort_keys=True) if normalized is not None else text)


def verify_expected(row, expected):
    for stage, spec in expected.get('observed_cli', {}).items():
        phase = 'executable_mir' if stage == 'compile' else stage
        observation = stage_record(row, phase)
        labels, _ = refusal(observation, ROOT)
        if observation['exit'] != spec['exit'] or spec['refusal'] not in labels:
            yield phase, 'new input differs from its registered refusal'
    for stage, code in expected.get('stage_exits', {}).items():
        if stage_record(row, stage)['exit'] != code:
            yield stage, 'new input differs from its registered stage exit'
    if 'stderr_sha256' in expected:
        if 'run' not in row or sha(row['run']['stderr']) != expected['stderr_sha256']:
            yield 'run', 'new input differs from its registered stderr'
    if expected.get('expected'):
        run = execution(row)
        spec = expected['expected']
        if run is None or run[1]:
            yield 'run', 'new input has no completed execution'
            return
        exit_code, _, stdout, _ = run
        if 'exit' in spec and exit_code != spec['exit']:
            yield 'run', 'new input differs from its registered exit'
        if spec.get('expect_nonzero') and exit_code <= 0:
            yield 'run', 'new input differs from its registered nonzero exit'
        if 'stdout' in spec and stdout != spec['stdout'].encode():
            yield 'run', 'new input differs from its registered stdout'
        # Closed executables print their return marker after the program's output.
        program_stdout = re.sub(rb'^Result: -?\d+\n\Z', b'', stdout, flags=re.MULTILINE)
        if 'program_stdout' in spec and program_stdout.rstrip(b'\n') != spec['program_stdout'].encode():
            yield 'run', 'new input differs from its registered program stdout'
        lines = program_stdout.splitlines()
        for line in spec.get('stdout_lines', ()):
            if line.encode() not in lines:
                yield 'run', f'new input is missing stdout line {line!r}'
        for prefix in spec.get('stdout_line_prefixes', ()):
            if not any(line.startswith(prefix.encode()) for line in lines):
                yield 'run', f'new input is missing stdout line prefix {prefix!r}'


def measure_additional_runs(exe, cases, directory, env, cwd):
    return [
        run_stage([exe, *case.get('args', [])], directory, f'execution-{index}',
                  env | case.get('settings', {}), 60, cwd=cwd)
        for index, case in enumerate(cases, start=1)
    ]


def verify_additional_runs(cases, observations):
    for index, (case, observed) in enumerate(zip(cases, observations, strict=True), start=1):
        code = observed['exit']
        if (observed['timeout'] or code < 0
                or ('exit' in case and code != case['exit'])
                or (case.get('expect_nonzero') and code == 0)):
            yield f'run:{index}', 'additional run differs from its registered exit'


def comparable_runtime(settings):
    return {key: val for key, val in settings.items() if key not in ARTIFACT_VARS}


def execution_environment(env):
    relocated_vars = {'HAKO_ROOT', 'NYASH_ROOT', 'NYASH_BIN'}
    settings = {key: val for key, val in env.items() if key not in relocated_vars}
    return mir_digest(json.dumps([list(os.uname()), env_fingerprint(settings)]))


def reuse_policy(args, identity, baseline):
    if not args.baseline:
        return ['recording a fresh baseline'], set()
    if args.no_exe_reuse:
        return ['fresh EXEs requested'], set()
    paths = git('diff', '--name-only', '-z', '--no-renames', args.base_revision, 'HEAD', '--').strip('\0')
    test_only = set(args.test_only)
    changed = set(paths.split('\0')) if paths else set()
    relevant = sorted(path for path in changed - test_only
                      if not path.startswith(FRONTEND_PREFIXES) and path not in NON_EXECUTABLE_PATHS)
    reasons = [f'changed path: {path}' for path in relevant]
    current = identity['artifact_roles']
    previous = baseline.get('artifact_roles', {})
    for name in sorted((current.keys() | previous.keys()) - {'compiler'}):
        if current.get(name) != previous.get(name):
            reasons.append(f'executable artifact differs: {name}')
    if (comparable_runtime(identity['settings']) != comparable_runtime(baseline.get('settings', {}))
            or identity['execution_environment'] != baseline.get('execution_environment')):
        reasons.append('executable environment differs or lacks a recorded identity')
    if identity['settings'].get('NYASH_DISABLE_PLUGINS') != '1':
        reasons.append('plugin dependencies are outside the executable fingerprint')
    if 'tool:cc' not in current:
        reasons.append('no resolved native link driver')
    if git('status', '--porcelain=v1').strip():
        reasons.append('candidate worktree is dirty')
    return reasons, changed & test_only


def exe_rebuild_reason(old, new, old_root):
    if old is None:
        return 'new input'
    if (old['sha256'] != new['sha256'] or old.get('settings', {}) != new.get('settings', {})
            or old.get('fixture_cwd', '.') != new.get('fixture_cwd', '.')
            or old.get('additional_runs', []) != new.get('additional_runs', [])):
        return 'input, fixture or settings changed'
    closed = stage_record(old, 'executable_mir')
    if (closed['exit'] or not closed.get('emitted') or not closed.get('verified')
            or not closed.get('exe_sha256') or not execution(old)):
        return 'no verified baseline EXE and run'
    previous_runs = [old['run'], *old.get('additional_observations', [])]
    if len(previous_runs) != 1 + len(new.get('additional_runs', [])):
        return 'baseline additional runs missing'
    if any(run['timeout'] or run['exit'] < 0 for run in previous_runs):
        return 'baseline runtime timeout or signal'
    before, after = old.get('exe_key'), new.get('exe_key')
    if (not isinstance(before, dict) or not isinstance(after, dict)
            or any(not before.get(part) or not after.get(part)
                   for part in ('route', 'mir', 'physical', 'native'))):
        return 'closed-route or physical evidence missing'
    if executable_mir_digest(closed, old_root) != before['mir']:
        return 'baseline closed MIR differs from its physical probe'
    if before['route'] != after['route']:
        return 'physical route changed'
    if before['mir'] != after['mir']:
        return 'closed MIR changed'
    if before['physical'] != after['physical']:
        return 'physical program bytes changed'
    if before['native'] != after['native']:
        return 'executable artifact fingerprint changed'
    return None


def capture_backend_input(prefix, row, directory, env, runtime, cwd, native_key):
    physical = directory / 'physical-program.json'
    observed = run_stage(
        [*prefix, '--dump-mir', '--dump-physical-program', physical,
         '--emit-exe-nyrt', runtime, row['path']],
        directory, 'physical_program', env, 1200, cwd=cwd,
    )
    if observed['exit'] or not physical.is_file():
        return observed, None
    routes = PHYSICAL_ROUTE.findall(Path(observed['stderr']).read_text(errors='replace'))
    if len(routes) != 1:
        return observed, None
    observed.update(artifact=str(physical), route=routes[0], sha256=sha(physical))
    mir = executable_mir_digest(observed, ROOT)
    if not mir or routes[0] not in CACHEABLE_ROUTES:
        return observed, None
    return observed, dict(route=routes[0], mir=mir, physical=observed['sha256'], native=native_key)


def difference_snapshot(row, phase, checkout):
    if row is None:
        return None
    if phase.removeprefix('repeat:') in STAGES:
        stage = phase.removeprefix('repeat:')
        observed = stage_record(row, stage)
        snapshot = {key: observed[key] for key in ('exit', 'timeout', 'emitted', 'exe_sha256')
                    if key in observed}
        if observed['exit']:
            names, anchors = refusal(observed, checkout)
            snapshot.update(refusals=names, anchors=anchors)
        if stage == 'public_json' and observed.get('artifact'):
            snapshot['json_sha256'] = sha(observed['artifact'])
        if stage != 'public_json':
            snapshot['mir_sha256'] = mir_digest(mir_text(observed, checkout))
        return snapshot
    if phase.removeprefix('repeat:') == 'run':
        run = execution(row)
        if run is None:
            return None
        return dict(exit=run[0], timeout=run[1],
                    stdout_sha256=hashlib.sha256(run[2]).hexdigest(),
                    stderr_sha256=hashlib.sha256(run[3]).hexdigest())
    return dict(path=row['path'], sha256=row['sha256'])


def report_snapshot(row, checkout, *, exe_bytes):
    snapshot = {'input': {name: row.get(name) for name in ('sha256', 'settings', 'fixture_cwd', 'additional_runs')}}
    for stage in (*STAGES, 'physical_program'):
        if stage not in row:
            snapshot[stage] = None
            continue
        obs = stage_record(row, stage)
        evidence = parse_evidence(obs, 'compile' if stage == 'executable_mir' else stage)
        text = streams(obs, checkout)
        diagnostic = text if obs['exit'] or obs['timeout'] else None
        names, anchors = refusal_text('\n'.join(text)) if diagnostic else ((), ())
        mir = extract('\n'.join(text)) if stage != 'public_json' else None
        artifact = obs.get('artifact')
        outcome = ('timeout' if obs['timeout'] else 'signal' if obs['exit'] < 0
                   else 'refusal' if obs['exit'] else 'success')
        snapshot[stage] = dict(
            exit=obs['exit'], timeout=obs['timeout'], outcome=outcome,
            kind=obs.get('kind', evidence['kind']), verified=evidence['verified'],
            ownership=evidence['ownership'], first_refusal=next(iter(names), None),
            refusals=names, anchors=anchors, diagnostic=diagnostic,
            emitted=obs.get('emitted', bool(mir) if stage == 'dump' else bool(artifact)),
            mir_sha256=mir_digest(mir), artifact_sha256=sha(artifact) if artifact else None,
            route=obs.get('route'),
        )
        if stage == 'executable_mir' and exe_bytes:
            snapshot[stage]['exe_sha256'] = obs.get('exe_sha256')
    def run_snapshot(run):
        if run is None:
            return None
        return dict(exit=run['exit'], timeout=run['timeout'],
                    stdout_sha256=sha(run['stdout']), stderr_sha256=sha(run['stderr']))
    snapshot['run'] = run_snapshot(row.get('run'))
    snapshot['additional_runs'] = [run_snapshot(run) for run in row.get('additional_observations', [])]
    return snapshot


def base_reuse_blockers(env, rows):
    reasons = []
    if env.get('NYASH_DISABLE_PLUGINS') != '1':
        reasons.append('plugin dependencies were not fingerprinted')
    for row in rows:
        settings = row.get('settings', {})
        if settings.keys() & NATIVE_OVERRIDES or settings.get('NYASH_DISABLE_PLUGINS', '1') != '1':
            reasons.append(f"unresolved per-input native or plugin identity: {row['path']}")
    return reasons



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--inputs', type=Path, help='JSON input plan')
    parser.add_argument('--output', type=Path, required=True, help='new evidence directory')
    parser.add_argument('--runtime', type=Path,
                        help='runtime directory, passed to the compiler only as --emit-exe-nyrt')
    parser.add_argument('--baseline', type=Path, help='prior evidence directory; omit to record fresh evidence')
    parser.add_argument('--base-root', type=Path, help='checkout root in prior receipts')
    parser.add_argument('--base-revision', help='Git revision of the prior binary')
    parser.add_argument('--repeat-of', type=Path, help='also compare against the first candidate sweep')
    parser.add_argument('--approved-mir', type=Path,
                        help='relative path / MIR stage or observations / before and after SHA-256')
    parser.add_argument('--resume-from', type=Path, help='reuse completed inputs of an interrupted matching sweep')
    parser.add_argument('--test-only', action='append', default=[], help='reviewed test-only changed Git path')
    parser.add_argument('--no-exe-reuse', action='store_true', help='measure every executable from scratch')
    parser.add_argument('--compare-exe-bytes', action='store_true',
                        help='require identical raw EXE hashes with a deterministic toolchain')
    parser.add_argument('--keep-going', action='store_true', help='collect the full closeout difference table')
    parser.add_argument('--report', action='store_true', help='also write comparison.json and comparison.tsv with --baseline')
    parser.add_argument('--report-from', type=Path, help='report a completed candidate receipt without running the compiler')
    parser.add_argument('--check-base', action='store_true', help='check whether the saved base matches this live configuration, without measuring')
    parser.add_argument('--import-root', action='append', type=Path, default=[],
                        help='member of the complete import search scope: file, directory or absent path (repeatable)')
    parser.add_argument('--jobs', type=int, default=12)
    args = parser.parse_args()
    if args.report_from:
        if not args.baseline or args.inputs or args.runtime or args.import_root or args.check_base:
            parser.error('--report-from requires --baseline and compares saved receipts only')
        args.output.mkdir(parents=True, exist_ok=False)
        report_receipts(args.output, args.baseline, args.report_from,
                        partial(report_snapshot, exe_bytes=args.compare_exe_bytes),
                        public_document=partial(public_json, distinguish_paths=True))
        return 0
    if not (args.inputs and args.runtime):
        parser.error('live measurement requires --inputs and --runtime')
    if args.jobs < 1:
        parser.error('--jobs must be positive')
    if args.check_base and not args.baseline:
        parser.error('--check-base requires --baseline')
    if not args.check_base and args.baseline and not (args.base_root and args.base_revision):
        parser.error('--baseline requires --base-root and --base-revision')
    if not args.baseline or args.check_base:
        args.base_root = ROOT
    binary = Path(os.environ['NYASH_BIN']).resolve()
    work = args.output.resolve()
    work.mkdir(parents=True, exist_ok=False)
    settings = work / 'environment.json'
    write(settings, {key: val for key, val in os.environ.items()
                     if key.startswith(('HAKO_', 'NYASH_')) and key not in RETIRED_RUNTIME_VARS})
    env, runtime, artifacts = measurement_configuration(binary, settings, work, args.runtime)
    # A transient systemd scope identifier changes on each sweep. Keep it
    # out of the measured programs as well as their environment fingerprint.
    env.pop('INVOCATION_ID', None)
    artifacts.update(native_tools(env, artifacts))
    hashes = {str(path): sha(path) for path in set(artifacts.values())}
    roles = {name: hashes[str(path)] for name, path in artifacts.items()}
    native = {name: digest for name, digest in roles.items() if name != 'compiler'}
    native_key = mir_digest(json.dumps(native, sort_keys=True))
    help_text = subprocess.run([binary, '--help'], cwd=ROOT, env=env, capture_output=True,
                               check=True, timeout=30).stdout
    can_probe = b'--dump-physical-program' in help_text
    rows = read(args.inputs)
    baseline = ({relocated(row['path'], args.base_root): row for row in result_rows(args.baseline)}
                if args.baseline and not args.check_base else {})
    repeated = {row['path']: row for row in result_rows(args.repeat_of)} if args.repeat_of else {}
    approvals = read(args.approved_mir) if args.approved_mir else {}
    inventory = {row['path']: row for row in rows}
    if not inventory or len(inventory) != len(rows):
        raise ValueError('empty or duplicate candidate inputs')
    input_errors = []
    for row in rows:
        if row.get('settings', {}).keys() & set(RETIRED_RUNTIME_VARS):
            raise ValueError(f"runtime directory comes from --runtime, not input settings: {row['path']}")
        source = Path(row['path'])
        if source.resolve() != source or not source.is_file() or sha(source) != row['sha256']:
            error = f"invalid or modified input: {source}"
            if not args.check_base:
                raise ValueError(error)
            input_errors.append(error)
        if args.baseline and not args.check_base and row['path'] not in baseline and not row.get('new_expected'):
            raise ValueError(f"missing baseline and explicit expectation: {row['path']}")
        if args.repeat_of and row['path'] not in repeated:
            raise ValueError(f"missing first-pass baseline: {row['path']}")

    import_identity = import_snapshot(args.import_root, sha) if args.import_root else None
    fixture_cwds, cwd_errors = fixture_directories(ROOT, rows)
    identity = dict(revision=git('rev-parse', 'HEAD').strip(), base_revision=args.base_revision,
                    root=str(ROOT), baseline=str(args.baseline.resolve()) if args.baseline else None,
                    rows=rows, workers=args.jobs, artifacts=hashes, artifact_roles=roles,
                    execution_environment=execution_environment(env),
                    settings={key: val for key, val in env.items() if key.startswith(('HAKO_', 'NYASH_'))},
                    tool_environment={key: env[key] for key in TOOL_ENV if key in env})
    identity.update(stage_plan=dict(compilation=['dump', 'public_json', 'physical_program', 'executable_mir'], run=True,
                                    physical_supported=can_probe, raw_exe_bytes=args.compare_exe_bytes,
                                    fresh_exes=args.no_exe_reuse),
                    fixture_directories=fixture_cwds,
                    base_reuse_blockers=base_reuse_blockers(env, rows) + cwd_errors)
    identity['comparison_tools'] = {
        str(path.relative_to(ROOT)): sha(path) for path in (
            Path(__file__).resolve(), ROOT / 'tools/checks/lib/corpus_sweep_report.py',
            *(ROOT / 'tools/mir_map' / f'{name}.py' for name in
              ('comparison_policy', 'loop_measurement', 'loop_mir_text', 'support')),
        )
    }
    if import_identity is not None:
        identity['import_identity'] = import_identity
    baseline_identity = args.baseline / 'identity.json' if args.baseline else None
    before = read(baseline_identity) if baseline_identity and baseline_identity.is_file() else {}
    if args.check_base:
        return check_base(work, args.baseline, before, identity, input_errors)
    reasons, ignored = reuse_policy(args, identity, before)
    identity.update(exe_rebuild_reasons=reasons, reviewed_test_only_paths=sorted(ignored))
    if args.resume_from:
        resume = read(args.resume_from / 'identity.json')
        keys = ('root', 'baseline', 'base_revision', 'artifacts', 'settings', 'execution_environment', 'rows')
        if import_identity is not None and resume.get('import_identity') != import_identity:
            raise ValueError('interrupted sweep import identity differs')
        for key in keys:
            if resume.get(key) != identity[key]:
                raise ValueError(f'interrupted sweep identity differs: {key}')
        identity['resumed_from'] = str(args.resume_from.resolve())
    write(work / 'identity.json', identity)
    stop = Event()

    def measure(row):
        if stop.is_set():
            return None
        key = hashlib.sha256(row['path'].encode()).hexdigest()
        previous = args.resume_from / 'inputs' / key / 'result.json' if args.resume_from else None
        if previous and previous.is_file():
            result = read(previous)
            if any(result.get(name) != value for name, value in row.items()):
                raise ValueError(f"interrupted sweep input identity differs: {row['path']}")
            result.setdefault('measured_in', str(previous.parent))
            write(work / 'inputs' / key / 'result.json', result)
        else:
            result = measure_stages(row, work / 'inputs' / key)
        path = row['path']
        old = baseline.get(path)
        relative = Path(path).relative_to(ROOT).as_posix() if Path(path).is_relative_to(ROOT) else path
        differences = list(compare(old, result, args.base_root, approvals.get(relative, {}),
                                   exe_bytes=args.compare_exe_bytes)) if old else []
        differences += list(verify_expected(result, row.get('new_expected', {})))
        if 'additional_observations' in result:
            differences += list(verify_additional_runs(row['additional_runs'], result['additional_observations']))
        if repeated:
            differences += [('repeat:' + stage, detail)
                            for stage, detail in compare(repeated[path], result, ROOT, {},
                                                         exe_bytes=args.compare_exe_bytes)]
        return result, differences

    def measure_stages(row, directory):
        path = row['path']
        directory.mkdir(parents=True)
        row_env = env | row.get('settings', {})
        cwd = fixture_directory(ROOT, row)
        # Explicit JSON emission selects a different publication route for
        # source-backed input. Its dump cannot stand in for the standalone run.
        prefix = [binary, '--backend', 'mir', '--verify']
        dump = run_stage([*prefix, '--dump-mir', path], directory, 'dump', row_env, 1200, cwd=cwd)
        dump.update(parse_evidence(dump, 'dump'))
        output = directory / 'public.json'
        public = run_stage([*prefix, '--emit-mir-json', output, path], directory, 'public_json', row_env, 1200, cwd=cwd)
        if output.is_file():
            public['artifact'] = str(output)
        result = row | dict(dump=dump, public_json=public)
        old = baseline.get(path)
        overridden = row.get('settings', {}).keys() & NATIVE_OVERRIDES
        if can_probe and not overridden and row_env.get('NYASH_DISABLE_PLUGINS') == '1':
            observed, key = capture_backend_input(prefix, row, directory, row_env, runtime, cwd, native_key)
            result['physical_program'] = observed
            if key is not None:
                result['exe_key'] = key
        if reasons:
            rebuild = 'bundle requires fresh EXEs'
        elif overridden:
            rebuild = 'per-input native override'
        else:
            rebuild = exe_rebuild_reason(old, result, args.base_root)
        if rebuild is None:
            closed = closed_stage(old)
            observed_checkout = closed.get('observed_checkout', str(args.base_root))
            result.update(executable_mir=closed | {'observed_checkout': observed_checkout},
                          run=old['run'], exe_skipped='identical closed MIR, physical bytes and native fingerprints')
            if old.get('additional_observations'):
                result['additional_observations'] = old['additional_observations']
        else:
            result['exe_rebuilt_because'] = rebuild
            exe = directory / 'program'
            try:
                closed = run_stage([*prefix, '--dump-mir', '--emit-exe', exe, '--emit-exe-nyrt', runtime, path],
                                   directory, 'executable_mir', row_env, 1200, cwd=cwd)
                closed.update(parse_evidence(closed, 'compile'), emitted=exe.is_file())
                if closed['kind'] == 'success' and not closed['emitted']:
                    closed['kind'] = 'internal-verification-error'
                if closed['emitted']:
                    closed['exe_sha256'] = sha(exe)
                result['executable_mir'] = closed
                if 'exe_key' in result and result['exe_key']['mir'] != executable_mir_digest(closed, ROOT):
                    result.pop('exe_key')
                if closed['kind'] == 'success':
                    run = run_stage([exe], directory, 'execution', row_env, 60, cwd=cwd)
                    run['kind'] = 'timeout' if run['timeout'] else 'runtime-signal' if run['exit'] < 0 else 'executed'
                    result['run'] = run
                    if row.get('additional_runs'):
                        result['additional_observations'] = measure_additional_runs(
                            exe, row['additional_runs'], directory, row_env, cwd)
            finally:
                exe.unlink(missing_ok=True)
        write(directory / 'result.json', result)
        return result

    def previous_seconds(row):
        old = baseline.get(row['path'], {})
        return sum(old.get(key, {}).get('seconds', 0) for key in (*STAGES, 'run'))

    results = {}
    differences_path = work / 'differences.tsv'
    all_differences = Counter()
    with differences_path.open('w', newline='') as stream, ThreadPoolExecutor(max_workers=args.jobs) as pool:
        table = csv.writer(stream, delimiter='\t', lineterminator='\n')
        table.writerow(('input', 'stage', 'kind', 'before', 'after', 'details'))
        futures = [pool.submit(measure, row) for row in sorted(rows, key=previous_seconds, reverse=True)]
        for future in as_completed(futures):
            try:
                measured = future.result()
                if measured is None:
                    continue
                row, differences = measured
                if differences:
                    path = row['path']
                    for stage, detail in differences:
                        reference, reference_root = (
                            (repeated.get(path), ROOT) if stage.startswith('repeat:')
                            else (baseline.get(path), args.base_root)
                        )
                        table.writerow((
                            os.path.relpath(path, ROOT), stage, detail,
                            json.dumps(difference_snapshot(reference, stage, reference_root), ensure_ascii=False),
                            json.dumps(difference_snapshot(row, stage, ROOT), ensure_ascii=False),
                            json.dumps({'fixture_cwd': row.get('fixture_cwd', '.')}, ensure_ascii=False),
                        ))
                        all_differences[detail] += 1
                    stream.flush()
                    if not args.keep_going:
                        write(work / 'behavior-stop.json', dict(path=path, differences=differences,
                              before=baseline.get(path), after=row))
                        raise ValueError(f"{path}: {differences}")
                results[row['path']] = row
                if len(results) % 100 == 0:
                    print(f'{work.name}: {len(results)}/{len(rows)}', flush=True)
            except BaseException:
                stop.set()
                for pending in futures:
                    pending.cancel()
                raise
    pinned = {role: path for role, path in artifacts.items() if not role.startswith(('tool:', 'preload:'))
              and '-shim' not in role}
    current_artifacts = pinned | native_tools(env, pinned)
    if len(results) != len(rows) or hashes != {str(p): sha(p) for p in set(current_artifacts.values())}:
        raise ValueError('coverage incomplete or compiler/runtime changed during the sweep')
    if import_identity is not None and (import_snapshot(args.import_root, sha) != import_identity
                                        or fixture_directories(ROOT, rows) != (fixture_cwds, cwd_errors)
                                        or any(sha(row['path']) != row['sha256'] for row in rows)):
        raise ValueError('import scope or input changed during the sweep')
    write(work / 'results.json', [results[row['path']] for row in rows])
    skipped = sum('exe_skipped' in item for item in results.values())
    carried = sum('measured_in' in item for item in results.values())
    write(work / 'summary.json', dict(inputs=len(results), resumed_inputs=carried,
                                     exe_skipped=skipped, exe_attempted=len(results)-skipped,
                                     differences=dict(all_differences),
                                     exe_rebuild_reasons=reasons,
                                     rebuilt_by_reason=dict(Counter(item['exe_rebuilt_because']
                                                                    for item in results.values()
                                                                    if 'exe_rebuilt_because' in item))))
    print(f'{work.name}: {len(results)} complete, {skipped} EXE observations reused', flush=True)
    if args.report and args.baseline:
        report_receipts(work, args.baseline, work, partial(report_snapshot, exe_bytes=args.compare_exe_bytes),
                        public_document=partial(public_json, distinguish_paths=True))
    return bool(all_differences)


if __name__ == '__main__':
    sys.exit(main())
