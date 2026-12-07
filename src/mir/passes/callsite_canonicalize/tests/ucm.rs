use super::*;

#[test]
fn ucm1_keeps_typed_user_box_global_target_without_method_repair() {
    let mut module = MirModule::new("ucm1_global".to_string());
    module
        .metadata
        .user_box_decls
        .insert("Counter".to_string(), vec!["value".to_string()]);

    let signature = FunctionSignature {
        name: "ucm1_global/0".to_string(),
        params: vec![],
        return_type: MirType::Integer,
        effects: EffectMask::PURE,
    };
    let mut func = MirFunction::new(signature, BasicBlockId(0));
    func.metadata
        .value_types
        .insert(ValueId(1), MirType::Box("Counter".to_string()));

    let block = func
        .blocks
        .get_mut(&BasicBlockId(0))
        .expect("entry block exists");
    block.instructions.push(MirInstruction::call(
        Some(ValueId(4)),
        Callee::Global(crate::mir::test_global_target("Counter.step/0".to_string())),
        vec![ValueId(1)],
        EffectMask::PURE,
    ));
    block.instruction_spans.push(Span::unknown());
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId(4)),
    });
    module.add_function(func);

    let rewritten = canonicalize_callsites(&mut module);
    assert_eq!(rewritten, 0);

    let inst = &module
        .get_function("ucm1_global/0")
        .expect("function exists")
        .blocks
        .get(&BasicBlockId(0))
        .expect("entry block exists")
        .instructions[0];
    assert!(matches!(
        inst,
        MirInstruction::Call(crate::mir::definitions::MirCall {
            dst: Some(ValueId(4)),

            callee: Callee::Global(name),
            args,
            effects,
            ..
        }) if name.display_name() == "Counter.step/0"
            && args == &vec![ValueId(1)]
            && *effects == EffectMask::PURE
    ));
}
