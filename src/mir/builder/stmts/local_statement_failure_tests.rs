use crate::ast::{ASTNode, FieldDecl, LiteralValue, Span};
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::builder::vars::lexical_scope::LexicalScopeGuard;
use crate::mir::region::function_slot_registry::FunctionSlotRegistry;
use crate::mir::{ConstValue, MirBuilder, MirInstruction};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.to_string(),
        span: Span::unknown(),
    }
}

fn local(
    variables: &[&str],
    initial_values: Vec<Option<Box<ASTNode>>>,
    declared_type_names: Vec<Option<&str>>,
) -> ASTNode {
    ASTNode::Local {
        variables: variables.iter().map(|name| (*name).to_string()).collect(),
        initial_values,
        declared_type_names: declared_type_names
            .into_iter()
            .map(|name| name.map(str::to_string))
            .collect(),
        span: Span::unknown(),
    }
}

fn builder(name: &str, with_record: bool) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder.comp_ctx.current_slot_registry = Some(FunctionSlotRegistry::new());
    if with_record {
        builder.comp_ctx.register_record_decl(
            "Pair".to_string(),
            Vec::new(),
            &[FieldDecl {
                name: "value".to_string(),
                declared_type_name: None,
                is_weak: false,
                default_value: None,
            }],
        );
    }
    builder
}

fn assert_failure_and_reuse(
    failure: ASTNode,
    observed_names: &[&str],
    with_record: bool,
    seed: Option<ASTNode>,
    expected_error: &str,
) {
    let mut builder = builder("local_failure/0", with_record);
    let _scope = LexicalScopeGuard::new(&mut builder);

    with_raw_script_port(|port| {
        if let Some(seed) = seed {
            port.lower_statement(&mut builder, seed).unwrap();
        }
        let bindings_before: Vec<_> = observed_names
            .iter()
            .map(|name| {
                builder
                    .function_state
                    .variable_ctx
                    .variable_map
                    .get(*name)
                    .copied()
            })
            .collect();

        let error = port.lower_statement(&mut builder, failure).unwrap_err();
        assert!(error.contains(expected_error), "{error}");
        for (name, before) in observed_names.iter().zip(bindings_before) {
            assert_eq!(
                builder
                    .function_state
                    .variable_ctx
                    .variable_map
                    .get(*name)
                    .copied(),
                before,
                "{name}"
            );
        }
        assert!(!builder
            .function_state
            .current_function
            .as_ref()
            .unwrap()
            .blocks
            .values()
            .flat_map(|block| &block.instructions)
            .any(|instruction| matches!(
                instruction,
                MirInstruction::Const {
                    value: ConstValue::Integer(91),
                    ..
                }
            )));

        let recovery = local(&["recovered"], vec![Some(Box::new(integer(5)))], vec![None]);
        port.lower_statement(&mut builder, recovery).unwrap();
        assert!(builder.function_state.binding_ctx.contains("recovered"));
    });
}

#[test]
fn preflight_and_child_failures_keep_bindings_and_allow_reuse() {
    let failures = [
        local(
            &["x", "y"],
            vec![Some(Box::new(integer(1))), None],
            vec![None, Some("i64")],
        ),
        local(
            &["x", "y"],
            vec![
                Some(Box::new(variable("missing_left"))),
                Some(Box::new(integer(91))),
            ],
            vec![None, None],
        ),
        local(
            &["x", "y"],
            vec![
                Some(Box::new(integer(7))),
                Some(Box::new(variable("missing_right"))),
            ],
            vec![None, None],
        ),
    ];

    for (failure, expected) in failures.into_iter().zip([
        "[type/local_contract_uninitialized_forbidden]",
        "Undefined variable: missing_left",
        "Undefined variable: missing_right",
    ]) {
        assert_failure_and_reuse(failure, &["x", "y", "recovered"], false, None, expected);
    }
}

#[test]
fn specialized_and_completion_failures_keep_bindings_and_allow_reuse() {
    assert_failure_and_reuse(
        local(
            &["x", "ys"],
            vec![Some(Box::new(integer(1))), Some(Box::new(integer(2)))],
            vec![None, Some("Array<String>")],
        ),
        &["x", "ys", "recovered"],
        false,
        None,
        hakorune_runtime::typed_array_contract_spec::UNSUPPORTED_ELEMENT_TAG,
    );

    assert_failure_and_reuse(
        local(
            &["xs"],
            vec![Some(Box::new(ASTNode::ArrayLiteral {
                elements: vec![variable("missing_array_element")],
                span: Span::unknown(),
            }))],
            vec![Some("Array<u8>")],
        ),
        &["xs", "recovered"],
        false,
        None,
        "Undefined variable: missing_array_element",
    );

    assert_failure_and_reuse(
        local(
            &["pair"],
            vec![Some(Box::new(ASTNode::New {
                class: "Pair".to_string(),
                arguments: Vec::new(),
                type_arguments: Vec::new(),
                field_initializers: Vec::new(),
                span: Span::unknown(),
            }))],
            vec![None],
        ),
        &["pair", "recovered"],
        true,
        None,
        "[type/record_contract_constructor_arity_mismatch]",
    );

    assert_failure_and_reuse(
        local(&["duplicate"], vec![Some(Box::new(integer(2)))], vec![None]),
        &["duplicate", "recovered"],
        false,
        Some(local(
            &["duplicate"],
            vec![Some(Box::new(integer(1)))],
            vec![None],
        )),
        "[freeze:contract][local/redeclare_same_scope]",
    );
}
