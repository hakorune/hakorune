//! SSA verification for normal break/exit shapes and a manual Stage-B probe.

use crate::ast::ASTNode;
use crate::mir::{MirCompiler, MirPrinter, MirVerifier};
use crate::parser::NyashParser;

/// Verify the two corpus shapes for break values and an early loop exit.
#[test]
fn mir_loopssa_breakfinder_min_verifies() {
    use crate::mir::NormalCompileRequestV1;
    use crate::runner::modes::common_util::normal_callable::{
        materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1,
    };

    for (name, text) in [
        (
            "loop_prep_distinct_break_values.hako",
            include_str!("../../apps/tests/loop_prep_distinct_break_values.hako"),
        ),
        (
            "phase29bq_selfhost_blocker_breakfinder_parse_int_min.hako",
            include_str!(
                "../../apps/tests/phase29bq_selfhost_blocker_breakfinder_parse_int_min.hako"
            ),
        ),
    ] {
        let outcome = materialize_normal_callable_program_v1(text, Default::default())
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let NormalCallableMaterializationOutcomeV1::SourceBacked(source) = outcome else {
            panic!("{name}: expected normal callable source");
        };
        let result = MirCompiler::with_options(true)
            .compile_normal(NormalCompileRequestV1::for_mir_mode_callable_source(
                source,
                None,
                Default::default(),
            ))
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert_eq!(
            result
                .verification_result
                .map_err(|errors| { errors.iter().map(ToString::to_string).collect::<Vec<_>>() }),
            Ok(()),
            "{name}"
        );
    }
}

/// Debug-only: compiler_stageb.hako 全体を MIR 化して BreakFinder/LoopSSA SSA を観測する
///
/// - 現時点では既知の SSA 問題があるため #[ignore] 付き。
/// - NYASH_BREAKFINDER_SSA_TRACE=1 で実行すると、UndefinedValue が出たときに
///   verification.rs 側の dev フックが詳細な bb/inst/命令をダンプしてくれる。
#[test]
#[ignore]
fn mir_compiler_stageb_breakfinder_ssa_debug() {
    let _env = hakorune_runtime::test_support::ScopedTestConfig::apply(&[
        ("NYASH_FEATURES", Some("stage3")),
        ("NYASH_PARSER_ALLOW_SEMICOLON", Some("1")),
    ]);
    std::env::set_var("NYASH_BREAKFINDER_SSA_TRACE", "1");

    // compiler_stageb.hako 全文をそのまま読み込んで MIR 化する
    let src = include_str!("../../lang/src/compiler/entry/compiler_stageb.hako");
    let ast: ASTNode = NyashParser::parse_from_string(src).expect("parse compiler_stageb.hako ok");

    let mut mc = MirCompiler::with_options(false);
    let cr = mc.compile(ast).expect("compile compiler_stageb.hako ok");

    // 必要に応じて StageBBodyExtractorBox.build_body_src/2 だけの MIR をダンプする。
    if std::env::var("NYASH_MIR_TEST_DUMP").ok().as_deref() == Some("1") {
        if let Some(func) = cr
            .module
            .functions
            .get("StageBBodyExtractorBox.build_body_src/2")
        {
            let dump = MirPrinter::new().print_function(func);
            eprintln!(
                "----- MIR DUMP: StageBBodyExtractorBox.build_body_src/2 -----\n{}",
                dump
            );
        }
    }

    let mut verifier = MirVerifier::new();
    if let Err(errors) = verifier.verify_module(&cr.module) {
        for e in &errors {
            eprintln!("[rust-mir-verify] {}", e);
        }
        panic!("MIR verification failed for compiler_stageb.hako (debug)");
    }
}
