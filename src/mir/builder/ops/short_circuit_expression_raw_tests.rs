use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::ast::{ASTNode, BinaryOperator, LiteralValue, Span};
use crate::mir::loop_api::LoopBuilderApi;
use crate::mir::{BasicBlockId, MirBuilder, MirInstruction};

fn boolean(value: bool) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Bool(value),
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

fn instructions(builder: &MirBuilder) -> Vec<(BasicBlockId, MirInstruction)> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current SC0-I0 function")
        .blocks
        .iter()
        .flat_map(|(block, data)| {
            data.instructions
                .iter()
                .cloned()
                .map(|instruction| (*block, instruction))
        })
        .collect()
}

#[test]
fn raw_rhs_is_materialized_only_inside_the_eval_block() {
    let mut builder = builder("sc0_raw_rhs_block/0");
    let entry = builder.current_block().unwrap();

    with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        binary(BinaryOperator::And, boolean(true), boolean(false)),
    ))
    .unwrap();

    let bool_constants = instructions(&builder)
        .into_iter()
        .filter_map(|(block, instruction)| match instruction {
            MirInstruction::Const {
                value: crate::mir::ConstValue::Bool(value),
                ..
            } => Some((block, value)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(bool_constants
        .iter()
        .any(|(block, value)| *block == entry && *value));
    assert!(
        bool_constants
            .iter()
            .any(|(block, value)| *block != entry && !*value),
        "raw RHS false literal must be emitted outside the entry block: {bool_constants:?}"
    );
}
