use crate::ast::{ASTNode, BinaryOperator, LiteralValue, Span};
use crate::mir::region::function_slot_registry::FunctionSlotRegistry;
use crate::mir::{MirBuilder, MirInstruction, MirType, ValueId};
use crate::parser::NyashParser;
use hakorune_mir_builder::BoxCompilationContext;

use crate::mir::builder::builder_build::PreparedRawNewExpressionV1;
use crate::mir::builder::module_compat_policy::CallableMainCompatibilityPolicyV1;
use crate::mir::builder::raw_structured_child_scope::RawStructuredChildScopePortV1;
use crate::mir::builder::recursive_child_lowering::{
    RawBoxMethodChildPortV1, RawLegacyChildLoweringPortV1, RecursiveChildLoweringPortV1,
};
use crate::mir::builder::stmts::block_stmt::{
    build_block_with_port_v1, build_statement_with_port_v1,
};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.into(),
        span: Span::unknown(),
    }
}

fn add(left: ASTNode, right: ASTNode) -> ASTNode {
    ASTNode::BinaryOp {
        operator: BinaryOperator::Add,
        left: Box::new(left),
        right: Box::new(right),
        span: Span::unknown(),
    }
}

fn instructions(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current function")
        .blocks
        .values()
        .flat_map(|block| block.instructions.iter().cloned())
        .collect()
}

fn parsed_box(source: &str) -> ASTNode {
    let ASTNode::Program { mut statements, .. } =
        NyashParser::parse_from_string(source).expect("static Box fixture must parse")
    else {
        panic!("parser must return Program");
    };
    assert_eq!(statements.len(), 1);
    statements.remove(0)
}

fn seeded_static_box_caller() -> MirBuilder {
    let mut builder = MirBuilder::new();
    crate::test_support::with_env_vars(&crate::test_support::METHODIZE_SELECTOR_UNSET, || {
        builder.prepare_module_for_test()
    })
    .expect("module shell");
    builder.root_is_app_mode = Some(false);
    builder.enter_function_for_test("static_box_parent/0".to_string());
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("caller".to_string(), ValueId(41));
    builder
        .function_state
        .type_ctx
        .set_type(ValueId(42), MirType::Integer);
    let mut slots = FunctionSlotRegistry::new();
    slots.ensure_slot("caller", Some(MirType::Integer));
    builder.comp_ctx.current_slot_registry = Some(slots);
    let mut box_context = BoxCompilationContext::new();
    box_context
        .variable_map
        .insert("caller".to_string(), ValueId(43));
    builder.comp_ctx.compilation_context = Some(box_context);
    builder
}

fn assert_static_box_caller_restored(builder: &MirBuilder) {
    assert_eq!(
        builder
            .function_state
            .variable_ctx
            .variable_map
            .get("caller"),
        Some(&ValueId(41))
    );
    assert_eq!(
        builder.function_state.type_ctx.get_type(ValueId(42)),
        Some(&MirType::Integer)
    );
    assert!(builder
        .comp_ctx
        .current_slot_registry
        .as_ref()
        .is_some_and(|slots| slots.iter_slots().find(|slot| slot.name == "caller").is_some()));
    assert_eq!(
        builder
            .comp_ctx
            .compilation_context
            .as_ref()
            .and_then(|context| context.variable_map.get("caller")),
        Some(&ValueId(43))
    );
}

fn nested_main_snapshot(builder: &MirBuilder) -> (usize, usize, usize, usize, usize) {
    let module_functions = builder
        .current_module
        .as_ref()
        .expect("module shell")
        .functions
        .len();
    let user_boxes = builder.comp_ctx.user_defined_boxes.len();
    let instructions = instructions(builder).len();
    let compilation_bindings = builder
        .comp_ctx
        .compilation_context
        .as_ref()
        .map_or(0, |context| context.variable_map.len());
    let slots = builder
        .comp_ctx
        .current_slot_registry
        .as_ref()
        .map_or(0, |registry| registry.iter_slots().count());
    (
        module_functions,
        user_boxes,
        instructions,
        compilation_bindings,
        slots,
    )
}

