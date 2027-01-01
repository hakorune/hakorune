use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_root_port;
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::ast::{ASTNode, BinaryOperator, Span};
use crate::mir::MirBuilder;

use crate::mir::test_support::ast::integer;

use crate::mir::test_support::ast::binary;
use crate::mir::test_support::ast::{literal, string};

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

#[test]
fn raw_binary_child_depth_failure_restores_parent_depth() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let mut builder = builder("binary_raw_depth_failure/0");
    builder.recursion_depth = 199;

    let error = with_raw_root_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        binary(BinaryOperator::Add, integer(1), integer(2)),
    ))
    .unwrap_err();
    assert!(error.contains("Recursion depth exceeded: 201"));
    assert_eq!(builder.recursion_depth, 199);

    builder.recursion_depth = 0;
    with_raw_root_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        binary(BinaryOperator::Add, integer(3), integer(4)),
    ))
    .unwrap();
    assert_eq!(builder.recursion_depth, 0);
}

#[test]
fn raw_binary_asks_the_type_rules_about_settled_kinds() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let lower = |operator, left: ASTNode, right: ASTNode| {
        let mut builder = builder("binary_raw_settled_kinds/0");
        with_raw_root_port(|raw_port| {
            raw_port.lower_expression(&mut builder, binary(operator, left, right))
        })
    };
    let null = || literal(crate::ast::LiteralValue::Null);
    let text = || string("3");
    let float = || literal(crate::ast::LiteralValue::Float(1.5));
    for (operator, left, right) in [
        (BinaryOperator::Subtract, text(), integer(3)),
        (BinaryOperator::Less, null(), integer(3)),
        (BinaryOperator::Equal, integer(0), null()),
        (BinaryOperator::NotEqual, text(), integer(1)),
        (BinaryOperator::Add, text(), null()),
        (BinaryOperator::Subtract, float(), text()),
    ] {
        let error = lower(operator, left, right).unwrap_err();
        assert!(error.contains("[operator/operand-domain-unsupported]"), "{error}");
    }
    for (operator, left, right) in [
        (BinaryOperator::Add, text(), integer(3)),
        (BinaryOperator::Equal, null(), null()),
        (BinaryOperator::Less, text(), text()),
        (BinaryOperator::Add, float(), integer(1)),
        (BinaryOperator::Equal, float(), text()),
    ] {
        lower(operator, left, right).unwrap();
    }
}
