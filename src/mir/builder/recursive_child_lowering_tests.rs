use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::ast::{ASTNode, LiteralValue, ParamDecl, Span};
use crate::mir::{MirBuilder, MirInstruction, ValueId};

use super::recursive_child_lowering::{
    drive_legacy_body_v1, drive_legacy_expression_v1, drive_legacy_statement_v1,
    RecursiveChildLoweringPortV1,
};

struct BodyTokenV1(i64);
struct StatementTokenV1(i64);
struct ExpressionTokenV1(i64);

#[derive(Default)]
struct CountingPortV1 {
    body_calls: usize,
    statement_calls: usize,
    expression_calls: usize,
    fail_expression: bool,
}

impl RecursiveChildLoweringPortV1 for CountingPortV1 {
    type BodyInput = BodyTokenV1;
    type StatementInput = StatementTokenV1;
    type ExpressionInput = ExpressionTokenV1;

    fn lower_body(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::BodyInput,
    ) -> Result<ValueId, String> {
        self.body_calls += 1;
        crate::mir::builder::emission::constant::emit_integer(builder, input.0)
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::StatementInput,
    ) -> Result<ValueId, String> {
        self.statement_calls += 1;
        crate::mir::builder::emission::constant::emit_integer(builder, input.0)
    }

    fn lower_expression(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::ExpressionInput,
    ) -> Result<ValueId, String> {
        self.expression_calls += 1;
        if self.fail_expression {
            return Err("counting-expression-failure".to_string());
        }
        crate::mir::builder::emission::constant::emit_integer(builder, input.0)
    }
}

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn typeop(receiver: ASTNode) -> ASTNode {
    ASTNode::MethodCall {
        object: Box::new(receiver),
        method: "is".to_string(),
        arguments: vec![ASTNode::Literal {
            value: LiteralValue::String("Integer".to_string()),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    }
}

fn instructions(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current test function")
        .blocks
        .values()
        .flat_map(|block| block.instructions.iter().cloned())
        .collect()
}

#[test]
fn associated_inputs_dispatch_each_child_kind_exactly_once() {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("recursive_child_inputs/0".to_string());
    let mut port = CountingPortV1::default();

    drive_legacy_body_v1(&mut builder, &mut port, BodyTokenV1(1)).unwrap();
    drive_legacy_statement_v1(&mut builder, &mut port, StatementTokenV1(2)).unwrap();
    drive_legacy_expression_v1(&mut builder, &mut port, ExpressionTokenV1(3)).unwrap();

    assert_eq!(
        (port.body_calls, port.statement_calls, port.expression_calls),
        (1, 1, 1)
    );
}

#[test]
fn child_driver_propagates_failure_without_retry() {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("recursive_child_failure/0".to_string());
    let mut port = CountingPortV1 {
        fail_expression: true,
        ..CountingPortV1::default()
    };

    assert_eq!(
        drive_legacy_expression_v1(&mut builder, &mut port, ExpressionTokenV1(3)).unwrap_err(),
        "counting-expression-failure"
    );
    assert_eq!(port.expression_calls, 1);
}

#[test]
fn selected_raw_body_and_statement_ports_preserve_order_and_last_value() {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("recursive_child_body/0".to_string());

    let output = with_raw_script_port(|raw_port| raw_port.lower_body(&mut builder, vec![integer(4), integer(5)])).unwrap();
    let rows = instructions(&builder);
    let values = rows
        .iter()
        .filter_map(|instruction| match instruction {
            MirInstruction::Const {
                dst,
                value: crate::mir::ConstValue::Integer(value),
            } => Some((*dst, *value)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(values, vec![(values[0].0, 4), (output, 5)]);

    let statement_output = with_raw_script_port(|raw_port| raw_port.lower_statement(&mut builder, integer(6))).unwrap();
    assert!(instructions(&builder).iter().any(|instruction| matches!(
        instruction,
        MirInstruction::Const {
            dst,
            value: crate::mir::ConstValue::Integer(6),
        } if *dst == statement_output
    )));
}

#[test]
fn expression_failure_restores_recursion_depth_for_reuse() {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("recursive_child_reuse/0".to_string());

    assert!(with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        ASTNode::Variable {
            name: "missing".to_string(),
            span: Span::unknown(),
        },
    ))
    .is_err());
    assert_eq!(builder.recursion_depth, 0);
    with_raw_script_port(|raw_port| raw_port.lower_expression(&mut builder, integer(9))).unwrap();
    assert_eq!(builder.recursion_depth, 0);
}

#[test]
fn raw_expression_depth_limit_rejects_without_poisoning_the_session() {
    let _ = std::panic::catch_unwind(|| {
        crate::runtime::ring0::init_global_ring0(crate::runtime::ring0::default_ring0())
    });
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("recursive_child_depth_limit/0".to_string());
    builder.recursion_depth = 200;

    let error = with_raw_script_port(|raw_port| raw_port.lower_expression(&mut builder, integer(8))).unwrap_err();
    assert!(error.contains("Recursion depth exceeded: 201"));
    assert_eq!(builder.recursion_depth, 200);
    builder.recursion_depth = 0;
    with_raw_script_port(|raw_port| raw_port.lower_expression(&mut builder, integer(9))).unwrap();
}

#[test]
fn typeop_receiver_uses_nested_raw_depth_guard_without_publishing_on_failure() {
    let _ = std::panic::catch_unwind(|| {
        crate::runtime::ring0::init_global_ring0(crate::runtime::ring0::default_ring0())
    });
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("typeop_receiver_depth_limit/0".to_string());

    builder.recursion_depth = 198;
    with_raw_script_port(|raw_port| raw_port.lower_expression(&mut builder, typeop(integer(8)))).unwrap();
    assert_eq!(builder.recursion_depth, 198);
    builder.recursion_depth = 199;
    let before = instructions(&builder);
    let error = with_raw_script_port(|raw_port| raw_port.lower_expression(&mut builder, typeop(integer(9)))).unwrap_err();
    assert!(error.contains("Recursion depth exceeded: 201"));
    assert_eq!(instructions(&builder), before);
}

#[test]
fn instance_parameter_normalization_is_idempotent_before_capture() {
    for function_name in ["Page.run/1", "Page.birth/1", "Page.init/1", "Page.pack/1"] {
        let params = vec!["me".to_string(), "value".to_string()];
        let once = crate::mir::builder::calls::lowering::normalize_instance_method_params(
            function_name,
            params,
        );
        let twice = crate::mir::builder::calls::lowering::normalize_instance_method_params(
            function_name,
            once.clone(),
        );
        assert_eq!(once, twice, "{function_name}");

        let declarations = ["me", "value"]
            .into_iter()
            .map(|name| ParamDecl {
                name: name.to_string(),
                declared_type_name: Some("i64".to_string()),
            })
            .collect();
        let once = crate::mir::builder::calls::lowering::normalize_instance_method_param_decls(
            function_name,
            declarations,
        );
        let twice = crate::mir::builder::calls::lowering::normalize_instance_method_param_decls(
            function_name,
            once.clone(),
        );
        assert_eq!(once, twice, "{function_name}");
    }
}
