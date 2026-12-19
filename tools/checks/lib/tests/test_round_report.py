"""Round reports preserve ruler v2 classification and census receipt details."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "rust_source_topology"))
from round_report import census, formatted_counts, ruler, test_modules as gated_modules


class RoundReportTest(unittest.TestCase):
    def test_ruler_counts_cfg_items_and_ignores_literal_cfg(self):
        source = """
const EXAMPLE: &str = r#"#[cfg(test)] fn fake() {}"#;
#[cfg(test)]
fn example() {}
fn production() {}
"""
        self.assertEqual(formatted_counts(source), (2, 2))

    def test_cfg_module_inherits_test_status_and_ignores_comment(self):
        files = {
            "src/lib.rs": """
// #[cfg(test)] mod production;
#[path = "foo/unit.rs"]
// #[path = "not_a_file.rs"]
#[cfg(test)]
mod custom;
mod production;
""",
            "src/production.rs": "",
            "src/foo/unit.rs": "mod nested;",
            "src/foo/unit/nested.rs": "",
        }
        self.assertEqual(gated_modules(files), {"src/foo/unit.rs", "src/foo/unit/nested.rs"})

    def test_endpoint_totals_include_unchanged_child_when_parent_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            src = root / "src" / "mir"
            src.mkdir(parents=True)

            def git(*args):
                return subprocess.check_output(["git", "-C", root, *args], text=True).strip()

            def commit(message):
                git("add", "src")
                git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-qm", message)
                return git("rev-parse", "HEAD")

            git("init", "-q")
            (src / "mod.rs").write_text("mod proof;\n")
            (src / "proof.rs").write_text("fn proof() {}\n")
            base = commit("base")
            (src / "mod.rs").write_text("#[cfg(test)]\nmod proof;\n")
            first = commit("gate module")
            (src / "proof.rs").write_text("fn proof() {}\nfn second() {}\n")
            candidate = commit("add a test helper")
            report = ruler(root, base, candidate)
            self.assertEqual([row["commit"] for row in report["commits"]], [first, candidate])
            self.assertEqual(report["commits"][0]["files"]["src/mir/proof.rs"]["delta"], [-1, 1])
            for scope in ("src", "src/mir"):
                self.assertEqual(report["totals"][scope], {
                    "before": [2, 0], "after": [0, 4], "delta": [-2, 4], "commit_sum": [-2, 4],
                })

    def test_census_capture_runs_once_per_tree_and_counts_duplicate_details(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            before, after = root / "before", root / "after"
            before.mkdir()
            after.mkdir()
            reader = root / "reader"
            reader.write_text(
                "#!/bin/sh\n"
                'test "$*" = ". --details" || exit 1\n'
                "echo call >> invocations\n"
                "if test -f changed; then\n"
                "    printf 'key\\t2\\tdesc\\n'\n"
                "    printf 'key\\tpos\\nkey\\tpos\\n' >&2\n"
                "else\n"
                "    printf 'key\\t1\\tdesc\\n'\n"
                "    printf 'key\\tpos\\n' >&2\n"
                "fi\n"
            )
            reader.chmod(0o755)
            (after / "changed").touch()
            prefixes = [before / "census", after / "census"]
            captured = census(prefixes, reader, [before, after])
            self.assertEqual(captured, census(prefixes))
            self.assertEqual(captured["counts"]["key"], {"before": 1, "after": 2, "delta": 1})
            self.assertEqual(captured["details"]["key"], {"removed": [], "added": ["pos"]})
            for tree in (before, after):
                self.assertEqual((tree / "invocations").read_text(), "call\n")


if __name__ == "__main__":
    unittest.main()
