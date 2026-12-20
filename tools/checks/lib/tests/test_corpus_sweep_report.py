import copy
import json
import sys
import tempfile
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import corpus_sweep as sweep
from lib.corpus_sweep_report import (
    base_result_problems, import_snapshot, reuse_comparison, stage_differences, write_report,
)


class BaseReuseTests(unittest.TestCase):
    def identity(self, root):
        return dict(root=str(root), execution_environment='env', stage_plan={'dump': True}, workers=12,
                    settings={'NYASH_DISABLE_PLUGINS': '1'}, tool_environment={'PATH': 'path'},
                    comparison_tools={'corpus_sweep.py': 'same'}, fixture_directories={'case': str(root/'case')},
                    artifact_roles=dict.fromkeys(
                        ('compiler', 'kernel', 'lifecycle', 'ffi', 'llvm', 'tool:cc', 'tool:ld'), 'same'),
                    import_identity=import_snapshot([root/'import', root/'higher-priority.hako'], sweep.sha),
                    rows=[dict(path=str(root/'input.hako'), sha256='input', fixture_cwd='case')],
                    base_reuse_blockers=[])

    def test_match_and_fail_closed_with_named_differences(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/'import').mkdir()
            dependency = root/'import/helper.hako'
            dependency.write_text('first')
            before = self.identity(root)
            self.assertTrue(reuse_comparison(before, copy.deepcopy(before))['eligible'])
            self.assertFalse(reuse_comparison({}, before)['eligible'])

            dependency.write_text('second')
            (root/'higher-priority.hako').write_text('new')
            after = self.identity(root)
            after['artifact_roles'].update(compiler='new', ffi='new', llvm='new', **{'tool:ld': 'new'})
            after['settings']['NYASH_DISABLE_PLUGINS'] = '0'
            after['rows'][0].update(fixture_cwd='elsewhere', sha256='changed')
            after['stage_plan']['dump'] = False
            after['execution_environment'] = 'different'
            after['workers'] = 8
            verdict = reuse_comparison(before, after)
            self.assertFalse(verdict['eligible'])
            reasons = '\n'.join(verdict['reasons'])
            for name in ('helper.hako', 'higher-priority.hako', 'compiler', 'ffi', 'llvm', 'tool:ld',
                         'fixture_cwd', 'sha256', 'stage_plan', 'execution_environment', 'workers',
                         'NYASH_DISABLE_PLUGINS'):
                self.assertIn(name, reasons)

    def test_missing_stage_artifact_or_run_disqualifies_a_completed_base(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            receipt = self.identity(root)
            log = root/'stdout'
            log.touch()
            obs = dict(exit=0, stdout=str(log), stderr=str(log))
            row = dict(receipt['rows'][0], dump=obs, public_json=obs, physical_program=obs,
                       executable_mir=obs)
            (root/'results.json').write_text(json.dumps([row]))
            self.assertEqual(base_result_problems(root, receipt), [
                'baseline evidence missing: input.hako: public_json',
                'baseline evidence missing: input.hako: physical_program',
                'baseline evidence missing: input.hako: run',
            ])

    def test_import_scope_rejects_symbolic_links(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/'link').symlink_to(root)
            with self.assertRaisesRegex(ValueError, 'symlink'):
                import_snapshot([root], sweep.sha)


class CorpusReportTests(unittest.TestCase):
    def test_public_source_relocation_preserves_other_differences_and_raw_hashes(self):
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp)
            base = output / 'base'
            candidate = output / 'candidate'
            for root in (base, candidate):
                root.mkdir()
            stream = output / 'stream'
            stream.touch()
            observation = dict(exit=0, timeout=False, stdout=str(stream), stderr=str(stream))

            def row(root, side, source, literal):
                artifact = output / f'{side}.json'
                artifact.write_text(json.dumps({'functions': [{
                    'metadata': {'canonical_transport_v1': {'source_file': source}},
                    'literal': literal,
                }]}))
                return dict(path=str(root/'input.hako'), sha256='same',
                            public_json=observation | {'artifact': str(artifact)})

            snapshot = lambda entry, root: sweep.report_snapshot(entry, root, exe_bytes=False)
            public_document = lambda entry, root: sweep.public_json(entry, root, distinguish_paths=True)
            for old_root, new_root, before, after, literal, changed in (
                (base, candidate, base/'src.hako', candidate/'src.hako', 'same', 0),
                (base, candidate, base/'src.hako', candidate/'another.hako', 'same', 1),
                (base, candidate, base/'src.hako', '<checkout>/src.hako', 'same', 1),
                (base, candidate, output/'base-neighbor/src.hako', output/'candidate-neighbor/src.hako', 'same', 1),
                (base, candidate, base/'../outside.hako', candidate/'outside.hako', 'same', 1),
                (base, candidate, base/'src.hako', candidate/'src.hako', str(candidate/'literal'), 1),
                (base, candidate, base/'src.hako', candidate/'src.hako', (True, 1), 1),
                (base, base, base/'src.hako', '<checkout>/src.hako', 'same', 1),
            ):
                with self.subTest(before=before, after=after, literal=literal):
                    old_literal, new_literal = literal if isinstance(literal, tuple) else ('same', literal)
                    old = row(old_root, 'before', str(before), old_literal)
                    new = row(new_root, 'after', str(after), new_literal)
                    summary, _ = write_report(
                        output, {'root': str(old_root)}, {'root': str(new_root)}, [old], [new],
                        snapshot, public_document=public_document,
                    )
                    self.assertEqual(summary['changed_inputs'], changed)
                    self.assertEqual(summary['matches']['public_json_both'], 1)
                    self.assertEqual(summary['matches']['public_json_matching_bytes'], 0)
                    result = json.loads((output/'comparison.json').read_text())['rows'][0]
                    self.assertNotEqual(result['before']['public_json']['artifact_sha256'],
                                        result['after']['public_json']['artifact_sha256'])

    def test_change_classes(self):
        accepted = {'outcome': 'success'}
        refusal = {'outcome': 'refusal', 'refusals': ('type/x',), 'anchors': ('line 1',), 'diagnostic': []}
        for old, new, category in [
            (accepted, refusal, 'success->refusal'),
            (refusal, accepted, 'refusal->success'),
            (refusal, refusal | {'anchors': ('line 2',)}, 'refusal moved'),
            (refusal, refusal | {'diagnostic': ['extra detail']}, 'diagnostic text only'),
        ]:
            self.assertEqual(stage_differences(old, new)[0], category)

    def test_output_counts_inputs_and_stages_and_checks_artifact_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rows = []
            for side, ret in (('base', 0), ('candidate', 1)):
                out, err, artifact = (root/f'{side}.{ext}' for ext in ('out', 'err', 'json'))
                out.write_text('')
                err.write_text('[type/test] rejected' if ret else '')
                artifact.write_text('{"x":1}' if ret else '{"x": 1}')
                obs = dict(exit=ret, timeout=False, stdout=str(out), stderr=str(err))
                rows.append(dict(path=str(root/'case.hako'), sha256='same', dump=obs,
                                 public_json=obs | {'artifact': str(artifact)},
                                 physical_program=obs | {'artifact': str(artifact)},
                                 executable_mir=obs | {'emitted': not ret, 'exe_sha256': side}))
            identity = {'root': str(root)}
            summary, reuse = write_report(
                root, identity, identity, rows[:1], rows[1:],
                lambda row, cwd: sweep.report_snapshot(row, cwd, exe_bytes=False))
            self.assertFalse(reuse['eligible'])
            self.assertEqual(summary['changed_inputs'], 1)
            self.assertEqual(summary['inputs_by_kind']['success->refusal'], 1)
            self.assertEqual(summary['stages_by_kind']['success->refusal'], 4)
            self.assertEqual(summary['matches']['public_json_matching_bytes'], 0)
            self.assertEqual(summary['matches']['physical_program_matching_bytes'], 0)
            receipt = json.loads((root/'comparison.json').read_text())
            self.assertEqual(receipt['rows'][0]['after']['dump']['first_refusal'], 'type/test')
            self.assertNotIn('exe_sha256', receipt['rows'][0]['before']['executable_mir'])
            self.assertEqual(len((root/'comparison.tsv').read_text().splitlines()), 2)
