use super::*;
use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::builder::raw_invocation_source_transport::{
    RawInvocationRootLineageV1, RawInvocationSourceContextV1, RawInvocationSourceTransportV1,
};
use crate::mir::builder::RawSourceLocatorV1;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootRuntimeDispositionV1,
    ScriptRootSemanticDispositionV1, ScriptSyntaxViewV1, SourcePathSegmentV1, SourcePathV1,
    VerifiedScriptRootDemandEntryV1, VerifiedScriptRootDemandWindowV1,
};

fn resolved_entry(index: u32) -> VerifiedScriptRootDemandEntryV1 {
    VerifiedScriptRootDemandEntryV1::new(
        SourcePathV1::program_body()
            .child(SourcePathSegmentV1::ProgramBody(index))
            .stmt(),
        ScriptRootSemanticDispositionV1::Resolved(
            crate::mir::resolved_semantics::ScriptRootResolvedDemandV1::LexicalCore,
        ),
        ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
    )
}

#[test]
fn scopebox_with_disabled_control_stays_deferred() {
    let program = ASTNode::Program {
        statements: vec![ASTNode::ScopeBox {
            body: vec![ASTNode::If {
                condition: Box::new(ASTNode::Literal {
                    value: LiteralValue::Bool(true),
                    span: Span::unknown(),
                }),
                then_body: Vec::new(),
                else_body: None,
                span: Span::unknown(),
            }],
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    };
    let source = PreparedNormalDefaultProgramRootV1::seal(program).expect("Program source");
    let window = VerifiedScriptRootDemandWindowV1::seal(vec![resolved_entry(0)], 1)
        .expect("ScopeBox window");
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).expect("resolver");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    assert!(matches!(
        resolver
            .resolve_script(view, &window)
            .expect("ScopeBox resolve"),
        ResolveScriptOutcomeV1::Deferred(_),
    ));
}

#[test]
fn nowait_with_disabled_operand_stays_deferred() {
    let program = ASTNode::Program {
        statements: vec![ASTNode::Nowait {
            variable: "pending".to_owned(),
            expression: Box::new(ASTNode::This {
                span: Span::unknown(),
            }),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    };
    let source = PreparedNormalDefaultProgramRootV1::seal(program).expect("Program source");
    let window =
        VerifiedScriptRootDemandWindowV1::seal(vec![resolved_entry(0)], 1).expect("Nowait window");
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).expect("resolver");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    assert!(matches!(
        resolver
            .resolve_script(view, &window)
            .expect("Nowait resolve"),
        ResolveScriptOutcomeV1::Deferred(_),
    ));
}

#[test]
fn script_transport_keeps_explicit_root_and_program_item_receipts() {
    let (_, script) = RawInvocationSourceContextV1::from_transport(
        RawInvocationSourceTransportV1::script_root(Vec::<ASTNode>::new()),
    );
    let RawInvocationSourceContextV1::Located {
        site, body_kind, ..
    } = script
    else {
        panic!("script root must be located");
    };
    assert_eq!(site.segments(), &[SourcePathSegmentV1::ProgramBodyRoot]);
    assert_eq!(
        body_kind,
        Some(crate::mir::resolved_semantics::SourceBodyKindV1::Program)
    );

    let (_, function) =
        RawInvocationSourceContextV1::from_transport(RawInvocationSourceTransportV1::root(
            Vec::<ASTNode>::new(),
            RawInvocationRootLineageV1::Main(RawSourceLocatorV1::for_test(
                0,
                "Main",
                "main",
                "Main.main/0",
                0,
            )),
        ));
    let RawInvocationSourceContextV1::Located { body_kind, .. } = function else {
        panic!("function root must be located");
    };
    assert_eq!(
        body_kind,
        Some(crate::mir::resolved_semantics::SourceBodyKindV1::Function)
    );

    let (_, root) = RawInvocationSourceContextV1::from_transport(
        RawInvocationSourceTransportV1::script_semantic_root(Vec::<ASTNode>::new()),
    );
    let (_, child) = RawInvocationSourceContextV1::from_transport(root.body_statement(
        ASTNode::StaticConstTable {
            name: "TABLE".to_owned(),
            element_type: "u16".to_owned(),
            values: vec![1, 2, 3],
            span: Span::unknown(),
        },
        2,
    ));
    assert_eq!(
        child.site().expect("located Program item").segments(),
        &[
            SourcePathSegmentV1::ProgramBodyRoot,
            SourcePathSegmentV1::ProgramBody(2),
        ]
    );
}
