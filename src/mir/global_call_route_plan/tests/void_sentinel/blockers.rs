use super::*;

#[test]
fn string_return_blocker_ignores_direct_string_child_targets() {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "Helper.maybe_text/0".to_string(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(MirInstruction::Const {
        dst: ValueId::new(1),
        value: ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(1),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut text_block = BasicBlock::new(BasicBlockId::new(1));
    text_block.instructions.push(MirInstruction::call(
        Some(ValueId::new(2)),
        Callee::Global(crate::mir::test_global_target("Helper.text/0".to_string())),
        vec![],
        EffectMask::PURE,
    ));
    text_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    let mut void_block = BasicBlock::new(BasicBlockId::new(2));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    function.blocks.insert(BasicBlockId::new(1), text_block);
    function.blocks.insert(BasicBlockId::new(2), void_block);
    let mut targets = BTreeMap::new();
    targets.insert(
        "Helper.text/0".to_string(),
        GlobalCallTargetFacts::present_with_shape(0, GlobalCallTargetShape::GenericPureStringBody),
    );

    assert_eq!(
        generic_string_void_sentinel_return_global_blocker(&function, &targets),
        None
    );
}