fn assert_raw_legacy_nested_main_retires(
    invoke: impl FnOnce(&mut MirBuilder, &mut RawLegacyChildLoweringPortV1) -> Result<ValueId, String>,
) {
    let mut builder = seeded_static_box_caller();
    let before = nested_main_snapshot(&builder);
    let mut port = RawLegacyChildLoweringPortV1;
    let error = invoke(&mut builder, &mut port).expect_err("nested RawLegacy Main must retire");
    assert!(
        error == "[freeze:contract][raw-legacy/nested-main-retired]"
            || error.ends_with("[freeze:contract][raw-legacy/nested-main-retired]"),
        "unexpected nested Main retirement error: {error}"
    );
    assert_eq!(nested_main_snapshot(&builder), before);
    assert_static_box_caller_restored(&builder);
}

#[test]
fn raw_legacy_nested_static_main_retires_before_effects() {
    assert_raw_legacy_nested_main_retires(|builder, port| {
        builder.build_expression_impl_with_port_v1(
            port,
            parsed_box("static box Main { alpha() { return 1 } main() { return 0 } }"),
        )
    });
}

#[test]
fn raw_legacy_nested_static_main_retires_from_body_statement_and_expression_facades() {
    assert_raw_legacy_nested_main_retires(|builder, port| {
        build_block_with_port_v1(
            builder,
            port,
            vec![parsed_box(
                "static box Main { alpha() { return 1 } main() { return 0 } }",
            )],
        )
    });
    assert_raw_legacy_nested_main_retires(|builder, port| {
        build_statement_with_port_v1(
            builder,
            port,
            parsed_box(
                "static box Main { alpha() { return 1 } main() { return 0 } }",
            ),
        )
    });
    assert_raw_legacy_nested_main_retires(|builder, port| {
        builder.build_expression_impl_with_port_v1(
            port,
            parsed_box("static box Main { alpha() { return 1 } main() { return 0 } }"),
        )
    });
}

#[test]
fn raw_legacy_explicit_root_compatibility_keeps_existing_order() {
    let _ = crate::runtime::ring0::ensure_global_ring0_initialized();
    let mut builder = seeded_static_box_caller();
    builder.comp_ctx.callable_main_compatibility_policy =
        CallableMainCompatibilityPolicyV1::Required;
    let ASTNode::BoxDeclaration { name, methods, .. } = parsed_box(
        "static box Main { zeta() { return 2 } alpha() { return 1 } main() { return 0 } }",
    ) else {
        panic!("expected static Main");
    };
    let mut port = RawLegacyChildLoweringPortV1;
    port.lower_static_main_box(&mut builder, name, methods)
        .expect("explicit compatibility root remains available");
    let module = builder.current_module.as_ref().expect("module shell");
    assert!(module.functions.contains_key("Main.alpha/0"));
    assert!(module.functions.contains_key("Main.zeta/0"));
    assert!(module.functions.contains_key("Main.main/0"));
}

#[test]
fn prepared_integer_new_consumes_one_const_route() {
    {
        for through_dispatch in [false, true] {
            let mut builder = MirBuilder::new();
            builder.enter_function_for_test("prepared_integer_new/0".to_owned());
            let prepared = PreparedRawNewExpressionV1::prepare(
                &builder,
                "IntegerBox".to_owned(),
                vec![integer(9)],
                Vec::new(),
            )
            .unwrap();
            let mut port = RawLegacyChildLoweringPortV1;
            let dst = if through_dispatch {
                builder.build_expression_impl_with_port_v1(
                    &mut port,
                    ASTNode::New {
                        class: "IntegerBox".into(),
                        arguments: vec![integer(9)],
                        type_arguments: Vec::new(),
                        field_initializers: Vec::new(),
                        span: Span::unknown(),
                    },
                )
            } else {
                let mut scoped =
                    RawStructuredChildScopePortV1::new(&mut port, Vec::new(), Vec::new());
                let result =
                    builder.lower_prepared_raw_new_expression_with_port_v1(&mut scoped, prepared);
                scoped.complete_after_result_v1(result)
            }
            .unwrap();
            let instructions = instructions(&builder);
            assert_eq!(
                instructions
                    .iter()
                    .filter(|instruction| matches!(
                        instruction,
                        MirInstruction::Const {
                            dst: actual,
                            value: crate::mir::ConstValue::Integer(9),
                        } if *actual == dst
                    ))
                    .count(),
                1
            );
            assert!(!instructions
                .iter()
                .any(|instruction| matches!(instruction, MirInstruction::NewBox { .. })));
        }
    };
}

