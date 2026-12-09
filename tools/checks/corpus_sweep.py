#!/usr/bin/env python3
"""Compare corpus receipts from standalone MIR, public JSON, and the closed EXE route.

Run with the compiler and runtime environment used for the suite, in a scoped
process. The input plan contains a list of {path, sha256, settings?} rows. Prior
receipts and their artifacts must remain available. See --help for the comparison
and executable reuse inputs.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
from threading import Event, Timer
from time import monotonic

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/mir_map'))
from loop_measurement import artifact_hashes, measurement_configuration, parse_evidence
from loop_mir_text import extract
from support import sha, write

STAGES = ('dump', 'public_json', 'executable_mir')
TOOL_ENV = ('PATH', 'LD_LIBRARY_PATH', 'LD_PRELOAD', 'CC', 'CFLAGS', 'LDFLAGS')
ARTIFACT_VARS = {'HAKO_ROOT', 'NYASH_ROOT', 'NYASH_BIN', 'NYASH_EMIT_EXE_NYRT',
                 'HAKO_LIFECYCLE_NYRT', 'HAKO_AOT_FFI_LIB', 'NYASH_NY_LLVM_COMPILER'}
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


def read(path):
    return json.loads(Path(path).read_text())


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
    labels, anchors = [], []
    for line in '\n'.join(streams(obs, checkout)).splitlines():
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


def public_json(obs, checkout):
    def canonicalize(value):
        if isinstance(value, list):
            return [canonicalize(item) for item in value]
        if isinstance(value, dict):
            return {key: item.replace(str(checkout) + '/', '<checkout>/', 1)
                    if key == 'source_file' and isinstance(item, str) and item.startswith(str(checkout) + '/')
                    else canonicalize(item) for key, item in value.items()}
        return value

    return canonicalize(read(obs['artifact'])) if obs.get('artifact') else None


def execution(row):
    if 'run' not in row:
        return None
    run = row['run']
    return (run['exit'], run['timeout'], *(Path(run[key]).read_bytes() for key in ('stdout', 'stderr')))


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
    return closed_stage(row) if stage == 'executable_mir' else row[stage]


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


def compare(old, new, old_root, approvals):
    transition = approvals.get('observations')
    if transition:
        actual = {'before': observation_digest(old, old_root), 'after': observation_digest(new, ROOT)}
        if actual == transition:
            return
    if old['sha256'] != new['sha256'] or old.get('settings', {}) != new.get('settings', {}):
        yield 'input', 'source or per-input environment changed'
    if execution(old) != execution(new):
        yield 'run', 'stdout, stderr, exit or availability changed'
    for stage in STAGES:
        left, right = stage_record(old, stage), stage_record(new, stage)
        if any(left.get(key) != right.get(key) for key in ('exit', 'timeout', 'kind', 'verified', 'emitted')):
            yield stage, 'status changed'
        if refusal(left, old_root) != refusal(right, ROOT):
            yield stage, 'refusal name or source anchor changed'
        if stage == 'public_json':
            if public_json(left, old_root) != public_json(right, ROOT):
                yield stage, 'public MIR JSON changed'
            continue
        before, after = mir_text(left, old_root), mir_text(right, ROOT)
        if before != after:
            approved = approvals.get(stage, {})
            if (approved.get('before'), approved.get('after')) != (mir_digest(before), mir_digest(after)):
                yield stage, 'MIR changed'


def mir_digest(mir):
    return None if mir is None else hashlib.sha256(mir.encode()).hexdigest()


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


def reuse_policy(args, identity, baseline):
    paths = git('diff', '--name-only', '-z', '--no-renames', args.base_revision, 'HEAD', '--').strip('\0')
    test_only = set(args.test_only)
    changed = set(paths.split('\0')) if paths else set()
    relevant = sorted(path for path in changed - test_only
                      if not path.startswith(FRONTEND_PREFIXES) and path not in NON_EXECUTABLE_PATHS)
    reasons = [f'changed path: {path}' for path in relevant]
    for name, digest in identity['artifact_roles'].items():
        if name != 'compiler' and digest != baseline.get('artifact_roles', {}).get(name):
            reasons.append(f'executable artifact differs: {name}')
    if (comparable_runtime(identity['settings']) != comparable_runtime(baseline.get('settings', {}))
            or identity['tool_environment'] != baseline.get('tool_environment')):
        reasons.append('executable environment differs or lacks a recorded identity')
    if git('status', '--porcelain=v1').strip():
        reasons.append('candidate worktree is dirty')
    return reasons, changed & test_only


def exe_rebuild_reason(old, new, old_root):
    # The closed route differs from standalone MIR on some inputs. Reuse
    # requires a verified historical EXE whose closed MIR also matches both dumps.
    if old is None:
        return 'new input'
    if old['sha256'] != new['sha256'] or old.get('settings', {}) != new.get('settings', {}):
        return 'input or settings changed'
    closed = closed_stage(old)
    if closed['exit'] or not closed.get('emitted') or not closed.get('verified') or not execution(old):
        return 'no verified baseline EXE and run'
    if old['run']['timeout'] or old['run']['exit'] < 0:
        return 'baseline runtime timeout or signal'
    current = mir_text(new['dump'], ROOT)
    if new['dump']['exit'] or current is None or current != mir_text(old['dump'], old_root):
        return 'standalone MIR missing or changed'
    if current != mir_text(closed, old_root):
        return 'standalone and closed MIR differ'
    old_json, new_json = old['public_json'], new['public_json']
    if (old_json['exit'] or new_json['exit'] or not old_json.get('artifact')
            or not new_json.get('artifact') or public_json(old_json, old_root) != public_json(new_json, ROOT)):
        return 'public MIR JSON missing or changed'
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--inputs', type=Path, required=True, help='JSON input plan')
    parser.add_argument('--output', type=Path, required=True, help='new evidence directory')
    parser.add_argument('--baseline', type=Path, required=True, help='prior evidence directory')
    parser.add_argument('--base-root', type=Path, required=True, help='checkout root in prior receipts')
    parser.add_argument('--base-revision', required=True, help='Git revision of the prior binary')
    parser.add_argument('--repeat-of', type=Path, help='also compare against the first candidate sweep')
    parser.add_argument('--approved-mir', type=Path,
                        help='relative path / MIR stage or observations / before and after SHA-256')
    parser.add_argument('--resume-from', type=Path, help='reuse completed inputs of an interrupted matching sweep')
    parser.add_argument('--test-only', action='append', default=[], help='reviewed test-only changed Git path')
    parser.add_argument('--jobs', type=int, default=12)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error('--jobs must be positive')
    binary = Path(os.environ['NYASH_BIN']).resolve()
    work = args.output.resolve()
    work.mkdir(parents=True, exist_ok=False)
    settings = work / 'environment.json'
    write(settings, {key: val for key, val in os.environ.items() if key.startswith(('HAKO_', 'NYASH_'))})
    env, runtime, artifacts = measurement_configuration(binary, settings, work)
    hashes = artifact_hashes(artifacts)
    rows = read(args.inputs)
    baseline = {relocated(row['path'], args.base_root): row for row in read(args.baseline / 'results.json')}
    repeated = {row['path']: row for row in read(args.repeat_of / 'results.json')} if args.repeat_of else {}
    approvals = read(args.approved_mir) if args.approved_mir else {}
    inventory = {row['path']: row for row in rows}
    if not inventory or len(inventory) != len(rows):
        raise ValueError('empty or duplicate candidate inputs')
    for row in rows:
        if Path(row['path']).resolve() != Path(row['path']) or sha(row['path']) != row['sha256']:
            raise ValueError(f"invalid or modified input: {row['path']}")
        if row['path'] not in baseline and not row.get('new_expected'):
            raise ValueError(f"missing baseline and explicit expectation: {row['path']}")
        if args.repeat_of and row['path'] not in repeated:
            raise ValueError(f"missing first-pass baseline: {row['path']}")

    identity = dict(revision=git('rev-parse', 'HEAD').strip(), base_revision=args.base_revision,
                    root=str(ROOT), baseline=str(args.baseline.resolve()), rows=rows, workers=args.jobs,
                    artifacts=hashes, artifact_roles={name: hashes[str(path)] for name, path in artifacts.items()},
                    settings={key: val for key, val in env.items() if key.startswith(('HAKO_', 'NYASH_'))},
                    tool_environment={key: env[key] for key in TOOL_ENV if key in env})
    reasons, ignored = reuse_policy(args, identity, read(args.baseline / 'identity.json'))
    identity.update(exe_rebuild_reasons=reasons, reviewed_test_only_paths=sorted(ignored))
    if args.resume_from:
        resume = read(args.resume_from / 'identity.json')
        keys = ('root', 'baseline', 'base_revision', 'artifacts', 'settings', 'tool_environment', 'rows')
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
        differences = list(compare(old, result, args.base_root, approvals.get(relative, {}))) if old else []
        differences += list(verify_expected(result, row.get('new_expected', {})))
        if 'additional_observations' in result:
            differences += list(verify_additional_runs(row['additional_runs'], result['additional_observations']))
        if repeated:
            differences += [('repeat:' + stage, detail)
                            for stage, detail in compare(repeated[path], result, ROOT, {})]
        return result, differences

    def measure_stages(row, directory):
        path = row['path']
        directory.mkdir(parents=True)
        row_env = env | row.get('settings', {})
        cwd = (ROOT / row.get('fixture_cwd', '.')).resolve()
        if not cwd.is_relative_to(ROOT) or not cwd.is_dir():
            raise ValueError(f"invalid corpus fixture directory: {cwd}")
        prefix = [binary, '--backend', 'mir', '--verify']
        dump = run_stage([*prefix, '--dump-mir', path], directory, 'dump', row_env, 1200, cwd=cwd)
        dump.update(parse_evidence(dump, 'dump'))
        output = directory / 'public.json'
        public = run_stage([*prefix, '--emit-mir-json', output, path], directory, 'public_json', row_env, 1200, cwd=cwd)
        if output.is_file():
            public['artifact'] = str(output)
        result = row | dict(dump=dump, public_json=public)
        old = baseline.get(path)
        rebuild = 'bundle requires fresh EXEs' if reasons else exe_rebuild_reason(old, result, args.base_root)
        if row.get('additional_runs'):
            rebuild = 'registered additional runs need an executable'
        if rebuild is None:
            closed = closed_stage(old)
            observed_checkout = closed.get('observed_checkout', str(args.base_root))
            result.update(executable_mir=closed | {'observed_checkout': observed_checkout},
                          run=old['run'], exe_skipped='identical MIR')
        else:
            result['exe_rebuilt_because'] = rebuild
            exe = directory / 'program'
            try:
                closed = run_stage([*prefix, '--dump-mir', '--emit-exe', exe, '--emit-exe-nyrt', runtime, path],
                                   directory, 'executable_mir', row_env, 1200, cwd=cwd)
                closed.update(parse_evidence(closed, 'compile'), emitted=exe.is_file())
                if closed['kind'] == 'success' and not closed['emitted']:
                    closed['kind'] = 'internal-verification-error'
                result['executable_mir'] = closed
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
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = [pool.submit(measure, row) for row in sorted(rows, key=previous_seconds, reverse=True)]
        for future in as_completed(futures):
            try:
                measured = future.result()
                if measured is None:
                    continue
                row, differences = measured
                if differences:
                    write(work / 'behavior-stop.json', dict(path=row['path'], differences=differences,
                          before=baseline.get(row['path']), after=row))
                    raise ValueError(f"{row['path']}: {differences}")
                results[row['path']] = row
                if len(results) % 100 == 0:
                    print(f'{work.name}: {len(results)}/{len(rows)}', flush=True)
            except BaseException:
                stop.set()
                for pending in futures:
                    pending.cancel()
                raise
    if len(results) != len(rows) or hashes != artifact_hashes(artifacts):
        raise ValueError('coverage incomplete or compiler/runtime changed during the sweep')
    write(work / 'results.json', [results[row['path']] for row in rows])
    skipped = sum('exe_skipped' in item for item in results.values())
    carried = sum('measured_in' in item for item in results.values())
    write(work / 'summary.json', dict(inputs=len(results), resumed_inputs=carried,
                                     exe_skipped=skipped, exe_attempted=len(results)-skipped,
                                     exe_rebuild_reasons=reasons,
                                     rebuilt_by_reason=dict(Counter(item['exe_rebuilt_because']
                                                                    for item in results.values()
                                                                    if 'exe_rebuilt_because' in item))))
    print(f'{work.name}: {len(results)} complete, {skipped} EXE observations reused', flush=True)


if __name__ == '__main__':
    main()
