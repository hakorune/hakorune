//! Source-backed readable-Map lane: the checked scalar `get` terminal.
//!
//! `main` owns one `%{...}` literal and returns `m.get("k")`. The probe wraps
//! `nyash.map.checked_get_i64_v1` and `checked_end_v1` to prove the read
//! passes the exact UTF-8 key, writes the i64 out-slot only on Normal, and
//! leaves the owned storage live until `checked_end` — on the Fault path too.
//! The trailing bookkeeping counts show the read itself allocates no key or
//! outcome storage: every count comes from the literal install alone.
use super::*;
use crate::mir::{emit_lifecycle_physical_abi_json, MirCompiler, NormalCompileRequestV1};
use std::path::Path;
use std::process::Command;

#[test]
#[ignore = "requires selected C FFI, LLVM18 and lifecycle runtime"]
fn issued_map_read_source_exe_probe_observes_get_contract_and_end() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        use crate::runner::modes::common_util::normal_callable::{
            materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1,
        };
        // (source, exit, expected READ tail). The out-slot stays -1 when the
        // kernel records Fault — it writes only on Normal. A missing key is
        // Fault 114 and a present non-i64 payload is Fault 104.
        let cases: [(&str, Option<&str>, i32, &str, &str); 18] = [
            (
                "local m = %{\"k\" => 7} return m.get(\"k\")",
                None,
                7,
                "7 1 1 1 1 1 1 READ k 1 7 0 1 2 1\n",
                "",
            ),
            (
                "local m = %{} return m.get(\"k\")",
                None,
                70,
                "70 1 1 0 0 0 0 READ k 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            (
                "local m = %{\"k\" => true} return m.get(\"k\")",
                None,
                70,
                "70 1 1 1 1 1 1 READ k 1 -1 1 1 2 1\n",
                "REPORT 104 ",
            ),
            // An argument-free `new MapBox()` is the same empty Map home as
            // `%{}`: a missing key Faults 114 and the one Map still Ends once.
            (
                "local m = new MapBox() return m.get(\"k\")",
                None,
                70,
                "70 1 1 0 0 0 0 READ k 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            (
                "local m = new MapBox() return 7",
                None,
                7,
                "7 1 1 0 0 0 0 READ  0 0 0 0 1 1\n",
                "",
            ),
            // A literal-key i64 `set` on the named local is one more entry of
            // the same Map row: one Map still Ends once, replacement included.
            (
                "local m = new MapBox() m.set(\"k\", 5) return m.get(\"k\")",
                None,
                5,
                "5 1 1 1 1 1 1 READ k 1 5 0 1 2 1\n",
                "",
            ),
            (
                "local m = new MapBox() m.set(\"k\", 5) m.set(\"k\", 7) return m.get(\"k\")",
                None,
                7,
                "7 1 1 2 2 2 2 READ k 1 7 0 1 2 1\n",
                "",
            ),
            (
                "local m = new MapBox() m.set(\"k\", 5) return m.get(\"x\")",
                None,
                70,
                "70 1 1 1 1 1 1 READ x 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            (
                "local m = new MapBox() m.set(\"k\", 5) return m.get(\"k\")",
                Some("prepare-fault"),
                70,
                "70 1 1 1 1 0 0 READ  0 0 0 0 1 1\n",
                "REPORT 100 ",
            ),
            // The i64 result is the checked read's contract, not what the Map was
            // written with: a present Text payload Faults 104 and the Map Ends once.
            (
                "local m = %{\"k\" => \"x\"} return m.get(\"k\")",
                None,
                70,
                "70 1 1 1 1 1 1 READ k 1 -1 1 1 2 1\n",
                "REPORT 104 ",
            ),
            // `set` install Fault: the attempt consumed its key, no entry was
            // installed, and the one Map still Ends once.
            (
                "local m = new MapBox() m.set(\"k\", 5) return m.get(\"k\")",
                Some("value-install-fault"),
                70,
                "70 1 1 1 1 1 1 READ  0 0 0 0 1 1\n",
                "REPORT ",
            ),
            (
                "local m = new MapBox() m.set(\"a\", 4) m.set(\"b\", 3) return m.get(\"a\")",
                Some("value-install-fault"),
                70,
                "70 1 1 1 1 1 1 READ  0 0 0 0 1 1\n",
                "REPORT ",
            ),
            // The same checked get as a comparison input of a condition is the
            // same shared Core operation: one Map End on Normal and on Fault.
            (
                "local m = new MapBox() m.set(\"k\", 5) if m.get(\"k\") == 5 { return 1 } return 0",
                None,
                1,
                "1 1 1 1 1 1 1 READ k 1 5 0 1 2 1\n",
                "",
            ),
            (
                "local m = new MapBox() m.set(\"k\", 5) if m.get(\"x\") == 5 { return 1 } return 0",
                None,
                70,
                "70 1 1 1 1 1 1 READ x 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            (
                "local m = %{} if m.get(\"k\") == 5 { return 1 } return 0",
                None,
                70,
                "70 1 1 0 0 0 0 READ k 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            // A checked get inside an expression is a shared Core operation: the
            // same single Map end on Normal and on a missing-key Fault.
            (
                "local m = new MapBox() m.set(\"a\", 4) local v = m.get(\"a\") + 1 return v",
                None,
                5,
                "5 1 1 1 1 1 1 READ a 1 4 0 1 2 1\n",
                "",
            ),
            (
                "local m = new MapBox() m.set(\"a\", 4) local v = m.get(\"k\") + 1 return v",
                None,
                70,
                "70 1 1 1 1 1 1 READ k 1 -1 1 1 2 1\n",
                "REPORT 114 ",
            ),
            (
                "local m = new MapBox() m.set(\"a\", 4) m.set(\"b\", 3) return m.get(\"a\") + m.get(\"b\")",
                None,
                7,
                "7 1 1 2 2 2 2 READ b 1 3 0 2 3 1\n",
                "",
            ),
        ];
        for (case, (body, mode, expected_exit, expected_tail, expected_report)) in
            cases.iter().enumerate()
        {
            let source = format!("static box Main {{ main() {{ {body} }} }}");
            let NormalCallableMaterializationOutcomeV1::SourceBacked(source) =
                materialize_normal_callable_program_v1(
                    source,
                    crate::parser::ParserBuildConfig::default(),
                )
                .unwrap()
            else {
                panic!("source-backed request");
            };
            let request = NormalCompileRequestV1::for_mir_mode_callable_source(
                source,
                None,
                std::collections::HashMap::new(),
            );
            let dir = std::env::temp_dir().join(format!(
                "hako-map-read-source-{}-{case}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            MirCompiler::with_options(true)
                .compile_normal_with_published(
                    request,
                    |view, verification| -> Result<(), String> {
                        assert!(verification.is_ok(), "{verification:?}");
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let json = emit_lifecycle_physical_abi_json(&input)?;
                        let reads = body.matches(".get(").count();
                        assert_eq!(
                            json.matches("\"kind\":\"map_checked_get\"").count(),
                            reads,
                            "{json}"
                        );
                        let runtime = Path::new("target/lifecycle-kernel/release");
                        let session = LifecycleRuntimeSessionV1::select(
                            runtime.join("libnyash_lifecycle_kernel.a"),
                        )?;
                        let object = dir.join("map-read.o");
                        compile_published_view_object(
                            view,
                            object.to_str().unwrap(),
                            Some(&session),
                            &crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test(),
                        )
                        .map_err(|error| format!("object: {error}"))?;
                        assert_map_read_probe_with_mode(
                            &object,
                            session.runtime_archive(),
                            &dir,
                            *mode,
                            *expected_exit,
                            expected_tail,
                            expected_report,
                        )
                    },
                )
                .unwrap_or_else(|e| panic!("case {case}: {e}"));
            std::fs::remove_dir_all(dir).unwrap();
        }
    });
}

