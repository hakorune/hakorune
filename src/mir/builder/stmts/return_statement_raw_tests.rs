use crate::mir::builder::recursive_child_lowering::{RawLegacyChildLoweringPortV1, RecursiveChildLoweringPortV1};
use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::{MirBuilder, MirInstruction};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn value_return(value: ASTNode) -> ASTNode {
    ASTNode::Return {
        value: Some(Box::new(value)),
        span: Span::unknown(),
    }
}

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn instructions(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current RET0-I0 function")
        .blocks
        .values()
        .flat_map(|block| {
            block
                .instructions
                .iter()
                .chain(block.terminator.iter())
                .cloned()
        })
        .collect()
}

fn current_terminator(builder: &MirBuilder) -> Option<MirInstruction> {
    let block = builder
        .function_state
        .current_block
        .expect("current RET0-I0 block");
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current RET0-I0 function")
        .blocks
        .get(&block)
        .expect("current RET0-I0 block body")
        .terminator
        .clone()
}

fn return_count(builder: &MirBuilder) -> usize {
    instructions(builder)
        .iter()
        .filter(|row| matches!(row, MirInstruction::Return { .. }))
        .count()
}

#[test]
fn raw_configured_defer_keeps_exact_copy_jump_completion() {
    let mut builder = builder("ret0_i0_defer/0");
    let slot = builder.next_value_id();
    let target = builder.next_block_id();
    builder
        .function_state
        .protected_region
        .return_defer
        .activate(slot, target);

    let result = RawLegacyChildLoweringPortV1.lower_expression(&mut builder, value_return(integer(7))).unwrap();
    let rows = instructions(&builder);

    assert!(builder
        .function_state
        .protected_region
        .return_defer
        .emitted());
    assert_eq!(return_count(&builder), 0);
    assert_eq!(
        rows.iter()
            .filter(|row| matches!(row, MirInstruction::Copy { dst, src } if *dst == slot && *src == result))
            .count(),
        1
    );
    assert_eq!(
        rows.iter()
            .filter(|row| matches!(row, MirInstruction::Jump { target: row_target, .. } if *row_target == target))
            .count(),
        1
    );
    assert!(matches!(
        current_terminator(&builder),
        Some(MirInstruction::Jump {
            target: row_target,
            ..
        }) if row_target == target
    ));
}
