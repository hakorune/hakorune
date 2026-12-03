use super::*;

#[test]
fn refresh_module_global_call_routes_accepts_string_or_void_null_guarded_length_receiver() {
    let mut module =
        MirModule::new("global_call_string_or_void_null_guarded_length_test".to_string());
    let caller =
        make_function_with_global_call_args("Helper.preview/0", Some(ValueId::new(30)), vec![]);

    let mut preview = MirFunction::new(
        FunctionSignature {
            name: "Helper.preview/0".to_string(),
            params: vec![],
            return_type: MirType::String,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let entry = preview.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(11),
            value: ConstValue::Bool(true),
        },
        MirInstruction::Const {
            dst: ValueId::new(12),
            value: ConstValue::String("abcd".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(13),
            value: ConstValue::Void,
        },
        MirInstruction::Select {
            dst: ValueId::new(1),
            cond: ValueId::new(11),
            then_val: ValueId::new(12),
            else_val: ValueId::new(13),
        },
        MirInstruction::Copy {
            dst: ValueId::new(2),
            src: ValueId::new(1),
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::Void,
        },
        MirInstruction::Compare {
            dst: ValueId::new(4),
            op: CompareOp::Ne,
            lhs: ValueId::new(2),
            rhs: ValueId::new(3),
        },
    ]);
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(4),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut text_preview = BasicBlock::new(BasicBlockId::new(1));
    text_preview.instructions.extend([
        MirInstruction::Phi {
            dst: ValueId::new(5),
            inputs: vec![(BasicBlockId::new(0), ValueId::new(1))],
            type_hint: None,
        },
        MirInstruction::Copy {
            dst: ValueId::new(6),
            src: ValueId::new(5),
        },
    ]);
    text_preview.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(6)),
    });
    let mut fallback = BasicBlock::new(BasicBlockId::new(2));
    fallback.instructions.push(MirInstruction::Const {
        dst: ValueId::new(10),
        value: ConstValue::String("none".to_string()),
    });
    fallback.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(10)),
    });
    preview.blocks.insert(BasicBlockId::new(1), text_preview);
    preview.blocks.insert(BasicBlockId::new(2), fallback);

    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.preview/0".to_string(), preview);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(
        route.target_shape(),
        Some("generic_pure_string_body"),
        "reason={:?} blocker={:?}/{:?}",
        route.target_shape_reason(),
        route.target_shape_blocker_symbol(),
        route.target_shape_blocker_reason()
    );
    assert_eq!(route.proof(), "typed_global_call_generic_pure_string");
}