/// Caller-side `%{...}` argument handoff: `main` builds the literal, hands
/// the storage pointer across the sealed edge, and keeps the End — the
/// borrowed callee only reads. The READ/END sequence must place the
/// callee's get before the caller's End on Normal and Fault alike.
#[test]
#[ignore = "requires selected C FFI, LLVM18 and lifecycle runtime"]
fn issued_map_argument_source_exe_probe_observes_borrowed_read_and_caller_end() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        use crate::runner::modes::common_util::normal_callable::{
            materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1,
        };
        const CALLEE: &str =
            "static box Helpers { read_k(m: MapBox): i64 { return m.get(\"k\") } }";
        // (body, mode arg, exit, expected tail). The caller's construction
        // bookkeeping matches the root-owned lane: one literal install,
        // the read itself allocates nothing. `prepare-fault` stops the
        // literal mid-construction; the End still runs on the caller's
        // Fault chain and the callee never sees the storage.
        let cases: [(&str, Option<&str>, i32, &str); 3] = [
            (
                "return read_k(%{\"k\" => 7})",
                None,
                7,
                "7 1 1 1 1 1 1 READ k 1 7 0 1 2 1\n",
            ),
            (
                "return read_k(%{\"k\" => true})",
                None,
                70,
                "70 1 1 1 1 1 1 READ k 1 -1 1 1 2 1\n",
            ),
            (
                "return read_k(%{\"k\" => 7})",
                Some("prepare-fault"),
                70,
                "70 1 1 1 1 0 0 READ  0 0 0 0 1 1\n",
            ),
        ];
        for (case, (body, mode, expected_exit, expected_tail)) in cases.iter().enumerate() {
            let source = format!("{CALLEE} static box Main {{ main() {{ {body} }} }}");
            let NormalCallableMaterializationOutcomeV1::SourceBacked(source) =
                materialize_normal_callable_program_v1(
                    source,
                    crate::parser::ParserBuildConfig::default(),
                )
                .unwrap()
            else {
                panic!("source-backed request");
            };
            let request = NormalCompileRequestV1::for_mir_mode_callable_source(
                source,
                None,
                std::collections::HashMap::new(),
            );
            let dir = std::env::temp_dir()
                .join(format!("hako-map-arg-source-{}-{case}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            MirCompiler::with_options(true)
                .compile_normal_with_published(
                    request,
                    |view, verification| -> Result<(), String> {
                        assert!(verification.is_ok(), "{verification:?}");
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let json = emit_lifecycle_physical_abi_json(&input)?;
                        assert_eq!(
                            json.matches("\"kind\":\"map_checked_get\"").count(),
                            1,
                            "{json}"
                        );
                        assert!(json.contains("\"kind\":\"map\""), "{json}");
                        let runtime = Path::new("target/lifecycle-kernel/release");
                        let session = LifecycleRuntimeSessionV1::select(
                            runtime.join("libnyash_lifecycle_kernel.a"),
                        )?;
                        let object = dir.join("map-arg.o");
                        compile_published_view_object(
                            view,
                            object.to_str().unwrap(),
                            Some(&session),
                            &crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test(),
                        )
                        .map_err(|error| format!("object: {error}"))?;
                        assert_map_read_probe_with_mode(
                            &object,
                            session.runtime_archive(),
                            &dir,
                            *mode,
                            *expected_exit,
                            expected_tail,
                            if mode.is_some() {
                                "REPORT 100 "
                            } else {
                                "REPORT 104 "
                            },
                        )
                    },
                )
                .unwrap_or_else(|e| panic!("case {case}: {e}"));
            std::fs::remove_dir_all(dir).unwrap();
        }
    });
}

