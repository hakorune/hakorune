use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::ast::{ASTNode, BinaryOperator, LiteralValue, Span};
use crate::mir::MirBuilder;

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn binary(operator: BinaryOperator, left: ASTNode, right: ASTNode) -> ASTNode {
    ASTNode::BinaryOp {
        operator,
        left: Box::new(left),
        right: Box::new(right),
        span: Span::unknown(),
    }
}

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

#[test]
fn raw_binary_child_depth_failure_restores_parent_depth() {
    let _ = std::panic::catch_unwind(|| {
        crate::runtime::ring0::init_global_ring0(crate::runtime::ring0::default_ring0())
    });
    let mut builder = builder("binary_raw_depth_failure/0");
    builder.recursion_depth = 199;

    let error = with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        binary(BinaryOperator::Add, integer(1), integer(2)),
    ))
    .unwrap_err();
    assert!(error.contains("Recursion depth exceeded: 201"));
    assert_eq!(builder.recursion_depth, 199);

    builder.recursion_depth = 0;
    with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        binary(BinaryOperator::Add, integer(3), integer(4)),
    ))
    .unwrap();
    assert_eq!(builder.recursion_depth, 0);
}
