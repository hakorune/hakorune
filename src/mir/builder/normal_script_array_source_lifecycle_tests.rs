use super::*;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootBindingRebindAdmissionV1,
    ScriptRootResolvedDemandV1, ScriptRootRuntimeDispositionV1, ScriptSyntaxViewV1, SourcePathV1,
    VerifiedScriptRootDemandEntryV1,
};

fn source(
    text: &str,
    unit: u32,
) -> (VerifiedResolvedScriptV1, VerifiedScriptRootDemandWindowV1) {
    let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
    let crate::ast::ASTNode::Program { statements, .. } = &ast else {
        panic!("Program")
    };
    let entries = statements
        .iter()
        .enumerate()
        .map(|(index, statement)| {
            let demand = if matches!(
                statement,
                crate::ast::ASTNode::Assignment { .. }
                    | crate::ast::ASTNode::CompoundAssignment { .. }
            ) {
                ScriptRootResolvedDemandV1::BindingRebind(ScriptRootBindingRebindAdmissionV1::new())
            } else {
                ScriptRootResolvedDemandV1::LexicalCore
            };
            VerifiedScriptRootDemandEntryV1::new(
                SourcePathV1::program_body()
                    .child(SourcePathSegmentV1::ProgramBody(index as u32))
                    .stmt(),
                ScriptRootSemanticDispositionV1::Resolved(demand),
                ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
            )
        })
        .collect();
    let window = VerifiedScriptRootDemandWindowV1::seal(entries, statements.len()).unwrap();
    let mut resolver = FunctionSemanticResolverSessionV1::new(unit).unwrap();
    let ResolveScriptOutcomeV1::Complete(product) = resolver
        .resolve_script(ScriptSyntaxViewV1::from_program(&ast).unwrap(), &window)
        .unwrap()
    else {
        panic!("Complete Script required: {text}")
    };
    (product, window)
}

fn unavailable(error: String, reason: &str) {
    assert_eq!(
        error,
        format!("[freeze:contract][script-array/source-lifecycle-unavailable] {reason}")
    );
}

const ROOT_TERMINAL_UNISSUED: &str =
    "[freeze:contract][script-array/source-lifecycle-root-terminal-unissued]";

#[test]
fn all_numeric_specs_select_an_available_row_without_a_root_terminal() {
    for spec in ["i8", "i16", "i32", "i64", "u8", "u16", "u32"] {
        let (product, window) = source(&format!("local a: Array<{spec}> = [10, 20]"), 0);
        let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
        let relation = product.expression_source().initializers().next().unwrap();
        assert_eq!(rows.rows.values().collect::<Vec<_>>(), [&None]);
        assert_eq!(rows.refuse_selected().unwrap_err(), ROOT_TERMINAL_UNISSUED);
        assert_eq!(
            rows.refuse_unselected_local(relation).unwrap_err(),
            ROOT_TERMINAL_UNISSUED
        );
    }
}

#[test]
fn no_typed_array_local_is_not_selected() {
    for text in ["local n = 30\nprint(n)", "local x = []", "30"] {
        let (product, window) = source(text, 0);
        let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
        assert!(rows.rows.is_empty(), "{text}");
        rows.refuse_selected().unwrap();
        for relation in product.expression_source().initializers() {
            rows.refuse_unselected_local(relation).unwrap();
        }
    }
}

#[test]
fn aliases_keep_later_typed_rows_available() {
    let (product, window) = source(
        "local n = 30\nlocal a: Array<i64> = []\nlocal alias = a\nlocal b: Array<u8> = [10]\nlocal alias2 = alias\nlocal c: Array<i64> = [20]", 0);
    let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
    assert_eq!(rows.rows.values().collect::<Vec<_>>(), [&None, &None, &None]);
    assert_eq!(rows.refuse_selected().unwrap_err(), ROOT_TERMINAL_UNISSUED);
}

#[test]
fn unknown_or_invalidated_source_names_the_first_unavailable_reason() {
    for (text, reason) in [
        ("local a: Array<i64> = [[10]]", "child-capability"),
        ("local a: Array<i64> = [\"x\"]", "child-capability"),
        ("local a: Array<i64> = [null]", "child-capability"),
        ("local s = \"x\"\nlocal a: Array<i64> = []", "caller-prefix-capability"),
        ("local x = []\nlocal a: Array<i64> = []", "caller-prefix-capability"),
        ("local a: Array<i64> = []\na = []\nlocal b: Array<i64> = []", "caller-prefix-capability"),
        ("local n = 1\nn += 1\nlocal b: Array<i64> = []", "caller-prefix-capability"),
        ("local a: Array<i64> = [[10]]\nlocal b: Array<i64> = []", "child-capability"),
    ] {
        let (product, window) = source(text, 0);
        let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
        let relation = product.expression_source().initializers().last().unwrap();
        unavailable(rows.refuse_selected().unwrap_err(), reason);
        assert!(
            rows.refuse_unselected_local(relation)
                .unwrap_err()
                .contains("source-lifecycle-unavailable"),
            "{text}"
        );
    }
}

#[test]
fn primitive_children_do_not_claim_numeric_write_success() {
    for text in [
        "local a: Array<u8> = [true]",
        "local a: Array<u8> = [1.5]",
        "local a: Array<u8> = [256]",
    ] {
        let (product, window) = source(text, 0);
        let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
        assert_eq!(rows.rows.values().collect::<Vec<_>>(), [&None], "{text}");
        assert_eq!(rows.refuse_selected().unwrap_err(), ROOT_TERMINAL_UNISSUED);
    }
}

#[test]
fn missing_row_and_annotation_drift_keep_their_names() {
    let (product, window) = source("local a: Array<i64> = []", 0);
    let relation = product.expression_source().initializers().next().unwrap();
    assert!(ArraySourceLifecycleRows::default()
        .refuse_unselected_local(relation)
        .unwrap_err()
        .contains("missing-row"));
    let rows = ArraySourceLifecycleRows::issue(&product, &window).unwrap();
    let (other, _) = source("local a = []", 0);
    assert!(rows
        .refuse_unselected_local(other.expression_source().initializers().next().unwrap())
        .unwrap_err()
        .contains("annotation-drift"));
}
