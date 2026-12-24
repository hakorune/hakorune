
#[test]
fn sparse_window_preserves_original_program_ordinal() {
    let source = PreparedNormalDefaultProgramRootV1::seal(ASTNode::Program {
        statements: vec![
            ASTNode::Literal {
                value: LiteralValue::Integer(0),
                span: Span::unknown(),
            },
            ASTNode::FunctionDeclaration {
                name: "helper".to_owned(),
                params: Vec::new(),
                param_decls: Vec::new(),
                return_type_name: None,
                body: Vec::new(),
                uses: Vec::new(),
                contracts: Vec::new(),
                is_static: true,
                is_override: false,
                attrs: Default::default(),
                span: Span::unknown(),
            },
            ASTNode::Literal {
                value: LiteralValue::Integer(1),
                span: Span::unknown(),
            },
        ],
        span: Span::unknown(),
    })
    .expect("Program source");
    let window = VerifiedScriptRootDemandWindowV1::seal(
        vec![resolved_entry(0), resolved_entry(1), resolved_entry(2)],
        3,
    )
    .expect("window");
    assert_eq!(
        window.entry_at(2).unwrap().site().node().segments()[1],
        SourcePathSegmentV1::ProgramBody(2)
    );
    let _ = source;
}

#[test]
fn task_scope_nested_script_return_is_refused_at_its_site() {
    let program = ASTNode::Program {
        statements: vec![ASTNode::TaskScope {
            body: vec![ASTNode::Return {
                value: Some(Box::new(ASTNode::Literal {
                    value: LiteralValue::Integer(1),
                    span: Span::unknown(),
                })),
                span: Span::unknown(),
            }],
            source_keyword: "co".to_owned(),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    };
    let source = PreparedNormalDefaultProgramRootV1::seal(program).expect("Program source");
    let window = VerifiedScriptRootDemandWindowV1::seal(vec![resolved_entry(0)], 1)
        .expect("TaskScope window");
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).expect("resolver");
    let view = ScriptSyntaxViewV1::from_program(source.source_ast()).expect("Script view");
    // A46 reaches a return nested in a TaskScope and names its own site.
    let outcome = resolver.resolve_script(view, &window);
    let Err(crate::mir::resolved_semantics::ResolveFunctionErrorV1::ScriptInvariant(error)) =
        outcome
    else {
        panic!("nested Script-root return must be refused in Resolve: {outcome:?}")
    };
    let crate::mir::resolved_semantics::ShadowResolveErrorV0::ReturnAtScriptRoot { site } = &error
    else {
        panic!("A46 expected: {error:?}")
    };
    assert_eq!(
        site,
        &crate::mir::resolved_semantics::SourcePathV1::program_body()
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::ProgramBody(0))
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::TaskScopeBody(0))
            .stmt()
    );
    assert!(error
        .table_diagnostic()
        .unwrap()
        .starts_with("[control/return-at-script-root] at "));
}

/// The existing co preflight refuses an early exit inside a function body.
fn refuse_task_scope_early_exit(compiler: &mut MirCompiler) {
    let error = compiler
        .compile_normal(
            NormalCompileRequestV1::for_mir_mode(
                NyashParser::parse_from_string(
                    "static box Main { main() { co { return 1 } return 0 } }",
                )
                .expect("task-scope source"),
                Some("task-scope-return.hako"),
                std::collections::HashMap::new(),
            )
            .expect("normal request"),
        )
        .expect_err("existing task-scope preflight rejects return");
    assert!(error.contains("co/early-exit-unsupported"), "{error}");
}

#[test]
fn task_scope_early_exit_is_refused_by_the_existing_preflight() {
    refuse_task_scope_early_exit(&mut MirCompiler::with_options(false));
}

#[test]
fn compiler_is_reusable_after_a_task_scope_refusal() {
    let mut compiler = MirCompiler::with_options(false);
    refuse_task_scope_early_exit(&mut compiler);
    compiler
        .compile_normal(
            NormalCompileRequestV1::for_mir_mode(
                NyashParser::parse_from_string("static box Main { main() { return 0 } }")
                    .expect("reuse source"),
                Some("task-scope-reuse.hako"),
                std::collections::HashMap::new(),
            )
            .expect("reuse request"),
        )
        .expect("fresh request succeeds");
}
