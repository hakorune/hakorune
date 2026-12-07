use super::*;

fn birth_route_module(
    module_name: &str,
    box_name: &str,
    field: &str,
    type_id: u32,
    body: Vec<MirInstruction>,
    returned: ValueId,
) -> MirModule {
    let mut module = MirModule::new(module_name.to_string());
    module
        .metadata
        .user_box_decls
        .insert(box_name.to_string(), vec![field.to_string()]);
    module.metadata.typed_object_plans.push(TypedObjectPlan {
        box_name: box_name.to_string(),
        type_id,
        layout_kind: "runtime_slot_object_v0".to_string(),
        field_count: 0,
        fields: Vec::new(),
    });

    let mut birth = MirFunction::new(
        FunctionSignature {
            name: format!("{box_name}.birth/0"),
            params: vec![MirType::Box(box_name.to_string())],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    birth.params = vec![ValueId::new(0)];
    let mut birth_block = BasicBlock::new(BasicBlockId::new(0));
    for instruction in body {
        birth_block.add_instruction(instruction);
    }
    birth_block.add_instruction(MirInstruction::Const {
        dst: returned,
        value: ConstValue::Void,
    });
    birth_block.set_terminator(MirInstruction::Return {
        value: Some(returned),
    });
    birth.add_block(birth_block);

    let mut main = MirFunction::new(
        FunctionSignature {
            name: "main".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let mut block = BasicBlock::new(BasicBlockId::new(0));
    block.add_instruction(MirInstruction::call(
        Some(ValueId::new(2)),
        Callee::Method {
            box_name: box_name.to_string(),
            method: "birth".to_string(),
            receiver: Some(ValueId::new(1)),
            certainty: TypeCertainty::Known,
            box_kind: crate::mir::definitions::call_unified::CalleeBoxKind::UserDefined,
        },
        vec![],
        EffectMask::PURE,
    ));
    main.add_block(block);

    module.add_function(birth);
    module.add_function(main);

    refresh_module_user_box_method_routes(&mut module);

    module
}
