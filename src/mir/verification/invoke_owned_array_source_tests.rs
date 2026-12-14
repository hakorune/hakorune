//! A counted function is proved by every source-bound final verify, and a
//! final verify that holds no root refuses it instead of passing it unproved.
use crate::mir::instruction::{
    CountedBoxInvokeOperation, CountedBoxTargetV1, FaultFrameMode, InvokeOperation, MapPlacementV1,
};
use crate::mir::{
    BasicBlock, BasicBlockId, ConstValue, EffectMask, FunctionSignature, MirFunction,
    MirInstruction as I, MirModule, MirType, MirVerifier, ValueId,
};

/// `local a = new ArrayBox() return 0`, with or without its Release.
fn counted_root(release: bool) -> MirModule {
    let mut main = MirFunction::new(
        FunctionSignature { name: "main".into(), params: vec![], return_type: MirType::Integer, effects: EffectMask::PURE },
        BasicBlockId::new(0),
    );
    main.next_value_id = 4;
    let (frame, array, zero) = (ValueId::new(1), ValueId::new(2), ValueId::new(3));
    let entry = main.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.add_instruction(I::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned });
    entry.set_terminator(I::Invoke {
        operation: InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted },
        fault_frame: frame, normal_landing: BasicBlockId::new(2), fault_landing: BasicBlockId::new(1),
    });
    let mut body = BasicBlock::new(BasicBlockId::new(2));
    body.add_instruction(I::InvokeNormalResult { invoke_block: BasicBlockId::new(0), dst: array });
    body.add_instruction(I::Const { dst: zero, value: ConstValue::Integer(0) });
    let mut exits = vec![(1, I::ReturnFault { fault_frame: frame })];
    if release {
        body.set_terminator(I::Invoke {
            operation: InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release {
                object: CountedBoxTargetV1::Array, value: array, nullable: false, end: Box::new([]),
            }),
            fault_frame: frame, normal_landing: BasicBlockId::new(6), fault_landing: BasicBlockId::new(7),
        });
        exits.extend([(6, I::Return { value: Some(zero) }), (7, I::ReturnFault { fault_frame: frame })]);
    } else {
        body.set_terminator(I::Return { value: Some(zero) });
    }
    main.add_block(body);
    for (id, exit) in exits {
        let mut block = BasicBlock::new(BasicBlockId::new(id));
        block.set_terminator(exit);
        main.add_block(block);
    }
    let mut module = MirModule::new("counted-source".into());
    module.add_function(main);
    module
}

fn text(errors: Vec<crate::mir::verification_types::VerificationError>) -> String {
    errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

#[test]
fn final_verify_without_root_refuses_a_counted_function_but_the_report_does_not() {
    for release in [true, false] {
        let module = counted_root(release);
        assert!(MirVerifier::new_strict().verify_module(&module).is_ok(), "pre-transform report");
        let issue = text(MirVerifier::new_strict().verify_module_with_finalized_root(&module, None).unwrap_err());
        assert!(issue.contains("[ownership/counted-source-missing] function=main"), "{issue}");
        let issue = text(MirVerifier::new_strict().verify_unrooted_counted_functions(&module).unwrap_err());
        assert!(issue.contains("[ownership/counted-source-missing] function=main"), "{issue}");
    }
}

#[test]
fn final_verify_without_root_passes_a_module_with_no_counted_function() {
    let mut main = MirFunction::new(
        FunctionSignature { name: "main".into(), params: vec![], return_type: MirType::Integer, effects: EffectMask::PURE },
        BasicBlockId::new(0),
    );
    main.next_value_id = 1;
    let entry = main.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.add_instruction(I::Const { dst: ValueId::new(0), value: ConstValue::Integer(0) });
    entry.set_terminator(I::Return { value: Some(ValueId::new(0)) });
    let mut module = MirModule::new("plain".into());
    module.add_function(main);
    assert!(MirVerifier::new_strict().verify_unrooted_counted_functions(&module).is_ok());
}
