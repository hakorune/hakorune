use nyash_rust::ASTNode;

/// Macro-owned disposition for the one test-harness source transformation.
///
/// `GeneratedTail` is issued only when this invocation appended real rows.
#[derive(Debug)]
pub(super) enum TestHarnessTransformDispositionV1 {
    Unchanged,
    GeneratedTail(ASTNode),
}

/// Observe and perform test-tail generation once without fabricating a changed AST
/// for the unchanged case.
pub(super) fn issue_test_harness_transform_v1(ast: &ASTNode) -> TestHarnessTransformDispositionV1 {
    if !crate::config::env::test_run() {
        return TestHarnessTransformDispositionV1::Unchanged;
    }
    // Test call plan
    #[derive(Clone)]
    struct TestPlan {
        setup: Option<nyash_rust::ASTNode>,
        call: nyash_rust::ASTNode,
    }

    let mut tests: Vec<TestPlan> = Vec::new();

    // Collect Box tests: static and instance (no-arg only for instance)
    if let nyash_rust::ASTNode::Program { statements, .. } = ast {
        for st in statements {
            if let nyash_rust::ASTNode::BoxDeclaration {
                name: box_name,
                methods,
                ..
            } = st
            {
                for entry in methods.iter_selected_declaration_order() {
                    let mname = entry.name();
                    let mnode = entry.declaration();
                    if !mname.starts_with("test_") {
                        continue;
                    }
                    if let nyash_rust::ASTNode::FunctionDeclaration {
                        is_static, params, ..
                    } = mnode
                    {
                        if *is_static {
                            // Static: BoxName.test_*()
                            let mut args: Vec<nyash_rust::ASTNode> = Vec::new();
                            if !params.is_empty() {
                                if hakorune_runtime::config::env::env_flag("NYASH_TEST_ARGS_DEFAULTS")
                                    .unwrap_or(false)
                                {
                                    for _ in params {
                                        args.push(nyash_rust::ASTNode::Literal {
                                            value: nyash_rust::ast::LiteralValue::Integer(0),
                                            span: nyash_rust::ast::Span::unknown(),
                                        });
                                    }
                                } else {
                                    crate::macro_log!("[macro][test][args] missing args for {}.{} (need {}), skipping", box_name, mname, params.len());
                                    continue;
                                }
                            }
                            let call = nyash_rust::ASTNode::MethodCall {
                                object: Box::new(nyash_rust::ASTNode::Variable {
                                    name: box_name.clone(),
                                    span: nyash_rust::ast::Span::unknown(),
                                }),
                                method: mname.to_string(),
                                arguments: args,
                                span: nyash_rust::ast::Span::unknown(),
                            };
                            tests.push(TestPlan { setup: None, call });
                        } else {
                            // Instance: try new BoxName() then .test_*()
                            let inst_var = format!("__t_{}", box_name.to_lowercase());
                            let inst_init = nyash_rust::ASTNode::New {
                                class: box_name.clone(),
                                arguments: vec![],
                                field_initializers: vec![],
                                type_arguments: vec![],
                                span: nyash_rust::ast::Span::unknown(),
                            };
                            let setup = nyash_rust::ASTNode::Local {
                                variables: vec![inst_var.clone()],
                                initial_values: vec![Some(Box::new(inst_init))],
                                declared_type_names: Vec::new(),
                                span: nyash_rust::ast::Span::unknown(),
                            };
                            let mut args: Vec<nyash_rust::ASTNode> = Vec::new();
                            if !params.is_empty() {
                                if hakorune_runtime::config::env::env_flag("NYASH_TEST_ARGS_DEFAULTS")
                                    .unwrap_or(false)
                                {
                                    for _ in params {
                                        args.push(nyash_rust::ASTNode::Literal {
                                            value: nyash_rust::ast::LiteralValue::Integer(0),
                                            span: nyash_rust::ast::Span::unknown(),
                                        });
                                    }
                                } else {
                                    crate::macro_log!("[macro][test][args] missing args for {}.{} (need {}), skipping", box_name, mname, params.len());
                                    continue;
                                }
                            }
                            let call = nyash_rust::ASTNode::MethodCall {
                                object: Box::new(nyash_rust::ASTNode::Variable {
                                    name: inst_var.clone(),
                                    span: nyash_rust::ast::Span::unknown(),
                                }),
                                method: mname.to_string(),
                                arguments: args,
                                span: nyash_rust::ast::Span::unknown(),
                            };
                            tests.push(TestPlan {
                                setup: Some(setup),
                                call,
                            });
                        }
                    }
                }
            }
        }
    }
    if tests.is_empty() {
        return TestHarnessTransformDispositionV1::Unchanged;
    }
    if let nyash_rust::ASTNode::Program { statements, .. } = ast {
        let mut out = statements.clone();
        let mut extra: Vec<nyash_rust::ASTNode> = Vec::new();
        for t in tests {
            if let Some(setup) = t.setup {
                extra.push(setup);
            }
            extra.push(t.call);
        }
        out.extend(extra);
        return TestHarnessTransformDispositionV1::GeneratedTail(nyash_rust::ASTNode::Program {
            statements: out,
            span: nyash_rust::ast::Span::unknown(),
        });
    }
    TestHarnessTransformDispositionV1::Unchanged
}
