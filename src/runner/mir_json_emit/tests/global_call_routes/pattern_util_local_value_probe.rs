use super::*;

fn build_i64_coerce_helper(name: &str) -> MirFunction {
    let mut helper = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    helper.params = vec![ValueId::new(1)];
    let block = helper.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Integer(0),
    });
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    helper
}

fn push_pattern_util_scan_surface(block: &mut BasicBlock, next: &mut u32) {
    for text in [
        "\"type\":\"Local\"",
        "\"name\":\"",
        "\"value\":",
        "\"expr\":{\"type\":\"Int\"",
        "\"expr\":{\"type\":\"Binary\"",
    ] {
        let dst = ValueId::new(*next);
        *next += 1;
        block.instructions.push(MirInstruction::Const {
            dst,
            value: ConstValue::String(text.to_string()),
        });
    }
}

fn push_global_call(block: &mut BasicBlock, dst: u32, name: &str, args: Vec<ValueId>) -> ValueId {
    let dst = ValueId::new(dst);
    block.instructions.push(MirInstruction::call(
        Some(dst),
        Callee::Global(crate::mir::test_global_target(name)),
        args,
        EffectMask::PURE,
    ));
    dst
}

fn build_local_int_probe(name: &str, coerce_name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown, MirType::Unknown, MirType::Unknown],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1), ValueId::new(2), ValueId::new(3)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    let mut next = 10;
    block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(4),
        value: ConstValue::Null,
    });
    push_pattern_util_scan_surface(block, &mut next);
    for dst in 20..23 {
        push_global_call(
            block,
            dst,
            "JsonFragBox.index_of_from/3",
            vec![ValueId::new(1), ValueId::new(10), ValueId::new(3)],
        );
    }
    push_global_call(
        block,
        23,
        "JsonFragBox.read_string_after/2",
        vec![ValueId::new(1), ValueId::new(20)],
    );
    let digits = push_global_call(
        block,
        24,
        "JsonFragBox.read_int_after/2",
        vec![ValueId::new(1), ValueId::new(21)],
    );
    let recursive = push_global_call(
        block,
        25,
        name,
        vec![ValueId::new(1), ValueId::new(23), ValueId::new(3)],
    );
    let coerced = push_global_call(block, 26, coerce_name, vec![recursive]);
    block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(27),
        value: ConstValue::Integer(1),
    });
    block.instructions.push(MirInstruction::BinOp {
        dst: ValueId::new(28),
        op: BinaryOp::Add,
        lhs: coerced,
        rhs: ValueId::new(27),
    });
    block.set_terminator(MirInstruction::Return {
        value: Some(digits),
    });
    function
}
