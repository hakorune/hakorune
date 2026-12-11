use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::ast::{ASTNode, BinaryOperator, LiteralValue, Span};
use crate::mir::region::function_slot_registry::FunctionSlotRegistry;
use crate::mir::{MirBuilder, MirInstruction, MirType, ValueId};
use crate::parser::NyashParser;
use hakorune_mir_builder::BoxCompilationContext;

use crate::mir::builder::builder_build::PreparedRawNewExpressionV1;
use crate::mir::builder::raw_structured_child_scope::RawStructuredChildScopePortV1;
use crate::mir::builder::module_draft_collector::ModuleDraftCollectorV1;
use crate::mir::builder::module_lowering_invocation::ModuleLoweringPortV1;
use crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1;
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::mir::builder::raw_invocation_source_transport::{
    RawInvocationRootLineageV1, RawInvocationSourceTransportV1, RawSourceTransportPortV1,
};
use crate::mir::builder::module_draft_collector::CompletedDraftSignatureViewV1;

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
    hakorune_runtime::test_support::with_env_vars(&crate::test_support::METHODIZE_SELECTOR_UNSET, || {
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
            with_raw_script_port(|port| {
                let dst = if through_dispatch {
                    builder.build_expression_impl_with_port_v1(
                        port,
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
                        RawStructuredChildScopePortV1::new(port, Vec::new(), Vec::new());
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
            })
        }
    };
}

#[test]
fn raw_nonmain_static_box_success_restores_four_state_caller() {
    let mut builder = seeded_static_box_caller();
    let mut collector = ModuleDraftCollectorV1::default();
    let mut module_port = ModuleLoweringPortV1::from_collector(&mut collector);
    let mut port = RawInvocationChildPortV1::new(&mut module_port);
    let result = port.with_source_transport_v1(
        RawInvocationSourceTransportV1::root(
            parsed_box("static box Helpers { alpha() { return 1 } beta() { return 2 } }"),
            RawInvocationRootLineageV1::ScriptRoot,
        ),
        |port, syntax| port.lower_expression(&mut builder, syntax),
    ).unwrap();

    assert_static_box_caller_restored(&builder);
    assert_eq!(
        builder.function_state.type_ctx.get_type(result),
        Some(&MirType::Void)
    );
    assert!(collector.contains_symbol("Helpers.alpha/0"));
    assert!(collector.contains_symbol("Helpers.beta/0"));
}

#[test]
fn raw_nonmain_static_box_app_mode_is_void_without_registration() {
    let mut builder = seeded_static_box_caller();
    builder.root_is_app_mode = Some(true);
    with_raw_script_port(|port| {
        let result = builder
            .build_expression_impl_with_port_v1(
                port,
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
    })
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
    with_raw_script_port(|port| {
        let error = builder
            .build_expression_impl_with_port_v1(
                port,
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
    })
}

#[test]
fn normal_nonmain_static_box_undecided_mode_freezes_before_registration() {
    let mut builder = seeded_static_box_caller();
    builder.root_is_app_mode = None;
    with_raw_script_port(|port| {
        let error = super::PreparedRawNonMainStaticBoxLifecycleV1::prepare(
            "Helpers".to_owned(),
            match parsed_box("static box Helpers { alpha() { return 1 } }") {
                ASTNode::BoxDeclaration { methods, .. } => methods,
                other => panic!("expected static box, got {other:?}"),
            },
        )
        .lower_normal_with_port_v1(&mut builder, port)
        .expect_err("unset root mode must freeze before normal lifecycle effects");

        assert_eq!(error, "[freeze:contract][mir/root-app-mode/undecided]");
        assert!(!builder.comp_ctx.user_defined_boxes.contains_key("Helpers"));
        assert_static_box_caller_restored(&builder);
    })
}

#[test]
fn raw_nonmain_static_box_failure_keeps_inner_state_and_primary_error() {
    let mut builder = seeded_static_box_caller();
    let mut collector = ModuleDraftCollectorV1::default();
    let mut module_port = ModuleLoweringPortV1::from_collector(&mut collector);
    let mut port = RawInvocationChildPortV1::new(&mut module_port);
    let error = port.with_source_transport_v1(
        RawInvocationSourceTransportV1::root(
            parsed_box("static box Broken { alpha() { return 1 } beta() { return missing } gamma() { return 3 } }"),
            RawInvocationRootLineageV1::ScriptRoot,
        ),
        |port, syntax| port.lower_expression(&mut builder, syntax),
    ).unwrap_err();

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
    assert!(collector.contains_symbol("Broken.alpha/0"));
    assert!(!collector.contains_symbol("Broken.gamma/0"));
}

#[test]
fn raw_lambda_rejects_before_capture_or_closure_publication() {
    let mut builder = MirBuilder::new();
    hakorune_runtime::test_support::with_env_vars(&crate::test_support::METHODIZE_SELECTOR_UNSET, || {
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
    with_raw_script_port(|port| {
        let error = builder
            .build_expression_impl_with_port_v1(port, lambda)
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
    })
}
