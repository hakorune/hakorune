use super::VerifiedScriptSemanticSourceV1;
use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::builder::normal_script_boundary_receipt_pack::ScriptBoundaryReceiptPackV1;
use crate::mir::builder::PreparedNormalDefaultProgramRootV1;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootRuntimeDispositionV1,
    ScriptRootSemanticDispositionV1, ScriptSyntaxViewV1, SourcePathSegmentV1, SourcePathV1,
    VerifiedScriptRootDemandEntryV1, VerifiedScriptRootDemandWindowV1,
};
use crate::mir::{MirCompiler, NormalCompileRequestV1};
use crate::parser::NyashParser;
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
fn literal_program_seals_one_shared_script_owner_and_projection() {
    let ast = NyashParser::parse_from_string("0").expect("literal source");
    let source = PreparedNormalDefaultProgramRootV1::seal(ast).expect("Program source");
    let window = VerifiedScriptRootDemandWindowV1::seal(vec![resolved_entry(0)], 1)
        .expect("total source window");
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).expect("resolver");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    let ResolveScriptOutcomeV1::Complete(owner) = resolver
        .resolve_script(view, &window)
        .expect("Script resolve")
    else {
        panic!("literal Script must Complete");
    };
    let product = VerifiedScriptSemanticSourceV1::seal(&source, owner, &window)
        .expect("Script source product");
    assert_eq!(product.forest().owner_count(), 1);
    assert_eq!(product.runtime_source_indices(), &[0]);
    assert!(product
        .projection()
        .owner_root(source.source_ast(), product.forest().root())
        .is_ok());
}

#[test]
fn context_scope_is_refused_by_the_existing_terminal() {
    let program = NyashParser::parse_from_string("static box Main { main() { context ctx = 1 { } } }")
        .expect("ContextScope source");
    let mut legacy = MirCompiler::with_options(false);
    let legacy_error = legacy
        .compile_with_source(program.clone(), Some("context-scope.hako"))
        .expect_err("legacy ContextScope rejects through its existing terminal");
    let mut normal = MirCompiler::with_options(false);
    let normal_error = normal
        .compile_normal(
            NormalCompileRequestV1::for_mir_mode(
                program,
                Some("context-scope.hako"),
                std::collections::HashMap::new(),
            )
            .expect("normal request"),
        )
        .expect_err("normal ContextScope keeps the existing terminal");
    assert_eq!(normal_error, legacy_error);
    assert!(normal_error.contains("context_scope_lowering_missing"));
    normal
        .compile_normal(
            NormalCompileRequestV1::for_mir_mode(
                NyashParser::parse_from_string("static box Main { main() { return 0 } }")
                    .expect("reuse source"),
                Some("context-scope-reuse.hako"),
                std::collections::HashMap::new(),
            )
            .expect("reuse request"),
        )
        .expect("fresh request succeeds");
}

#[test]
fn instance_transfer_boundary_rejects_static_box_and_non_box_source() {
    use crate::mir::resolved_semantics::ScriptTransferredBoundaryV1;
    let source = NyashParser::parse_from_string("0").unwrap();
    let resolved = VerifiedScriptRootDemandWindowV1::seal(vec![resolved_entry(0)], 1).unwrap();
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).unwrap();
    let ResolveScriptOutcomeV1::Complete(product) = resolver
        .resolve_script(
            ScriptSyntaxViewV1::from_program(&source).unwrap(),
            &resolved,
        )
        .unwrap()
    else {
        panic!("literal source must resolve")
    };
    // Deliberately mismatched transport: an issued product must not make a
    // transferred instance boundary accept static or non-Box source syntax.
    let transferred = VerifiedScriptRootDemandWindowV1::seal(
        vec![VerifiedScriptRootDemandEntryV1::new(
            SourcePathV1::program_body()
                .child(SourcePathSegmentV1::ProgramBody(0))
                .stmt(),
            ScriptRootSemanticDispositionV1::Transferred(
                ScriptTransferredBoundaryV1::InstanceBoxSemanticOwner,
            ),
            ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
        )],
        1,
    )
    .unwrap();
    for text in ["0", "static box ArrayBox { marker() {} }"] {
        let foreign = NyashParser::parse_from_string(text).unwrap();
        let error =
            ScriptBoundaryReceiptPackV1::seal(&foreign, &product, &transferred).unwrap_err();
        assert!(
            error.contains("[mir/script-semantic/window-boundary] source mismatch"),
            "{error}"
        );
    }
}