fn assert_map_read_probe(
    object: &Path,
    archive: &Path,
    dir: &Path,
    expected_exit: i32,
    expected_tail: &str,
    expected_report: &str,
) -> Result<(), String> {
    assert_map_read_probe_with_mode(
        object,
        archive,
        dir,
        None,
        expected_exit,
        expected_tail,
        expected_report,
    )
}

fn assert_map_read_probe_with_mode(
    object: &Path,
    archive: &Path,
    dir: &Path,
    mode: Option<&str>,
    expected_exit: i32,
    expected_tail: &str,
    expected_report: &str,
) -> Result<(), String> {
    let exe = dir.join("fault-probe-map-read");
    let mut command = Command::new("cc");
    command
        .arg("-Wl,--wrap=main")
        .arg("-DHAKO_MAP_SOURCE_PROBE")
        .arg("-DHAKO_MAP_READ_PROBE")
        .arg("lang/c-abi/tests/published_map_fault_probe.c")
        .arg(object)
        .arg(archive)
        .arg("-Wl,--wrap=nyash.map.checked_get_i64_v1");
    for name in [
        "storage_init",
        "storage_dispose",
        "key_init",
        "key_dispose",
        "outcome_init",
        "outcome_dispose",
        "checked_new",
        "key_prepare_utf8",
        "checked_install_indexed",
        "outcome_end",
        "checked_end",
        "checked_install_borrowed_array",
        "checked_install_empty_array",
        "checked_install_indexed_end",
        "checked_install_value",
        "checked_array_length",
        "checked_array_index_map",
        "checked_get_text",
    ] {
        command.arg(format!("-Wl,--wrap=nyash.map.{name}_v1"));
    }
    for name in [
        "object.home_release_plain_i64",
        "object.checked_dynamic_replace",
        "object.field_outcome_end",
        "fault.report_final",
        "fault.frame_dispose",
    ] {
        command.arg(format!("-Wl,--wrap=nyash.{name}_v1"));
    }
    let linked = command
        .args(["-lpthread", "-ldl", "-lm", "-o"])
        .arg(&exe)
        .output()
        .map_err(|e| e.to_string())?;
    assert!(
        linked.status.success(),
        "{}",
        String::from_utf8_lossy(&linked.stderr)
    );
    let mut run = Command::new(&exe);
    if let Some(mode) = mode {
        run.arg(mode);
    }
    let result = run
        .env("NYASH_NYRT_SILENT_RESULT", "1")
        .env("HAKO_NYRT_PLUGIN_HOST", "off")
        .output()
        .map_err(|e| e.to_string())?;
    assert_eq!(result.status.code(), Some(expected_exit), "{result:?}");
    let stdout = String::from_utf8_lossy(&result.stdout);
    if expected_exit == 70 {
        assert!(stdout.contains(expected_report), "{stdout}");
    }
    assert!(stdout.ends_with(expected_tail), "{stdout}");
    Ok(())
}
