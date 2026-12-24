//! The call position never picks a different input road: a value-position call
//! finishes the same original static input cohort as its declaration asks.
use super::*;
use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_fixture;

const CALLEE: &str = "static box Q { m(x) { local y = x return 2 } }";

fn package_of(
    body: &str,
) -> crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1 {
    issue_fixture(&format!(
        "{CALLEE} static box Main {{ main() {{ {body} return 0 }} }}"
    ))
}

#[test]
fn a_value_position_call_closes_the_original_static_input() {
    for body in [
        "print(Q.m(1))",
        "local a = 1 print(Q.m(a))",
        "print(Q.m(true))",
        "print(Q.m(null) + 1)",
    ] {
        let package = package_of(body);
        let ledger = &package.ordinary_new_claim_ledger;
        let source = ledger.ingress_for_test();
        let mut calls = 0;
        for row in source.source_incoming.entry_rows_v1() {
            let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) =
                &row.source
            else {
                panic!("static call: {body}");
            };
            assert!(ledger.is_static_expression_input_owner_v1(source, row.callee), "{body}");
            assert!(
                ledger
                    .checked_completed_static_expression_input_v1(original)
                    .unwrap()
                    .is_some(),
                "{body}"
            );
            calls += 1;
        }
        assert_eq!(calls, 1, "{body}");
    }
}

#[test]
fn a_literal_sibling_of_a_text_call_keeps_the_same_input_in_a_local() {
    package_of(r#"local a = Q.m(1) local b = Q.m("a")"#);
}

#[test]
fn a_truth_test_of_a_formal_reads_the_tagged_value_at_both_positions() {
    use crate::mir::compiler::{MirCompiler, NormalCompileRequestV1};
    use crate::mir::{instruction::InvokeOperation, MirInstruction};
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for body in [r#"print(Q.m("a"))"#, r#"local r = Q.m("a") print(r)"#, "print(Q.m(null))"] {
        let source = format!(
            "static box Q {{ m(x) {{ if x {{ return 1 }} return 2 }} }}
             static box Main {{ main() {{ {body} return 0 }} }}"
        );
        let source = crate::mir::test_support::callable_source(
            &source, crate::parser::ParserBuildConfig::default());
        let request = NormalCompileRequestV1::for_mir_mode_callable_source(
            source, None, Default::default());
        let module = hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false).compile_normal(request)
        })
        .expect(body)
        .module;
        let tests = module.functions.values().flat_map(|function| function.blocks.values())
            .filter(|block| matches!(&block.terminator, Some(MirInstruction::Invoke {
                operation: InvokeOperation::DynamicTruthy { .. }, ..
            })))
            .count();
        assert_eq!(tests, 1, "{body}");
    }
}

#[test]
fn print_reads_a_finite_method_result_through_the_local_and_its_alias() {
    use crate::mir::compiler::{MirCompiler, NormalCompileRequestV1};
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for (value, body) in [("1", "print(r)"), ("null", "print(r)"), ("\"a\"", "local y = r print(y)")] {
        let source = format!(
            "box Q {{ m(x) {{ return x }} }}
             static box Main {{ main() {{ local q = new Q() local r = q.m({value}) {body} return 0 }} }}"
        );
        let source = crate::mir::test_support::callable_source_without_macros_with_config(
            &source, crate::parser::ParserBuildConfig::default());
        let request = NormalCompileRequestV1::for_mir_mode_callable_source(
            source, None, Default::default());
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false).compile_normal(request)
        })
        .expect(body);
    }
}
