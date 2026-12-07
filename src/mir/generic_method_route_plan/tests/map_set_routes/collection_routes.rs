use super::*;

#[test]
fn array_push_preserves_cold_core_route_across_receiver_origins() {
    for (case_name, construct_array, receiver, destination, item) in [
        (
            "records_direct_array_push_core_method_route",
            false,
            1,
            4,
            2,
        ),
        (
            "records_box_push_as_dynamic_array_append_route",
            false,
            2,
            5,
            3,
        ),
        (
            "records_runtime_data_arraybox_push_through_copy_as_cold_core_method_route",
            true,
            2,
            4,
            3,
        ),
    ] {
        println!("case: {case_name}");
        let mut function = make_function();
        let block = function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .expect("entry");
        if construct_array {
            block.add_instruction(MirInstruction::NewBox {
                dst: ValueId::new(1),
                target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
                args: vec![],
            });
        }
        if receiver == 2 {
            block.add_instruction(MirInstruction::Copy {
                dst: ValueId::new(2),
                src: ValueId::new(1),
            });
        }
        block.add_instruction(array_write(
            1,
            Some(destination),
            crate::mir::ArrayElementWriteKind::Push,
            receiver,
            None,
            item,
        ));

        refresh_function_generic_method_routes(&mut function);

        assert_eq!(function.metadata.generic_method_routes.len(), 1);
        let route = &function.metadata.generic_method_routes[0];
        assert_eq!(route.route_id(), "generic_method.push");
        assert_eq!(route.box_name(), "ArrayBox");
        assert_eq!(route.method(), "push");
        if !construct_array {
            assert_eq!(route.arity(), 1);
        }
        assert_eq!(route.receiver_origin_box(), Some("ArrayBox"));
        if receiver == 1 {
            assert_eq!(route.key_route(), None);
            assert_eq!(route.key_value(), None);
        }
        assert_eq!(route.route_kind(), GenericMethodRouteKind::ArrayAppendAny);
        assert_eq!(route.proof(), GenericMethodRouteProof::PushSurfacePolicy);
        let core_method = route.core_method().expect("ArrayPush carrier");
        assert_eq!(core_method.op, CoreMethodOp::ArrayPush);
        assert_eq!(
            core_method.lowering_tier,
            CoreMethodLoweringTier::ColdFallback
        );
        assert_eq!(
            route.return_shape(),
            Some(GenericMethodReturnShape::ScalarI64)
        );
        assert_eq!(route.value_demand(), GenericMethodValueDemand::WriteAny);
        assert_eq!(
            route.publication_policy(),
            Some(GenericMethodPublicationPolicy::NoPublication)
        );
    }
}

#[test]
fn records_runtime_data_arraybox_push_through_phi_flow_as_cold_core_method_route() {
    let mut function = make_function();
    let entry = function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry");
    entry.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
        args: vec![],
    });
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId::new(9),
        value: crate::mir::ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(9),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut then_block = BasicBlock::new(BasicBlockId::new(1));
    then_block.add_instruction(MirInstruction::Copy {
        dst: ValueId::new(2),
        src: ValueId::new(1),
    });
    then_block.set_terminator(MirInstruction::Jump {
        target: BasicBlockId::new(3),
        edge_args: None,
    });

    let mut else_block = BasicBlock::new(BasicBlockId::new(2));
    else_block.add_instruction(MirInstruction::Copy {
        dst: ValueId::new(3),
        src: ValueId::new(1),
    });
    else_block.set_terminator(MirInstruction::Jump {
        target: BasicBlockId::new(3),
        edge_args: None,
    });

    let mut merge_block = BasicBlock::new(BasicBlockId::new(3));
    merge_block.add_instruction(MirInstruction::Phi {
        dst: ValueId::new(4),
        inputs: vec![
            (BasicBlockId::new(1), ValueId::new(2)),
            (BasicBlockId::new(2), ValueId::new(3)),
        ],
        type_hint: Some(MirType::Box("ArrayBox".to_string())),
    });
    merge_block.add_instruction(array_write(
        1,
        Some(6),
        crate::mir::ArrayElementWriteKind::Push,
        4,
        None,
        5,
    ));
    function.blocks.insert(BasicBlockId::new(1), then_block);
    function.blocks.insert(BasicBlockId::new(2), else_block);
    function.blocks.insert(BasicBlockId::new(3), merge_block);

    refresh_function_generic_method_routes(&mut function);

    assert_eq!(function.metadata.generic_method_routes.len(), 1);
    let route = &function.metadata.generic_method_routes[0];
    assert_eq!(route.route_id(), "generic_method.push");
    assert_eq!(route.box_name(), "ArrayBox");
    assert_eq!(route.method(), "push");
    assert_eq!(route.receiver_origin_box(), Some("ArrayBox"));
    assert_eq!(route.route_kind(), GenericMethodRouteKind::ArrayAppendAny);
    assert_eq!(route.proof(), GenericMethodRouteProof::PushSurfacePolicy);
    let core_method = route
        .core_method()
        .expect("RuntimeDataBox Array PHI-origin push core method op");
    assert_eq!(core_method.op, CoreMethodOp::ArrayPush);
    assert_eq!(
        core_method.lowering_tier,
        CoreMethodLoweringTier::ColdFallback
    );
    assert_eq!(
        route.return_shape(),
        Some(GenericMethodReturnShape::ScalarI64)
    );
    assert_eq!(route.value_demand(), GenericMethodValueDemand::WriteAny);
    assert_eq!(
        route.publication_policy(),
        Some(GenericMethodPublicationPolicy::NoPublication)
    );
}

#[test]
fn rejects_mapbox_set_with_non_alias_redundant_receiver_arg() {
    let mut function = make_function();
    let block = function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry");
    block.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    block.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(2),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    block.add_instruction(MirInstruction::Copy {
        dst: ValueId::new(3),
        src: ValueId::new(1),
    });
    block.add_instruction(MirInstruction::Const {
        dst: ValueId::new(4),
        value: crate::mir::ConstValue::String("id".to_string()),
    });
    block.add_instruction(MirInstruction::Const {
        dst: ValueId::new(5),
        value: crate::mir::ConstValue::Integer(7),
    });
    block.add_instruction(method_call(Some(6), "MapBox", "set", 3, vec![2, 4, 5]));

    refresh_function_generic_method_routes(&mut function);

    assert!(function.metadata.generic_method_routes.is_empty());
}

#[test]
fn records_i64_const_key_route() {
    let mut function = make_function();
    let block = function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry");
    block.add_instruction(MirInstruction::Const {
        dst: ValueId::new(1),
        value: crate::mir::ConstValue::Integer(-1),
    });
    block.add_instruction(MirInstruction::Copy {
        dst: ValueId::new(2),
        src: ValueId::new(1),
    });
    block.add_instruction(array_write(
        1,
        Some(4),
        crate::mir::ArrayElementWriteKind::Set,
        3,
        Some(2),
        1,
    ));

    refresh_function_generic_method_routes(&mut function);

    assert_eq!(function.metadata.generic_method_routes.len(), 1);
    assert_eq!(
        function.metadata.generic_method_routes[0].key_route(),
        Some(GenericMethodKeyRoute::I64Const)
    );
}
