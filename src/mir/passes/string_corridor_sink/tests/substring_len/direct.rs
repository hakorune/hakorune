use super::super::*;


#[test]
fn single_use_substring_length_rewrites_with_or_without_copy_chain() {
    for (
        case_name,
        module_name,
        receiver_box,
        aliases,
        length_value,
        expected_rewritten,
        check_instruction_spans,
    ) in [
        (
            "rewrites_single_use_substring_length_chain_to_direct_extern",
            "substring_len",
            "StringBox",
            &[][..],
            ValueId(4),
            1,
            true,
        ),
        (
            "rewrites_runtime_data_substring_length_chain_through_copy_chain",
            "substring_len_runtime_data",
            "RuntimeDataBox",
            &[ValueId(4), ValueId(5)],
            ValueId(6),
            3,
            false,
        ),
    ] {
        println!("case: {case_name}");
        let mut module = MirModule::new(module_name.to_string());
        let mut function = crate::mir::test_support::pure_function(
            "main".to_string(),
            vec![
                MirType::Box(receiver_box.to_string()),
                MirType::Integer,
                MirType::Integer,
            ],
            MirType::Integer,
        );
        let block = function.blocks.get_mut(&BasicBlockId(0)).expect("entry");

        block.add_instruction(method_call(
            ValueId(3),
            ValueId(0),
            receiver_box,
            "substring",
            vec![ValueId(1), ValueId(2)],
            MirType::Box(receiver_box.to_string()),
        ));
        let mut length_receiver = ValueId(3);
        for &alias in aliases {
            block.add_instruction(MirInstruction::Copy {
                src: length_receiver,
                dst: alias,
            });
            length_receiver = alias;
        }
        block.add_instruction(method_call(
            length_value,
            length_receiver,
            receiver_box,
            "length",
            vec![],
            MirType::Integer,
        ));
        block.set_terminator(MirInstruction::Return {
            value: Some(length_value),
        });

        function
            .metadata
            .value_types
            .insert(ValueId(3), MirType::Box(receiver_box.to_string()));
        for &alias in aliases {
            function
                .metadata
                .value_types
                .insert(alias, MirType::Box(receiver_box.to_string()));
        }
        function
            .metadata
            .value_types
            .insert(length_value, MirType::Integer);
        // Finalized diagnostic origin callers; the kept length result keeps
        // its own row through the rewrite.
        for value in [ValueId(3), length_value] {
            function
                .metadata
                .value_origin_callers
                .insert(value, format!("origin-of-{}", value.0));
        }
        module.add_function(function);

        let rewritten: usize = module
            .functions
            .values_mut()
            .map(apply_string_corridor_pre_dce_transforms)
            .sum();
        assert_eq!(rewritten, expected_rewritten);

        let function = module.get_function("main").expect("main");
        // The removal follow-up keeps the caller rows in step with the value
        // types: the direct rewrite deletes both rows of its inner result.
        assert_eq!(
            function.metadata.value_origin_callers.contains_key(&ValueId(3)),
            function.metadata.value_types.contains_key(&ValueId(3))
        );
        if aliases.is_empty() {
            assert_eq!(function.metadata.value_origin_callers.get(&ValueId(3)), None);
        }
        assert_eq!(
            function.metadata.value_origin_callers.get(&length_value),
            Some(&format!("origin-of-{}", length_value.0))
        );
        let block = function.blocks.get(&BasicBlockId(0)).expect("entry");
        if check_instruction_spans {
            assert_eq!(block.instructions.len(), block.instruction_spans.len());
        }
        assert_eq!(block.instructions.len(), 1);
        assert!(
            is_extern_call(
                &block.instructions[0],
                length_value,
                SUBSTRING_LEN_EXTERN,
                &[ValueId(0), ValueId(1), ValueId(2)],
                Some(EffectMask::PURE),
            ),
            "expected direct extern rewrite, got {:?}",
            block.instructions[0]
        );
    }
}

#[test]
fn keeps_substring_when_result_has_multiple_uses() {
    let mut module = MirModule::new("substring_len_multiuse".to_string());
    let mut function = crate::mir::test_support::pure_function(
        "main".to_string(),
        vec![
            MirType::Box("StringBox".to_string()),
            MirType::Integer,
            MirType::Integer,
        ],
        MirType::Integer,
    );
    let block = function.blocks.get_mut(&BasicBlockId(0)).expect("entry");

    block.add_instruction(method_call(
        ValueId(3),
        ValueId(0),
        "StringBox",
        "substring",
        vec![ValueId(1), ValueId(2)],
        MirType::Box("StringBox".to_string()),
    ));
    block.add_instruction(method_call(
        ValueId(4),
        ValueId(3),
        "StringBox",
        "length",
        vec![],
        MirType::Integer,
    ));
    block.add_instruction(method_call(
        ValueId(5),
        ValueId(3),
        "StringBox",
        "length",
        vec![],
        MirType::Integer,
    ));
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId(4)),
    });

    function
        .metadata
        .value_types
        .insert(ValueId(3), MirType::Box("StringBox".to_string()));
    function
        .metadata
        .value_types
        .insert(ValueId(4), MirType::Integer);
    function
        .metadata
        .value_types
        .insert(ValueId(5), MirType::Integer);
    module.add_function(function);

    let rewritten: usize = module
        .functions
        .values_mut()
        .map(apply_string_corridor_pre_dce_transforms)
        .sum();
    assert_eq!(rewritten, 1);
}
