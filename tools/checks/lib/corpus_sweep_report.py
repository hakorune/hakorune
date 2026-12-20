"""Observation reports and strict base identity checks for corpus_sweep.py."""

from collections import Counter
import csv
import json
import os
from pathlib import Path


def read(path):
    return json.loads(Path(path).read_text())


def result_rows(directory):
    rows = read(directory / 'results.json')
    return rows.values() if isinstance(rows, dict) else rows


def named_rows(rows, root):
    """Use checkout-relative keys, preserving distinct external paths."""
    named = {}
    for row in rows:
        path = Path(row['path'])
        name = str(path.relative_to(root)) if path.is_relative_to(root) else str(path)
        if name in named:
            raise ValueError(f'duplicate receipt input: {name}')
        named[name] = row
    return named


def fixture_directory(root, row):
    cwd = (root / row.get('fixture_cwd', '.')).resolve()
    if not cwd.is_relative_to(root) or not cwd.is_dir():
        raise ValueError(f'invalid corpus fixture directory: {cwd}')
    return cwd


def fixture_directories(root, rows):
    directories, errors = {}, []
    for declared in sorted({row.get('fixture_cwd', '.') for row in rows}):
        try:
            directories[declared] = str(fixture_directory(root, {'fixture_cwd': declared}))
        except ValueError as error:
            errors.append(str(error))
    return directories, errors


def import_snapshot(paths, sha):
    """Fingerprint caller-declared import search trees and individual files."""
    entries = {}

    def collect(path):
        name = str(path)
        if path.is_symlink():
            raise ValueError(f'import identity cannot follow a symlink: {path}')
        if path.is_dir():
            entries[name] = 'directory'
            for child in sorted(path.iterdir()):
                collect(child)
        elif path.is_file():
            entries[name] = sha(path)
        elif not path.exists():
            entries[name] = 'absent'
        else:
            raise ValueError(f'import identity requires ordinary files or directories: {path}')

    roots = sorted({Path(os.path.abspath(path)) for path in paths})
    for root in roots:
        if any(parent.is_symlink() for parent in root.parents):
            raise ValueError(f'import identity cannot follow a symlink: {root}')
        collect(root)
    return dict(roots=list(map(str, roots)), entries=entries)


def reuse_comparison(before, after):
    """Compare the intended base environment, not the policy for reusing an EXE."""
    reasons = []

    def require(field):
        if field not in before or field not in after:
            reasons.append(f'missing {field}')
            return False
        return True

    def differences(label, left, right):
        for name in sorted(left.keys() | right.keys()):
            if name not in left or name not in right:
                reasons.append(f'{label}: missing {name}')
            elif left[name] != right[name]:
                reasons.append(f'{label}: changed {name}')

    for field in ('root', 'execution_environment', 'stage_plan', 'workers'):
        if require(field) and before[field] != after[field]:
            reasons.append(f'changed {field}')
    for field in ('settings', 'tool_environment', 'artifact_roles', 'comparison_tools', 'fixture_directories'):
        if require(field):
            differences(field, before[field], after[field])
    for role in ('compiler', 'kernel', 'lifecycle', 'ffi', 'llvm', 'tool:cc', 'tool:ld'):
        if role not in before.get('artifact_roles', {}) or role not in after.get('artifact_roles', {}):
            reasons.append(f'missing required artifact role: {role}')
    if require('import_identity'):
        if before['import_identity']['roots'] != after['import_identity']['roots']:
            reasons.append('changed import roots')
        differences('imports', before['import_identity']['entries'], after['import_identity']['entries'])
    if require('rows') and 'root' in before and 'root' in after:
        old_rows = named_rows(before['rows'], before['root'])
        new_rows = named_rows(after['rows'], after['root'])
        for name in sorted(old_rows.keys() | new_rows.keys()):
            if name not in old_rows or name not in new_rows:
                reasons.append(f'inputs: missing {name}')
                continue
            differences(f'input {name}', old_rows[name], new_rows[name])
    require('base_reuse_blockers')
    for side, identity in (('base', before), ('requested', after)):
        for reason in identity.get('base_reuse_blockers', []):
            reasons.append(f'{side}: {reason}')
    return {'eligible': not reasons, 'reasons': reasons}


def base_result_problems(receipt, identity):
    if not (receipt / 'results.json').is_file():
        return ['missing completed baseline results']
    return result_problems(identity, named_rows(result_rows(receipt), identity['root']))


def result_problems(identity, results):
    planned = named_rows(identity['rows'], identity['root'])
    problems = []
    for name in sorted(planned.keys() | results.keys()):
        if name not in planned or name not in results:
            problems.append(f'baseline coverage differs: {name}')
            continue
        row = results[name]
        if any(row.get(key) != value for key, value in planned[name].items()):
            problems.append(f'baseline input identity differs: {name}')
        stages = ['dump', 'public_json', 'physical_program', 'executable_mir']
        exe = row.get('executable_mir')
        if exe and exe.get('exit') == 0:
            stages.append('run')
            if len(row.get('additional_runs', [])) != len(row.get('additional_observations', [])):
                problems.append(f'baseline additional runs missing: {name}')
        observations = [(stage, row.get(stage)) for stage in stages]
        observations.extend((f'run:{i}', observation)
                            for i, observation in enumerate(row.get('additional_observations', []), 1))
        for stage, observed in observations:
            required = ('stdout', 'stderr', 'artifact') if (
                observed and (observed.get('artifact') or
                              stage in ('public_json', 'physical_program') and observed.get('exit') == 0)
            ) else ('stdout', 'stderr')
            if not observed or any(not observed.get(key) or not Path(observed[key]).is_file()
                                   for key in required):
                problems.append(f'baseline evidence missing: {name}: {stage}')
        if row.get('exe_skipped'):
            problems.append(f'baseline executable was reused: {name}')
    return problems