#[test]
fn legacy_body_and_statement_facades_preserve_input_view_parity() {
    let body = vec![integer(1), add(integer(2), integer(3))];

    let mut body_facade = MirBuilder::new();
    body_facade.enter_function_for_test("raw_input_body/0".to_string());
    let facade_body_value = RawLegacyChildLoweringPortV1.lower_body(&mut body_facade, body.clone()).unwrap();

    let mut body_view = MirBuilder::new();
    body_view.enter_function_for_test("raw_input_body/0".to_string());
    let mut body_port = RawLegacyChildLoweringPortV1;
    let view_body_value = build_block_with_port_v1(
        &mut body_view,
        &mut body_port,
        body,
    )
    .unwrap();

    assert_eq!(view_body_value, facade_body_value);
    assert_eq!(instructions(&body_view), instructions(&body_facade));

    let statement = add(integer(4), integer(5));
    let mut statement_facade = MirBuilder::new();
    statement_facade.enter_function_for_test("raw_input_statement/0".to_string());
    let facade_statement_value = RawLegacyChildLoweringPortV1.lower_statement(&mut statement_facade, statement.clone()).unwrap();

    let mut statement_view = MirBuilder::new();
    statement_view.enter_function_for_test("raw_input_statement/0".to_string());
    let mut statement_port = RawLegacyChildLoweringPortV1;
    let view_statement_value = build_statement_with_port_v1(
        &mut statement_view,
        &mut statement_port,
        statement,
    )
    .unwrap();

    assert_eq!(view_statement_value, facade_statement_value);
    assert_eq!(
        instructions(&statement_view),
        instructions(&statement_facade)
    );
}

#[test]
fn raw_nonmain_static_box_success_restores_four_state_caller() {
    let mut builder = seeded_static_box_caller();
    let mut port = RawLegacyChildLoweringPortV1;
    let result = builder
        .build_expression_impl_with_port_v1(
            &mut port,
            parsed_box("static box Helpers { alpha() { return 1 } beta() { return 2 } }"),
        )
        .unwrap();

    assert_static_box_caller_restored(&builder);
    assert_eq!(
        builder.function_state.type_ctx.get_type(result),
        Some(&MirType::Void)
    );
    let module = builder.current_module.as_ref().expect("module shell");
    assert!(module.functions.contains_key("Helpers.alpha/0"));
    assert!(module.functions.contains_key("Helpers.beta/0"));
}

#[test]
fn raw_nonmain_static_box_app_mode_is_void_without_registration() {
    let mut builder = seeded_static_box_caller();
    builder.root_is_app_mode = Some(true);
    let mut port = RawLegacyChildLoweringPortV1;
    let result = builder
        .build_expression_impl_with_port_v1(
            &mut port,
            parsed_box("static box Helpers { alpha() { return 1 } }"),
        )
        .expect("App-mode static Box is a no-op");

    assert_eq!(
        builder.function_state.type_ctx.get_type(result),
        Some(&MirType::Void)
    );
    assert!(!builder.comp_ctx.user_defined_boxes.contains_key("Helpers"));
    let module = builder.current_module.as_ref().expect("module shell");
    assert!(!module.functions.contains_key("Helpers.alpha/0"));
}

