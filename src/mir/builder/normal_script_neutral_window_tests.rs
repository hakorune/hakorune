use super::*;

use crate::mir::normal_callable_semantic_package::issue_normal_callable_semantic_package_v1;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ScriptRootResolvedDemandV1, ScriptRootSemanticDispositionV1,
    ScriptTransferredBoundaryV1,
};
use crate::parser::{ParserBuildConfig};

fn package(source: &str, session_id: u32) -> VerifiedNormalCallableSemanticPackageV1 {
    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        source,
        ParserBuildConfig::default(),
    );
    let mut resolver =
        FunctionSemanticResolverSessionV1::new(session_id).expect("resolver session");
    issue_normal_callable_semantic_package_v1(&mut resolver, source).expect("semantic package")
}

#[test]
fn neutral_issuer_co_seals_composite_provider_and_root_call_window() {
    let package = package(
        "static box Helpers { run(value) { return value } }\nprint(Helpers.run(1))",
        152,
    );
    let neutral = PreparedCanonicalScriptNeutralProgramWindowV1::issue(&package)
        .expect("bounded neutral Script window");
    let (admission, remainder) = neutral.split_for_pre_effect();
    let (transfers, _constructor_source_cohort) = remainder.into_parts();

    assert!(transfers.invocation_witness().same_as(
        &package
            .with_normal_program_source_loan(|loan| loan.invocation_witness().clone())
            .expect("source loan")
    ));
    assert!(matches!(
        admission
            .window()
            .entry_at(0)
            .expect("provider entry")
            .semantic(),
        ScriptRootSemanticDispositionV1::Transferred(
            ScriptTransferredBoundaryV1::StaticCallableCatalogTransfer
        )
    ));
    assert!(matches!(
        admission
            .window()
            .entry_at(1)
            .expect("call entry")
            .semantic(),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::LexicalCore)
    ));
}

#[test]
fn neutral_issuer_keeps_non_composite_source_explicitly_complete() {
    let package = package("42", 153);
    let neutral = PreparedCanonicalScriptNeutralProgramWindowV1::issue(&package)
        .expect("ordinary Script window remains complete");
    let (admission, _remainder) = neutral.split_for_pre_effect();

    assert!(matches!(
        admission
            .window()
            .entry_at(0)
            .expect("ordinary entry")
            .semantic(),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::LexicalCore)
    ));
    assert!(admission.window().entries().iter().all(|entry| !matches!(
        entry.semantic(),
        ScriptRootSemanticDispositionV1::Deferred(_)
    )));
}

#[test]
fn parser_scan_loop_box_catalog_transfer() {
    let package = package(
        include_str!(concat!(
            "../../../lang/src/compiler/parser/scan/",
            "parser_scan_loop_box.hako"
        )),
        154,
    );
    let neutral = PreparedCanonicalScriptNeutralProgramWindowV1::issue(&package)
        .expect("cataloged static box belongs to the source window");
    let (admission, _remainder) = neutral.split_for_pre_effect();

    assert_eq!(admission.window().entries().len(), 2);
    assert!(matches!(
        admission
            .window()
            .entry_at(0)
            .expect("using entry")
            .semantic(),
        ScriptRootSemanticDispositionV1::Transparent(_)
    ));
    assert!(matches!(
        admission
            .window()
            .entry_at(1)
            .expect("cataloged box entry")
            .semantic(),
        ScriptRootSemanticDispositionV1::Transferred(
            ScriptTransferredBoundaryV1::StaticCallableCatalogTransfer
        )
    ));
    assert!(admission.window().entries().iter().all(|entry| !matches!(
        entry.semantic(),
        ScriptRootSemanticDispositionV1::Deferred(_)
    )));

    let method_count = package
        .declaration_catalog()
        .declarations()
        .filter(|(key, _)| {
            key.namespace() == crate::mir::builder::SameModuleCallableNamespaceV1::StaticBoxMethod
                && key.owner() == "ParserScanLoopBox"
        })
        .count();
    assert_eq!(
        method_count, 4,
        "all cataloged method rows stay source-owned"
    );
}

fn semantic_at(source: &str, session_id: u32, index: usize) -> ScriptRootSemanticDispositionV1 {
    let package = package(source, session_id);
    let neutral = PreparedCanonicalScriptNeutralProgramWindowV1::issue(&package)
        .expect("neutral source window");
    neutral.window().entry_at(index).expect("window entry").semantic()
}

#[test]
fn neutral_window_issues_index_write_if_control_and_binding_rebind_receipts() {
    let source = "local xs = [1]\nxs[0] = 2\nif true { }\nlocal x = 0\nx = 1";
    assert!(matches!(
        semantic_at(source, 160, 1),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::IndexWrite(_))
    ));
    assert!(matches!(
        semantic_at(source, 161, 2),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::IfControl(_))
    ));
    assert!(matches!(
        semantic_at(source, 162, 4),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::BindingRebind(_))
    ));
}

#[test]
fn neutral_window_does_not_rebind_a_field_assignment_target() {
    let field = semantic_at(
        "box Point { field: i64 = 0 }\nlocal point = new Point()\npoint.field = 1",
        164,
        2,
    );
    assert!(!matches!(
        field,
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::BindingRebind(_))
    ));
}