def stage_differences(before, after):
    if before is None or after is None:
        return ['availability'] if before != after else []
    changes = [name for name in before.keys() | after.keys() if before.get(name) != after.get(name)]
    if 'exe_sha256' in before and any(row.get('emitted') and not row.get('exe_sha256')
                                      for row in (before, after)):
        changes.append('exe_sha256 unavailable')
    if not changes:
        return []
    old, new = before['outcome'], after['outcome']
    if (old, new) in (('success', 'refusal'), ('refusal', 'success')):
        category = f'{old}->{new}'
    elif old == new == 'refusal' and {'refusals', 'anchors'}.intersection(changes):
        category = 'refusal moved'
    elif changes == ['diagnostic']:
        category = 'diagnostic text only'
    else:
        category = 'observation changed'
    return [category, *sorted(changes)]


def write_report(output, before, after, old_rows, new_rows, snapshot, *, public_document=None):
    """Write full observations and a short table with one row per changed input."""
    left = named_rows(old_rows, before['root'])
    right = named_rows(new_rows, after['root'])
    old_root = Path(before['root'])
    new_root = Path(after['root'])
    categories = ('success->refusal', 'refusal->success', 'refusal moved', 'diagnostic text only')
    counts = Counter(dict.fromkeys(categories, 0))
    stage_counts = counts.copy()
    matches = Counter()
    rows = []
    reuse = reuse_comparison(before, after)
    if reuse['eligible']:
        reuse['reasons'].extend(result_problems(before, left))
        reuse['eligible'] = not reuse['reasons']
    for name in sorted(left.keys() | right.keys()):
        old = snapshot(left[name], old_root) if name in left else None
        new = snapshot(right[name], new_root) if name in right else None
        changes = {}
        if old is None or new is None:
            changes['input'] = ['availability']
        else:
            for key in sorted(old.keys() | new.keys()):
                prior, current = old.get(key), new.get(key)
                if key in ('public_json', 'physical_program'):
                    a = prior and prior.get('artifact_sha256')
                    b = current and current.get('artifact_sha256')
                    if a and b:
                        matches[f'{key}_both'] += 1
                        matches[f'{key}_matching_bytes'] += a == b
                        if (key == 'public_json' and old_root != new_root and a != b and public_document
                                and public_document(left[name][key], old_root)
                                == public_document(right[name][key], new_root)):
                            # Use the document identity for this verdict only.
                            # The recorded hash and byte count remain raw.
                            current = current | {'artifact_sha256': a}
                if key == 'run' and prior is not None and current is not None:
                    matches['runs_both'] += 1
                    matches['runs_identical'] += prior == current
                if key in ('dump', 'public_json', 'physical_program', 'executable_mir'):
                    diff = stage_differences(prior, current)
                else:
                    diff = ['observation changed'] if prior != current else []
                if diff:
                    changes[key] = diff
        categories = {kinds[0] for kinds in changes.values()}
        counts.update(categories)
        stage_counts.update(kinds[0] for kinds in changes.values())
        rows.append(dict(input=name, before=old, after=new, changes=changes))
    summary = dict(inputs=len(rows), changed_inputs=sum(bool(row['changes']) for row in rows),
                   inputs_by_kind=dict(sorted(counts.items())),
                   stages_by_kind=dict(sorted(stage_counts.items())), matches=dict(sorted(matches.items())))
    with (output / 'comparison.json').open('w', encoding='utf-8') as stream:
        json.dump(dict(summary=summary, base_reuse=reuse, rows=rows), stream, ensure_ascii=False)
        stream.write('\n')
    with (output / 'comparison.tsv').open('w', encoding='utf-8', newline='') as stream:
        table = csv.writer(stream, delimiter='\t', lineterminator='\n')
        table.writerow(('input', 'differences'))
        for row in rows:
            if row['changes']:
                table.writerow((row['input'], '; '.join(
                    f'{key}: {kinds[0]}' for key, kinds in sorted(row['changes'].items()))))
    return summary, reuse


def check_base(output, baseline, before, identity, input_errors):
    reuse = reuse_comparison(before, identity)
    reuse['reasons'].extend(input_errors)
    if not (baseline / 'results.json').is_file() or reuse['eligible']:
        reuse['reasons'].extend(base_result_problems(baseline, before))
    reuse['eligible'] = not reuse['reasons']
    with (output / 'base-reuse.json').open('w', encoding='utf-8') as stream:
        json.dump(reuse, stream)
        stream.write('\n')
    print(f"[corpus-report] base reuse: {'eligible' if reuse['eligible'] else 'ineligible'}")
    print_base_reuse(reuse)
    return not reuse['eligible']


def report_receipts(output, baseline, candidate, snapshot, *, public_document):
    identity = read(candidate / 'identity.json')
    summary, reuse = write_report(
        output, read(baseline / 'identity.json'), identity, result_rows(baseline), result_rows(candidate),
        snapshot, public_document=public_document,
    )
    print(f"[corpus-report] {summary['changed_inputs']}/{summary['inputs']} inputs differ; "
          f"base reuse: {'eligible' if reuse['eligible'] else 'ineligible'}")
    print_base_reuse(reuse)



def print_base_reuse(reuse):
    for reason in reuse['reasons']:
        print(f'[corpus-report] {reason}')
