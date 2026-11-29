use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::builder::normal_script_operational_demand_receipt_pack::ScriptOperationalDemandReceiptPackV1;
use crate::mir::builder::PreparedNormalDefaultProgramRootV1;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootMatchControlAdmissionV1,
    ScriptRootResolvedDemandV1, ScriptRootRuntimeDispositionV1, ScriptRootSemanticDispositionV1,
    ScriptSyntaxViewV1, SourcePathSegmentV1, SourcePathV1, VerifiedScriptRootDemandEntryV1,
    VerifiedScriptRootDemandWindowV1,
};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn root_match(
    scrutinee: ASTNode,
    arms: Vec<(LiteralValue, ASTNode)>,
    else_expr: ASTNode,
) -> ASTNode {
    ASTNode::MatchExpr {
        scrutinee: Box::new(scrutinee),
        arms,
        else_expr: Box::new(else_expr),
        span: Span::unknown(),
    }
}

fn root_match_entry() -> VerifiedScriptRootDemandEntryV1 {
    VerifiedScriptRootDemandEntryV1::new(
        SourcePathV1::program_body()
            .child(SourcePathSegmentV1::ProgramBody(0))
            .stmt(),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::MatchControl(
            ScriptRootMatchControlAdmissionV1::new(),
        )),
        ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
    )
}

#[test]
fn root_match_seals_all_child_sites_and_matches_legacy() {
    let program = ASTNode::Program {
        statements: vec![root_match(
            integer(1),
            vec![(LiteralValue::Integer(1), integer(2))],
            integer(3),
        )],
        span: Span::unknown(),
    };
    let source = PreparedNormalDefaultProgramRootV1::seal(program.clone()).expect("Program source");
    let window =
        VerifiedScriptRootDemandWindowV1::seal(vec![root_match_entry()], 1).expect("Match window");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    let ResolveScriptOutcomeV1::Complete(product) = FunctionSemanticResolverSessionV1::new(0)
        .expect("resolver")
        .resolve_script(view, &window)
        .expect("Match resolve")
    else {
        panic!("root Match must complete");
    };
    let root_site = window.entry_at(0).unwrap().site();
    assert!(matches!(
        product.match_control_sites().collect::<Vec<_>>().as_slice(),
        [site] if site.node() == root_site.node()
    ));
    let foreign_window = VerifiedScriptRootDemandWindowV1::seal(
        vec![VerifiedScriptRootDemandEntryV1::new(
            root_site.clone(),
            ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::LexicalCore),
            ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
        )],
        1,
    )
    .expect("non-Match demand window");
    assert_eq!(
        ScriptOperationalDemandReceiptPackV1::seal(&program, &product, &foreign_window)
            .unwrap_err(),
        "[mir/script-semantic/match-window] source mismatch"
    );

    let foreign = ASTNode::Program {
        statements: vec![integer(1)],
        span: Span::unknown(),
    };
    assert_eq!(
        ScriptOperationalDemandReceiptPackV1::seal(&foreign, &product, &window).unwrap_err(),
        "[mir/script-semantic/match-site] expected MatchExpr"
    );
    super::VerifiedScriptSemanticSourceV1::seal(&source, product, &window)
        .expect("Match source seal");
}

#[test]
fn root_match_does_not_activate_nested_match() {
    let program = ASTNode::Program {
        statements: vec![root_match(
            root_match(integer(1), Vec::new(), integer(2)),
            Vec::new(),
            integer(3),
        )],
        span: Span::unknown(),
    };
    let source = PreparedNormalDefaultProgramRootV1::seal(program).expect("Program source");
    let window =
        VerifiedScriptRootDemandWindowV1::seal(vec![root_match_entry()], 1).expect("Match window");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    assert!(matches!(
        FunctionSemanticResolverSessionV1::new(0)
            .expect("resolver")
            .resolve_script(view, &window)
            .expect("nested Match resolution"),
        ResolveScriptOutcomeV1::Deferred(_)
    ));
}
