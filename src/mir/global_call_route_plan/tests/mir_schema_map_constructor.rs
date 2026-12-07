use super::*;

fn method_call(
    dst: Option<ValueId>,
    box_name: &str,
    method: &str,
    receiver: ValueId,
    args: Vec<ValueId>,
) -> MirInstruction {
    MirInstruction::call(
        dst,
        Callee::Method {
            box_name: box_name.to_string(),
            method: method.to_string(),
            receiver: Some(receiver),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        },
        args,
        EffectMask::PURE,
    )
}

fn global_call(dst: ValueId, name: &str, args: Vec<ValueId>) -> MirInstruction {
    MirInstruction::call(
        Some(dst),
        Callee::Global(crate::mir::test_global_target(name)),
        args,
        EffectMask::PURE,
    )
}

fn mir_schema_i_function(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Integer],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(2),
            target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
            args: vec![],
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::String("type".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::String("i64".to_string()),
        },
        method_call(
            Some(ValueId::new(5)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(3), ValueId::new(4)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(6),
            value: ConstValue::String("value".to_string()),
        },
        method_call(
            Some(ValueId::new(7)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(6), ValueId::new(1)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    function
}

fn mir_schema_i_with_birth_function(name: &str) -> MirFunction {
    let mut function = mir_schema_i_function(name);
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.insert(
        1,
        method_call(None, "MapBox", "birth", ValueId::new(2), vec![]),
    );
    function
}

fn mir_schema_inst_const_function(name: &str, child_name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Integer, MirType::Integer],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1), ValueId::new(2)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(3),
            target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
            args: vec![],
        },
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::String("op".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(5),
            value: ConstValue::String("const".to_string()),
        },
        method_call(
            Some(ValueId::new(6)),
            "MapBox",
            "set",
            ValueId::new(3),
            vec![ValueId::new(4), ValueId::new(5)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(7),
            value: ConstValue::String("dst".to_string()),
        },
        global_call(ValueId::new(8), child_name, vec![ValueId::new(1)]),
        method_call(
            Some(ValueId::new(9)),
            "MapBox",
            "set",
            ValueId::new(3),
            vec![ValueId::new(7), ValueId::new(8)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(10),
            value: ConstValue::String("value".to_string()),
        },
        global_call(ValueId::new(11), child_name, vec![ValueId::new(2)]),
        method_call(
            Some(ValueId::new(12)),
            "MapBox",
            "set",
            ValueId::new(3),
            vec![ValueId::new(10), ValueId::new(11)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    function
}

fn mir_schema_block_function(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Integer, MirType::Box("ArrayBox".to_string())],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1), ValueId::new(2)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(3),
            target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
            args: vec![],
        },
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::String("id".to_string()),
        },
        method_call(
            Some(ValueId::new(5)),
            "MapBox",
            "set",
            ValueId::new(3),
            vec![ValueId::new(4), ValueId::new(1)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(6),
            value: ConstValue::String("insts".to_string()),
        },
        method_call(
            Some(ValueId::new(7)),
            "MapBox",
            "set",
            ValueId::new(3),
            vec![ValueId::new(6), ValueId::new(2)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    function
}

fn mir_schema_inst_ret_function(name: &str, child_name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Integer],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(2),
            target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
            args: vec![],
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::String("op".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::String("ret".to_string()),
        },
        method_call(
            Some(ValueId::new(5)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(3), ValueId::new(4)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(6),
            value: ConstValue::String("value".to_string()),
        },
        global_call(ValueId::new(7), child_name, vec![ValueId::new(1)]),
        method_call(
            Some(ValueId::new(8)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(6), ValueId::new(7)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    function
}

fn mir_schema_ret_block_wrapper_function(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Integer, MirType::Integer, MirType::Integer],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1), ValueId::new(2), ValueId::new(3)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(4),
            target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
            args: vec![],
        },
        global_call(
            ValueId::new(5),
            "MirSchemaBox.inst_const/2",
            vec![ValueId::new(2), ValueId::new(3)],
        ),
        method_call(
            Some(ValueId::new(6)),
            "ArrayBox",
            "push",
            ValueId::new(4),
            vec![ValueId::new(5)],
        ),
        global_call(
            ValueId::new(7),
            "MirSchemaBox.inst_ret/1",
            vec![ValueId::new(2)],
        ),
        method_call(
            Some(ValueId::new(8)),
            "ArrayBox",
            "push",
            ValueId::new(4),
            vec![ValueId::new(7)],
        ),
        global_call(
            ValueId::new(9),
            "MirSchemaBox.block/2",
            vec![ValueId::new(1), ValueId::new(4)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(9)),
    });
    function
}

fn mir_schema_module_root_function(name: &str, child_name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(2),
            target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
            args: vec![],
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::Integer(0),
        },
        global_call(ValueId::new(4), child_name, vec![ValueId::new(3)]),
        MirInstruction::Const {
            dst: ValueId::new(5),
            value: ConstValue::String("version".to_string()),
        },
        method_call(
            Some(ValueId::new(6)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(5), ValueId::new(4)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(7),
            value: ConstValue::String("kind".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(8),
            value: ConstValue::String("MIR".to_string()),
        },
        method_call(
            Some(ValueId::new(9)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(7), ValueId::new(8)],
        ),
        MirInstruction::NewBox {
            dst: ValueId::new(10),
            target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
            args: vec![],
        },
        method_call(None, "ArrayBox", "birth", ValueId::new(10), vec![]),
        method_call(
            None,
            "ArrayBox",
            "push",
            ValueId::new(10),
            vec![ValueId::new(1)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(11),
            value: ConstValue::String("functions".to_string()),
        },
        method_call(
            Some(ValueId::new(12)),
            "MapBox",
            "set",
            ValueId::new(2),
            vec![ValueId::new(11), ValueId::new(10)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    function
}
