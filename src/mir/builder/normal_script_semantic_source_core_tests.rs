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

const SCRIPTS: [(&str, u32, bool); 3] = [
    // (Script, statements, has an Array local)
    ("local a = []\n30", 2, true),
    ("local a = [10, 20]\n30", 2, true),
    ("30", 1, false),
];

fn statement(index: u32) -> crate::mir::resolved_semantics::SourceStmtSiteV1 {
    SourcePathV1::program_body().child(SourcePathSegmentV1::ProgramBody(index)).stmt()
}

/// Observation only: the owner completion check reads the Script root as a
/// Program body that falls through its last statement. It carries no root
/// flow; that is the Home walk's.
#[test]
fn script_root_completion_is_a_program_body_fallthrough() {
    for (text, statements, _) in SCRIPTS {
        let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
        let core = ScriptSemanticSourceCoreV1::seal(&ast, script_forest(&ast), Box::new([])).unwrap();
        let completion = crate::mir::resolved_control_flow::verify_function_completion_v1(core.root_input().unwrap())
            .unwrap_or_else(|error| panic!("{text}: {error:?}"));
        assert_eq!(completion.owner(), core.forest().root(), "{text}");
        assert!(completion.explicit_site().is_none(), "{text}");
        assert!(completion.cleanup().root_flow().is_none(), "{text}");
        let exit = format!("{:?}", completion.function_exit_contract());
        assert!(exit.contains("kind: Program") && exit.contains(&format!("body_end: {statements}"))
            && exit.contains("ImplicitFallthrough"), "{text}: {exit}");
    }
}

/// Observation only: the Home walk over the Script root with every
/// callable-only context absent. An Array local asks for its holder source;
/// unanswered, the walk stays unfinished at that statement, which is not "no
/// release". The literal tail value is covered.
#[test]
fn script_root_home_walk_asks_for_the_array_holder_and_stays_unfinished_without_it() {
    for (text, _, has_array) in SCRIPTS {
        let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
        let core = ScriptSemanticSourceCoreV1::seal(&ast, script_forest(&ast), Box::new([])).unwrap();
        let mut holders = Vec::new();
        let observed = crate::mir::resolved_control_flow::verify_function_completion_with_new_homes_and_argument_observations_v1::<String>(
            core.root_input().unwrap(), None, &Default::default(), std::iter::empty(), None, None,
            &mut |_, _| Ok(false), &mut |_| Ok(false), &mut |_| Ok(None), &Default::default(),
            &mut crate::mir::resolved_semantics::home_new_prefix::NoScalarFieldSourceV1,
            &mut |site, request| {
                if let crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1::NamedArrayHolderInitializer(binding) = request {
                    holders.push((site.site().clone(), binding));
                }
                Ok(None)
            },
            &mut |_, _| Ok(false), &mut |_| Ok(None), &mut |_| Ok(None),
        );
        let Ok(Ok((completion, ..))) = observed else { panic!("{text}: {observed:?}") };
        let flow = completion.cleanup().root_flow().unwrap_or_else(|| panic!("{text}: root flow"));
        assert_eq!(holders.len(), usize::from(has_array), "{text}");
        assert!(flow.named_arrays().is_empty(), "{text}");
        if has_array {
            assert!(matches!(
                flow.first_exit_issue(),
                Some(crate::mir::resolved_semantics::home_new_prefix::HomePrefixUnavailableV1::PrefixNotCovered(site, _))
                    if site == statement(0)
            ), "{text}: {:?}", flow.first_exit_issue());
        } else {
            assert!(matches!(flow.implicit_exit(), Some(Ok(row)) if row.homes().is_empty()), "{text}");
        }
    }
}


/// The Script root's completion with each Array local's holder answered from
/// the append-only groups: the Array is acquired once at its initializer and
/// is the one live Home at the body end, the implicit exit that keeps the
/// tail value. An Array-free Script issues nothing and owes nothing.
#[test]
fn script_root_completion_holds_each_array_until_the_body_end() {
    for (text, _, has_array) in SCRIPTS {
        let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
        let core = ScriptSemanticSourceCoreV1::seal(&ast, script_forest(&ast), Box::new([])).unwrap();
        let brands = crate::analysis::brand_program_declaration_catalog::BrandProgramDeclarationCatalogDraftV1::default().seal();
        let completion = core
            .root_completion(&crate::parser::ParserOrdinaryBoxSourceCoverageV1::no_boxes_for_test(), &brands)
            .unwrap_or_else(|error| panic!("{text}: {error}"));
        let flow = completion.cleanup().root_flow().unwrap_or_else(|| panic!("{text}: root flow"));
        assert!(flow.first_exit_issue().is_none(), "{text}: {:?}", flow.first_exit_issue());
        let initializer = SourcePathV1::program_body()
            .child(SourcePathSegmentV1::ProgramBody(0))
            .child(SourcePathSegmentV1::Initializer(0))
            .expr();
        let arrays: Vec<_> = flow.named_arrays().iter().map(|observation| match observation {
            crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Initializer { source, prefix, .. } => {
                assert!(prefix.as_ref().is_ok_and(|prefix| prefix.prior_homes().is_empty()), "{text}");
                (source.construction().site().clone(), source.binding())
            }
            other => panic!("{text}: {other:?}"),
        }).collect();
        let Some(Ok(exit)) = flow.implicit_exit() else { panic!("{text}: implicit exit") };
        let live: Vec<_> = exit.homes().iter().map(|home| home.binding()).collect();
        if has_array {
            assert_eq!(arrays.len(), 1, "{text}");
            assert_eq!(arrays[0].0, initializer, "{text}");
            assert_eq!(live, [arrays[0].1], "{text}");
        } else {
            assert!(arrays.is_empty() && live.is_empty(), "{text}");
        }
    }
}

/// The Home walk takes the Script root with no declaration context. It covers
/// a body to its end exactly when every statement has its evidence.
#[test]
fn script_root_completion_covers_prints_of_immutable_values() {
    for (text, frames, covered) in [
        ("print(true)", 1, true),
        ("print(1 == 1)", 1, true),
        ("local n = null\nprint(n)\nprint(\"v=\" + true)", 2, true),
        ("local n = 1\nprint(n)", 1, true),
        ("local n = null\nprint(\"v=\" + n)", 0, false),
    ] {
        let ast = crate::parser::NyashParser::parse_from_string(text).unwrap();
        let core = ScriptSemanticSourceCoreV1::seal(&ast, script_forest(&ast), Box::new([])).unwrap();
        let brands = crate::analysis::brand_program_declaration_catalog::BrandProgramDeclarationCatalogDraftV1::default().seal();
        let completion = core
            .root_completion(&crate::parser::ParserOrdinaryBoxSourceCoverageV1::no_boxes_for_test(), &brands)
            .unwrap();
        let flow = completion.cleanup().root_flow().unwrap();
        assert_eq!(flow.expression_plans().len(), frames, "{text}");
        assert_eq!(flow.first_exit_issue().is_none(), covered, "{text}");
    }
}
