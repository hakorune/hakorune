use super::*;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootResolvedDemandV1,
    ScriptRootRuntimeDispositionV1, ScriptRootSemanticDispositionV1, ScriptSyntaxViewV1,
    SemanticOwnerForestDraftV1, SourcePathSegmentV1, SourcePathV1, VerifiedScriptRootDemandEntryV1,
    VerifiedScriptRootDemandWindowV1, VerifiedSemanticOwnerProductV1,
};

fn script_forest(ast: &ASTNode) -> VerifiedSemanticOwnerForestV1 {
    let ASTNode::Program { statements, .. } = ast else { panic!("Program") };
    let entries = (0..statements.len())
        .map(|index| {
            VerifiedScriptRootDemandEntryV1::new(
                SourcePathV1::program_body()
                    .child(SourcePathSegmentV1::ProgramBody(index as u32))
                    .stmt(),
                ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::LexicalCore),
                ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
            )
        })
        .collect();
    let window = VerifiedScriptRootDemandWindowV1::seal(entries, statements.len()).unwrap();
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).unwrap();
    let ResolveScriptOutcomeV1::Complete(product) = resolver
        .resolve_script(ScriptSyntaxViewV1::from_program(ast).unwrap(), &window)
        .unwrap()
    else {
        panic!("Complete Script required")
    };
    let mut draft = SemanticOwnerForestDraftV1::new();
    draft
        .insert_product(product.core().owner(), VerifiedSemanticOwnerProductV1::Script(product))
        .unwrap();
    draft.seal().unwrap()
}

/// The Script root reads as an owner input with no callable part, and the
/// declared-function constructor keeps refusing the same root unchanged.
#[test]
fn script_root_input_holds_the_script_core_and_no_callable_part() {
    for text in ["local a = []\n30", "local a = [10, 20]\n30", "30"] {
        let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
        let core = ScriptSemanticSourceCoreV1::seal(&ast, script_forest(&ast), Box::new([])).unwrap();
        let input = core.root_input().unwrap();
        let root = core.forest().root();
        let script = core.forest().semantic_owner(root).and_then(|product| product.as_script()).unwrap();
        assert_eq!(input.owner(), root, "{text}");
        assert!(std::ptr::eq(input.core(), script.core()), "{text}");
        assert!(std::ptr::eq(input.body_shape().unwrap(), script.body_shape()), "{text}");
        assert!(std::ptr::eq(input.source().root(), &ast), "{text}");
        assert!(input.callable_index().is_none() && input.counted_direct_object().is_none(), "{text}");
        assert!(!input.has_plugin_calls() && !input.declares_i64_result_v1(), "{text}");
        let refused = crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1::from_exact_parts_without_callable(
            &ast, core.forest(), core.projection(),
        ).unwrap_err();
        assert!(format!("{refused:?}").contains("verified_forest_root_product_missing"), "{text}");
    }
}
