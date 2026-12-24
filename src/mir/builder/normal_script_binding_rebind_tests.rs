use crate::ast::{ASTNode, Span};
use crate::mir::builder::PreparedNormalDefaultProgramRootV1;
use crate::mir::resolved_semantics::{
    FunctionSemanticResolverSessionV1, ResolveScriptOutcomeV1, ScriptRootBindingRebindAdmissionV1,
    ScriptRootResolvedDemandV1, ScriptRootRuntimeDispositionV1, ScriptRootSemanticDispositionV1,
    ScriptSyntaxViewV1, SourcePathSegmentV1, SourcePathV1, VerifiedScriptRootDemandEntryV1,
    VerifiedScriptRootDemandWindowV1,
};
use crate::parser::NyashParser;

use crate::mir::test_support::ast::integer;

use crate::mir::test_support::ast::variable;

use crate::mir::test_support::ast::local;

use crate::mir::test_support::ast::grouped_assignment;

fn print(expr: ASTNode) -> ASTNode {
    ASTNode::Print {
        expression: Box::new(expr),
        span: Span::unknown(),
    }
}

fn grouped_rebind_program(rhs: ASTNode, include_print: bool) -> ASTNode {
    let mut statements = vec![local("x", integer(1)), grouped_assignment("x", rhs)];
    if include_print {
        statements.push(print(variable("x")));
    }
    ASTNode::Program {
        statements,
        span: Span::unknown(),
    }
}

fn resolved_entry(index: u32) -> VerifiedScriptRootDemandEntryV1 {
    VerifiedScriptRootDemandEntryV1::new(
        SourcePathV1::program_body()
            .child(SourcePathSegmentV1::ProgramBody(index))
            .stmt(),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::LexicalCore),
        ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
    )
}

fn rebind_entry(index: u32) -> VerifiedScriptRootDemandEntryV1 {
    VerifiedScriptRootDemandEntryV1::new(
        SourcePathV1::program_body()
            .child(SourcePathSegmentV1::ProgramBody(index))
            .stmt(),
        ScriptRootSemanticDispositionV1::Resolved(ScriptRootResolvedDemandV1::BindingRebind(
            ScriptRootBindingRebindAdmissionV1::new(),
        )),
        ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
    )
}

#[test]
fn variable_and_grouped_assignments_seal_complete_rebinds() {
    for (case_name, make_program, window_description, resolver_description) in [
        (
            "variable_target_rebind_is_part_of_the_complete_script_owner",
            (|| {
                NyashParser::parse_from_string("local x = 1\nx = 2\nprint(x)")
                    .expect("binding-rebind source")
            }) as fn() -> ASTNode,
            "binding-rebind demand window",
            "binding-rebind resolve",
        ),
        (
            "grouped_assignment_resolves_as_a_complete_script_rebind",
            || grouped_rebind_program(integer(2), true),
            "grouped binding-rebind demand window",
            "grouped binding-rebind resolve",
        ),
    ] {
        println!("case: {case_name}");
        let program = make_program();
        let source = PreparedNormalDefaultProgramRootV1::seal(program).expect("Program source");
        let window = VerifiedScriptRootDemandWindowV1::seal(
            vec![resolved_entry(0), rebind_entry(1), resolved_entry(2)],
            3,
        )
        .expect(window_description);
        let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
        assert!(matches!(
            FunctionSemanticResolverSessionV1::new(0)
                .expect("resolver")
                .resolve_script(view, &window)
                .expect(resolver_description),
            ResolveScriptOutcomeV1::Complete(_)
        ));
    }
}
