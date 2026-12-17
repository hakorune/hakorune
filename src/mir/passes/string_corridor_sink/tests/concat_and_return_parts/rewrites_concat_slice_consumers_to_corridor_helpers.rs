use super::super::*;
use super::shared;

/// One block: length, two complementary slices, a const middle, their
/// concat, its length and an outer slice of the concat; `returned` is the
/// value the function returns.
fn concat_slice_module(returned: ValueId) -> MirModule {
    let mut module = MirModule::new("substring_concat_corridor".to_string());
    let mut function = crate::mir::test_support::pure_function(
        "main".to_string(),
        vec![MirType::Box("StringBox".to_string())],
        MirType::Integer,
    );
    let block = function.blocks.get_mut(&BasicBlockId(0)).expect("entry");

    block.add_instruction(shared::method_call(
        ValueId(1),
        ValueId(0),
        "StringBox",
        "length",
        vec![],
        MirType::Integer,
    ));
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(2),
        value: crate::mir::ConstValue::Integer(2),
    });
    block.add_instruction(MirInstruction::BinOp {
        dst: ValueId(3),
        op: crate::mir::BinaryOp::Div,
        lhs: ValueId(1),
        rhs: ValueId(2),
    });
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(4),
        value: crate::mir::ConstValue::Integer(0),
    });
    block.add_instruction(shared::method_call(
        ValueId(5),
        ValueId(0),
        "RuntimeDataBox",
        "substring",
        vec![ValueId(4), ValueId(3)],
        MirType::Box("RuntimeDataBox".to_string()),
    ));
    block.add_instruction(shared::method_call(
        ValueId(6),
        ValueId(0),
        "RuntimeDataBox",
        "substring",
        vec![ValueId(3), ValueId(1)],
        MirType::Box("RuntimeDataBox".to_string()),
    ));
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(7),
        value: crate::mir::ConstValue::String("xx".to_string()),
    });
    block.add_instruction(MirInstruction::BinOp {
        dst: ValueId(8),
        op: crate::mir::BinaryOp::Add,
        lhs: ValueId(5),
        rhs: ValueId(7),
    });
    block.add_instruction(MirInstruction::BinOp {
        dst: ValueId(9),
        op: crate::mir::BinaryOp::Add,
        lhs: ValueId(8),
        rhs: ValueId(6),
    });
    block.add_instruction(shared::method_call(
        ValueId(10),
        ValueId(9),
        "RuntimeDataBox",
        "length",
        vec![],
        MirType::Integer,
    ));
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(11),
        value: crate::mir::ConstValue::Integer(1),
    });
    block.add_instruction(MirInstruction::BinOp {
        dst: ValueId(12),
        op: crate::mir::BinaryOp::Add,
        lhs: ValueId(1),
        rhs: ValueId(11),
    });
    block.add_instruction(shared::method_call(
        ValueId(13),
        ValueId(9),
        "RuntimeDataBox",
        "substring",
        vec![ValueId(11), ValueId(12)],
        MirType::Box("RuntimeDataBox".to_string()),
    ));
    block.set_terminator(MirInstruction::Return {
        value: Some(returned),
    });

    for (vid, ty) in [
        (ValueId(1), MirType::Integer),
        (ValueId(2), MirType::Integer),
        (ValueId(3), MirType::Integer),
        (ValueId(4), MirType::Integer),
        (ValueId(5), MirType::Box("RuntimeDataBox".to_string())),
        (ValueId(6), MirType::Box("RuntimeDataBox".to_string())),
        (ValueId(7), MirType::Box("StringBox".to_string())),
        (ValueId(10), MirType::Integer),
        (ValueId(11), MirType::Integer),
        (ValueId(12), MirType::Integer),
        (ValueId(13), MirType::Box("RuntimeDataBox".to_string())),
    ] {
        function.metadata.value_types.insert(vid, ty);
    }
    module.add_function(function);
    module
}

/// Every value an instruction or the terminator reads has a definition.
fn every_use_defined(function: &MirFunction) -> bool {
    let mut defined: std::collections::BTreeSet<ValueId> = function.params.iter().copied().collect();
    let mut used = Vec::new();
    for block in function.blocks.values() {
        for inst in block.all_instructions() {
            defined.extend(inst.dst_value());
            used.extend(inst.used_values());
        }
    }
    used.iter().all(|value| defined.contains(value))
}

/// The outer slice is rewritten without retiring a piece another use still
/// reads: the live outer result, the reused left piece and the reused concat
/// all keep their definitions.
#[test]
fn concat_slice_rewrite_keeps_every_reused_definition() {
    for returned in [ValueId(13), ValueId(5), ValueId(9)] {
        let mut module = concat_slice_module(returned);
        for function in module.functions.values_mut() {
            apply_string_corridor_pre_dce_transforms(function);
        }
        let function = module.get_function("main").expect("main");
        let block = function.blocks.get(&BasicBlockId(0)).expect("entry");
        assert!(every_use_defined(function), "returned {returned:?}: a used value lost its definition: {:?}", block.instructions);
        assert!(block.instructions.iter().any(|inst| inst.dst_value() == Some(returned)),
            "returned {returned:?} keeps a producer: {:?}", block.instructions);
    }
}

#[test]
fn rewrites_concat_slice_consumers_to_corridor_helpers() {
    let mut module = concat_slice_module(ValueId(10));

    let rewritten: usize = module
        .functions
        .values_mut()
        .map(apply_string_corridor_pre_dce_transforms)
        .sum();
    assert!(
        rewritten >= 2,
        "concat corridor should rewrite both consumers, got {rewritten}"
    );

    let function = module.get_function("main").expect("main");
    let block = function.blocks.get(&BasicBlockId(0)).expect("entry");
    let substring_len_calls: Vec<_> = block
        .instructions
        .iter()
        .filter(|inst| {
            matches!(
                inst,
                MirInstruction::Call(crate::mir::definitions::MirCall {
                    callee: Callee::Extern(name),
                    ..
                }) if name == SUBSTRING_LEN_EXTERN
            )
        })
        .collect();
    assert!(
        block.instructions.iter().any(|inst| {
            matches!(
                inst,
                MirInstruction::BinOp {
                    dst,
                    op: crate::mir::BinaryOp::Add,
                    lhs,
                    rhs,
                } if *dst == ValueId(10)
                    && ((*lhs == ValueId(1) && *rhs != ValueId(1))
                        || (*rhs == ValueId(1) && *lhs != ValueId(1)))
            )
        }),
        "concat length should rewrite to source_len + const_len: {:?}",
        block.instructions
    );
    assert!(
        substring_len_calls.is_empty(),
        "complementary substring_len_hii calls should fuse away: {:?}",
        block.instructions
    );
    // The pipeline fully fuses the concat corridor: once only the length is
    // returned, no producer call is left whose result nothing reads.
    assert!(every_use_defined(function), "{:?}", block.instructions);
    let used: std::collections::BTreeSet<ValueId> = block
        .all_instructions()
        .flat_map(|inst| inst.used_values())
        .collect();
    let dead_calls: Vec<_> = block
        .instructions
        .iter()
        .filter(|inst| matches!(inst, MirInstruction::Call(_)) && inst.dst_value().is_some_and(|dst| !used.contains(&dst)))
        .collect();
    assert!(
        dead_calls.is_empty(),
        "delete-oriented rewrite should retire every unread producer call: {:?}",
        block.instructions
    );
}