#[test]
fn raw_nonmain_static_box_undecided_mode_freezes_before_registration() {
    let mut builder = seeded_static_box_caller();
    builder.root_is_app_mode = None;
    let before_functions = builder
        .current_module
        .as_ref()
        .expect("module shell")
        .functions
        .len();
    let mut port = RawLegacyChildLoweringPortV1;

    let error = builder
        .build_expression_impl_with_port_v1(
            &mut port,
            parsed_box("static box Helpers { alpha() { return 1 } }"),
        )
        .expect_err("unset root mode must freeze before lifecycle effects");

    assert_eq!(error, "[freeze:contract][mir/root-app-mode/undecided]");
    assert!(!builder.comp_ctx.user_defined_boxes.contains_key("Helpers"));
    assert_eq!(
        builder
            .current_module
            .as_ref()
            .expect("module shell")
            .functions
            .len(),
        before_functions
    );
    assert_static_box_caller_restored(&builder);
}

#[test]
fn normal_nonmain_static_box_undecided_mode_freezes_before_registration() {
    let mut builder = seeded_static_box_caller();
    builder.root_is_app_mode = None;
    let mut port = RawLegacyChildLoweringPortV1;

    let error = super::PreparedRawNonMainStaticBoxLifecycleV1::prepare(
        "Helpers".to_owned(),
        match parsed_box("static box Helpers { alpha() { return 1 } }") {
            ASTNode::BoxDeclaration { methods, .. } => methods,
            other => panic!("expected static box, got {other:?}"),
        },
    )
    .lower_normal_with_port_v1(&mut builder, &mut port)
    .expect_err("unset root mode must freeze before normal lifecycle effects");

    assert_eq!(error, "[freeze:contract][mir/root-app-mode/undecided]");
    assert!(!builder.comp_ctx.user_defined_boxes.contains_key("Helpers"));
    assert_static_box_caller_restored(&builder);
}

#[test]
fn raw_nonmain_static_box_failure_keeps_inner_state_and_primary_error() {
    let mut builder = seeded_static_box_caller();
    let mut port = RawLegacyChildLoweringPortV1;
    let error = builder
        .build_expression_impl_with_port_v1(&mut port, parsed_box(
            "static box Broken { alpha() { return 1 } beta() { return missing } gamma() { return 3 } }",
        ))
        .unwrap_err();

    assert!(error.contains("Undefined variable: missing"), "{error}");
    assert!(!builder
        .function_state
        .variable_ctx
        .variable_map
        .contains_key("caller"));
    assert_eq!(builder.function_state.type_ctx.get_type(ValueId(42)), None);
    assert!(builder.comp_ctx.current_slot_registry.is_none());
    assert!(builder
        .comp_ctx
        .compilation_context
        .as_ref()
        .is_some_and(BoxCompilationContext::is_empty));
    assert!(builder.comp_ctx.user_defined_boxes.contains_key("Broken"));
    let module = builder.current_module.as_ref().expect("module shell");
    assert!(module.functions.contains_key("Broken.alpha/0"));
    assert!(!module.functions.contains_key("Broken.gamma/0"));
}

#[test]
fn raw_lambda_rejects_before_capture_or_closure_publication() {
    let mut builder = MirBuilder::new();
    crate::test_support::with_env_vars(&crate::test_support::METHODIZE_SELECTOR_UNSET, || {
        builder.prepare_module_for_test()
    })
    .expect("module shell");
    builder.enter_function_for_test("raw_lambda_dispatch/0".to_string());
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("second".into(), ValueId(12));
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("first".into(), ValueId(11));
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("me".into(), ValueId(99));

    let lambda = ASTNode::Lambda {
        params: vec![],
        body: vec![add(variable("first"), variable("second"))],
        span: Span::unknown(),
    };
    let variables_before = builder.function_state.variable_ctx.variable_map.clone();
    assert!(instructions(&builder).is_empty());
    assert!(builder
        .current_module
        .as_ref()
        .unwrap()
        .metadata
        .closure_bodies
        .is_empty());
    let mut port = RawLegacyChildLoweringPortV1;
    let error = builder
        .build_expression_impl_with_port_v1(&mut port, lambda)
        .unwrap_err();
    assert!(error.starts_with("[freeze:contract][LegacyLambdaSurfaceRetired]"));
    assert!(instructions(&builder).is_empty());
    assert!(builder
        .current_module
        .as_ref()
        .unwrap()
        .metadata
        .closure_bodies
        .is_empty());
    assert_eq!(
        builder.function_state.variable_ctx.variable_map,
        variables_before
    );
}
