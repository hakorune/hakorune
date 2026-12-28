//! Source lifecycle contracts over the shared ownership test fixtures.
use super::*;

/// One Home: NewBox, Birth, a published alias, one End on Normal and the
/// matching Reclaim on the Birth Fault edge. Block 4 is the Fault End.
fn new_home_fixture() -> (MirFunction, hakorune_mir_defs::CanonicalObjectIdV1) {
    use crate::mir::instruction::{BirthInvokeV1, InvokeOperation};
    let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let (mut function, _) = function(&[], 9);
    function.signature.return_type = MirType::Void;
    function.get_block_mut(bb(0)).unwrap().add_instruction(MirInstruction::FaultFrameEnter {
        dst: value(9), mode: crate::mir::instruction::FaultFrameMode::RootOwned,
    });
    invoke(&mut function, 0, InvokeOperation::NewBox { object }, 1, 2);
    let normal = function.get_block_mut(bb(1)).unwrap();
    normal.add_instruction(MirInstruction::InvokeNormalResult { invoke_block: bb(0), dst: value(10) });
    normal.set_terminator(MirInstruction::Invoke {
        operation: InvokeOperation::Birth(BirthInvokeV1::from_value_arguments(
            hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor("Pair", 0), value(10), vec![], EffectMask::PURE)),
        fault_frame: value(9), normal_landing: bb(3), fault_landing: bb(4),
    });
    let normal = function.get_block_mut(bb(3)).unwrap();
    normal.add_instruction(MirInstruction::Copy { dst: value(11), src: value(10) });
    normal.set_terminator(MirInstruction::Invoke {
        operation: InvokeOperation::HomeRelease { object, value: value(11) }, fault_frame: value(9), normal_landing: bb(5), fault_landing: bb(6),
    });
    invoke(&mut function, 4, InvokeOperation::ReclaimUnpublished { object, value: value(10) }, 7, 8);
    for id in [2, 5, 6, 7, 8] {
        function.get_block_mut(bb(id)).unwrap().set_terminator(MirInstruction::Return { value: None });
    }
    (function, object)
}

#[test]
fn new_home_alias_ends_once_across_normal_and_fault_edges() {
    use crate::mir::instruction::InvokeOperation;
    let (mut function, object) = new_home_fixture();
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner), vec![], FunctionResultOwnershipV1::None)
        .with_source_aliases([(value(11), value(10))].into_iter().collect());
    assert!(verify_ownership_ssa_v1(&function, &abi).is_ok());
    let mut same_edge = function.clone();
    if let Some(MirInstruction::Invoke { fault_landing, .. }) = &mut same_edge.get_block_mut(bb(1)).unwrap().terminator {
        *fault_landing = bb(3);
    }
    assert!(matches!(verify_ownership_ssa_v1(&same_edge, &abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    let mut wrong_fault_end = function.clone();
    invoke(&mut wrong_fault_end, 4, InvokeOperation::HomeRelease { object, value: value(10) }, 7, 8);
    assert!(matches!(verify_ownership_ssa_v1(&wrong_fault_end, &abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    let mut scalar_end = function.clone();
    invoke(&mut scalar_end, 3, InvokeOperation::HomeRelease { object, value: value(9) }, 5, 6);
    assert!(matches!(verify_ownership_ssa_v1(&scalar_end, &abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    let mut escaped = function.clone();
    escaped.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::Store { value: value(11), ptr: value(9) });
    assert!(matches!(verify_ownership_ssa_v1(&escaped, &abi), Err(OwnershipSsaErrorV1::UnsupportedManagedInstruction { .. })));
    invoke(&mut function, 5, InvokeOperation::HomeRelease { object, value: value(10) }, 6, 8);
    assert!(matches!(verify_ownership_ssa_v1(&function, &abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    // A take parameter starts as a published object; no synthetic allocation.
    let (mut entry, _) = self::function(&[MirOwnershipKindV1::Owned], 3);
    let parameter = entry.params[0];
    let entry_abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner),
        vec![MirOwnershipKindV1::Owned], FunctionResultOwnershipV1::None)
        .with_source_owned_parameters([(parameter, object)].into_iter().collect());
    entry.get_block_mut(bb(0)).unwrap().add_instruction(MirInstruction::FaultFrameEnter {
        dst: value(9), mode: crate::mir::instruction::FaultFrameMode::RootOwned,
    });
    invoke(&mut entry, 0, InvokeOperation::HomeRelease { object, value: parameter }, 1, 2);
    for block in [1, 2] { entry.get_block_mut(bb(block)).unwrap().set_terminator(MirInstruction::Return { value: None }); }
    assert!(verify_ownership_ssa_v1(&entry, &entry_abi).is_ok());
    let target = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Consumer", "run", 1);
    let call_abi = entry_abi.clone().with_source_call_takes([(target.clone(), [(0, object)].into_iter().collect())].into_iter().collect());
    let mut caller = entry.clone();
    invoke(&mut caller, 0, InvokeOperation::Call {
            call: crate::mir::definitions::call_unified::MirCall::global(None, target.canonical_global_target_v1().unwrap(), vec![parameter]),
            result: crate::mir::instruction::InvokeCallResultKind::I64,
        }, 1, 2);
    assert!(verify_ownership_ssa_v1(&caller, &call_abi).is_ok());
    let r = verify_ownership_ssa_v1(&caller, &entry_abi);
    assert!(matches!(r, Err(OwnershipSsaErrorV1::ManagedCallOwnershipUnsupported { .. })), "a call without a declared take cannot move the parameter: {r:?}");
    // Entry transfer consumes on Fault as well: the caller cannot End again.
    invoke(&mut caller, 2, InvokeOperation::HomeRelease { object, value: parameter }, 1, 1);
    let r = verify_ownership_ssa_v1(&caller, &call_abi);
    assert!(matches!(r, Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })), "a moved parameter cannot be Ended on the Fault edge: {r:?}");
    let missing_class = entry_abi.clone().with_source_owned_parameters(Default::default());
    assert!(matches!(verify_ownership_ssa_v1(&entry, &missing_class), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    let mut wrong_class = entry.clone();
    if let Some(MirInstruction::Invoke { operation: InvokeOperation::HomeRelease { object, .. }, .. }) =
        &mut wrong_class.get_block_mut(bb(0)).unwrap().terminator {
        *object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    }
    assert!(matches!(verify_ownership_ssa_v1(&wrong_class, &entry_abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    entry.get_block_mut(bb(0)).unwrap().set_terminator(MirInstruction::Return { value: None });
    entry.blocks.retain(|id, _| *id == bb(0));
    assert!(matches!(verify_ownership_ssa_v1(&entry, &entry_abi), Err(OwnershipSsaErrorV1::MissingDispositionAtExit { .. })));

}

/// Hand-assembled MIR (not the real pipeline): the verifier admits a published object into a Birth only through a declared `take` ordinal; the permission is
/// the declared ordinal, a single transfer, and nothing may End the same value twice.
#[test]
fn hand_assembled_birth_take_permission_is_the_declared_ordinal_only() {
    use crate::mir::instruction::{BirthArgumentV1, BirthInvokeV1, InvokeOperation};
    let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let holder = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    let key = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor("Holder", 1);
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let (mut function, _) = self::function(&[MirOwnershipKindV1::Owned], 9);
    let parameter = function.params[0];
    let base_abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner),
        vec![MirOwnershipKindV1::Owned], FunctionResultOwnershipV1::None)
        .with_source_owned_parameters([(parameter, object)].into_iter().collect())
        .with_source_aliases([(value(11), value(10))].into_iter().collect());
    function.get_block_mut(bb(0)).unwrap().add_instruction(MirInstruction::FaultFrameEnter {
        dst: value(9), mode: crate::mir::instruction::FaultFrameMode::RootOwned,
    });
    invoke(&mut function, 0, InvokeOperation::NewBox { object: holder }, 1, 2);
    function.get_block_mut(bb(1)).unwrap().add_instruction(MirInstruction::InvokeNormalResult { invoke_block: bb(0), dst: value(10) });
    invoke(&mut function, 1, InvokeOperation::Birth(BirthInvokeV1 {
        key: key.clone(), receiver: value(10), arguments: vec![BirthArgumentV1::Value(parameter)].into_boxed_slice(),
        effects: EffectMask::PURE,
    }), 3, 4);
    // Normal: the holder (which owns the moved object through its field) is Ended once.
    function.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::Copy { dst: value(11), src: value(10) });
    invoke(&mut function, 3, InvokeOperation::HomeRelease { object: holder, value: value(11) }, 5, 6);
    // Birth Fault: the unpublished holder is reclaimed and the caller-owned actual is Ended.
    invoke(&mut function, 4, InvokeOperation::ReclaimUnpublished { object: holder, value: value(10) }, 7, 7);
    invoke(&mut function, 7, InvokeOperation::HomeRelease { object, value: parameter }, 8, 8);
    // The allocation Fault precedes any move: the caller still owns the actual and Ends it.
    invoke(&mut function, 2, InvokeOperation::HomeRelease { object, value: parameter }, 5, 6);
    for id in [5, 6, 8] {
        function.get_block_mut(bb(id)).unwrap().set_terminator(MirInstruction::Return { value: None });
    }
    let take_abi = base_abi.clone().with_source_birth_takes([(key.clone(), [0u32].into_iter().collect())].into_iter().collect());
    let accepted = verify_ownership_ssa_v1(&function, &take_abi);
    // The declared `take` ordinal admits the transfer; without the declaration it is refused.
    assert!(accepted.is_ok(), "declared take must admit the transfer: {accepted:?}");
    assert!(matches!(verify_ownership_ssa_v1(&function, &base_abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })),
        "an undeclared formal gets no take permission");
    let wrong_ordinal = base_abi.clone().with_source_birth_takes([(key.clone(), [1u32].into_iter().collect())].into_iter().collect());
    assert!(matches!(verify_ownership_ssa_v1(&function, &wrong_ordinal), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })),
        "a take on another ordinal does not cover this formal");
    // Ending the moved value again on the Normal path is a double End.
    let mut double_end = function.clone();
    invoke(&mut double_end, 5, InvokeOperation::HomeRelease { object, value: parameter }, 6, 6);
    assert!(matches!(verify_ownership_ssa_v1(&double_end, &take_abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })), "a moved value cannot be Ended again");
    // The same value in two take positions is moved twice.
    let mut twice = function.clone();
    if let Some(MirInstruction::Invoke { operation: InvokeOperation::Birth(row), .. }) = &mut twice.get_block_mut(bb(1)).unwrap().terminator {
        row.arguments = vec![BirthArgumentV1::Value(parameter), BirthArgumentV1::Value(parameter)].into_boxed_slice();
    }
    let both = base_abi.with_source_birth_takes([(key, [0u32, 1].into_iter().collect())].into_iter().collect());
    assert!(matches!(verify_ownership_ssa_v1(&twice, &both), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })), "one value cannot be taken twice");
}

/// The published-MIR check derives its own aliases and publication from the
/// NewBox, Birth and Copy instructions: no generator type feeds it. A Fault
/// End that is missing or doubled, or a Normal End that is missing, is refused
/// on the hand-assembled MIR; the unmodified MIR passes.
#[test]
fn published_homes_derive_their_inputs_and_refuse_a_missing_or_doubled_end() {
    use crate::mir::instruction::InvokeOperation;
    use super::published_homes::{verify_published_object_homes_v1 as check, PublishedHomeVerdictV1 as Verdict};
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let (births, calls) = (Default::default(), Default::default());
    let (function, object) = new_home_fixture();
    assert_eq!(check(&function, owner, &births, &calls, None), Ok(Verdict::Verified));

    let mut missing_fault_end = function.clone();
    missing_fault_end.get_block_mut(bb(4)).unwrap().set_terminator(MirInstruction::Return { value: None });
    missing_fault_end.blocks.retain(|id, _| *id != bb(7) && *id != bb(8));
    assert!(matches!(check(&missing_fault_end, owner, &births, &calls, None), Err(OwnershipSsaErrorV1::MissingDispositionAtExit { .. })));

    let mut doubled_fault_end = function.clone();
    invoke(&mut doubled_fault_end, 7, InvokeOperation::ReclaimUnpublished { object, value: value(10) }, 8, 8);
    assert!(matches!(check(&doubled_fault_end, owner, &births, &calls, None), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));

    let mut missing_normal_end = function.clone();
    missing_normal_end.get_block_mut(bb(3)).unwrap().set_terminator(MirInstruction::Return { value: None });
    missing_normal_end.blocks.retain(|id, _| *id != bb(5) && *id != bb(6));
    assert!(matches!(check(&missing_normal_end, owner, &births, &calls, None), Err(OwnershipSsaErrorV1::MissingDispositionAtExit { .. })));

    // No claim is made about a function the verifier cannot model.
    let mut float_parameter = function.clone();
    float_parameter.signature.params.push(MirType::Float);
    assert_eq!(check(&float_parameter, owner, &births, &calls, None), Ok(Verdict::OutsideModel));
    // A Home with a second copy (a read temporary) cannot be derived uniquely.
    let mut second_copy = function.clone();
    second_copy.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::Copy { dst: value(12), src: value(10) });
    assert_eq!(check(&second_copy, owner, &births, &calls, None), Ok(Verdict::OutsideModel));
    let (without_home, _) = self::function(&[], 2);
    assert_eq!(check(&without_home, owner, &births, &calls, None), Ok(Verdict::NoHomes));
}

/// The public field declaration and a closed read interval grant a view, not
/// an owner. No generator descriptor or value_types hint participates.
#[test]
fn raw_child_view_requires_public_nonnullable_field_and_closed_live_interval() {
    use crate::mir::function::{CanonicalObjectDefinitionV1, ObjectDestructionDispositionV1, UserBoxFieldDecl};
    use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let parent = CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let child = CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    let child_field = CanonicalFieldRefV1::from_declaration_ordinal(parent, 0).unwrap();
    let scalar_field = CanonicalFieldRefV1::from_declaration_ordinal(child, 0).unwrap();
    let module = |declared: &str, weak: bool, scalar: &str| {
        let mut module = crate::mir::MirModule::new("borrow_interval".into());
        let definitions = [("Pair", "child", declared, weak), ("Leaf", "value", scalar, false)]
            .into_iter().map(|(class, name, declared, is_weak)| {
                let fields = vec![UserBoxFieldDecl { name: name.into(), declared_type_name: Some(declared.into()), is_weak }];
                module.metadata.user_box_decls.insert(class.into(), vec![name.into()]);
                module.metadata.user_box_field_decls.insert(class.into(), fields.clone());
                CanonicalObjectDefinitionV1::from_source_declaration(class.into(), fields.into_boxed_slice(),
                    Ok(()), ObjectDestructionDispositionV1::NUMERIC_NO_HOOK, Box::new([]))
            }).collect::<Vec<_>>();
        module.install_object_definitions_preflighted(definitions.into_boxed_slice());
        module.metadata.canonical_object_membership = Some([
            ("Pair".into(), parent), ("Leaf".into(), child),
        ].into_iter().collect());
        module.validate_object_definition_membership().unwrap();
        module
    };
    let (mut original, _) = new_home_fixture();
    original.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::ObjectFieldGet {
        dst: value(12), base: value(11), field: child_field,
    });
    original.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::ObjectFieldGet {
        dst: value(13), base: value(12), field: scalar_field,
    });
    let abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner), vec![], FunctionResultOwnershipV1::None)
        .with_source_aliases([(value(11), value(10))].into_iter().collect());
    // The End of a Pair ends its child field first.
    original.add_block(BasicBlock::new(bb(12)));
    let home_end = original.get_block_mut(bb(3)).unwrap().terminator.clone().unwrap();
    original.get_block_mut(bb(12)).unwrap().set_terminator(home_end);
    invoke(&mut original, 3, crate::mir::instruction::InvokeOperation::OwnedObjectFieldRelease {
        field: child_field, base: value(11), child,
    }, 12, 12);
    assert!(matches!(verify_ownership_ssa_v1(&original, &abi), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })),
        "an absent module cannot grant a child type");
    let valid = module("Leaf", false, "i64");
    assert!(super::super::verify_ownership_ssa_with_module_v1(&original, &abi, &valid).is_ok());
    for bad in [module("Leaf?", false, "i64"), module("Leaf", true, "i64"),
        module("Leaf", false, "String"), module("Leaf", false, "ArrayBox")] {
        assert!(matches!(super::super::verify_ownership_ssa_with_module_v1(&original, &abi, &bad),
            Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { .. })));
    }
    let mut bad_membership = valid.clone();
    bad_membership.metadata.canonical_object_membership = None;
    assert!(super::super::verify_ownership_ssa_with_module_v1(&original, &abi, &bad_membership).is_err());
    for mutation in 0..6 {
        let mut changed = original.clone();
        let body = &mut changed.get_block_mut(bb(3)).unwrap().instructions;
        match mutation {
            0 => body[2] = MirInstruction::ObjectFieldGet { dst: value(13), base: value(12), field: child_field },
            1 => body.push(MirInstruction::Copy { dst: value(14), src: value(12) }),
            2 => body.push(MirInstruction::Const { dst: value(12), value: crate::mir::ConstValue::Integer(0) }),
            3 => body.swap(1, 2),
            4 => body.insert(2, MirInstruction::Store { value: value(9), ptr: value(9) }),
            5 => {
                let read = body.remove(2);
                changed.get_block_mut(bb(5)).unwrap().add_instruction(read);
            }
            _ => unreachable!(),
        }
        assert!(super::super::verify_ownership_ssa_with_module_v1(&changed, &abi, &valid).is_err(),
            "invalid field view mutation {mutation}");
    }
    let mut after_end = original.clone();
    after_end.get_block_mut(bb(5)).unwrap().add_instruction(MirInstruction::ObjectFieldGet {
        dst: value(14), base: value(12), field: scalar_field,
    });
    assert!(super::super::verify_ownership_ssa_with_module_v1(&after_end, &abi, &valid).is_err(),
        "a released parent's child cannot be read on its continuation");
    let mut parameter_clash = original.clone();
    parameter_clash.params.push(value(12));
    parameter_clash.signature.params.push(MirType::Integer);
    let parameter_abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner),
        vec![MirOwnershipKindV1::None], FunctionResultOwnershipV1::None)
        .with_source_aliases([(value(11), value(10))].into_iter().collect());
    assert!(super::super::verify_ownership_ssa_with_module_v1(&parameter_clash, &parameter_abi, &valid).is_err(),
        "a borrowed view cannot redefine a parameter");
}

/// Object ownership delegates Text only for the same source module image.
/// Affine String End checks remain in the mandatory independent String tests.
#[test]
fn source_module_text_domain_requires_the_bound_function_and_verified_carrier_uses() {
    use crate::mir::instruction::{InvokeOperation as Op, StringInvokeOperand as Text, StringInvokeOperation as StringOp};
    let (mut function, _) = function(&[], 5);
    function.signature.return_type = MirType::Void;
    function.get_block_mut(bb(0)).unwrap().add_instruction(MirInstruction::FaultFrameEnter {
        dst: value(9), mode: crate::mir::instruction::FaultFrameMode::RootOwned,
    });
    invoke(&mut function, 0, Op::String(StringOp::Add {
        left: Text::StaticText { utf8: "a".into() }, right: Text::StaticText { utf8: "b".into() },
    }), 1, 2);
    function.get_block_mut(bb(1)).unwrap().add_instruction(MirInstruction::InvokeNormalResult {
        invoke_block: bb(0), dst: value(10),
    });
    invoke(&mut function, 1, Op::String(StringOp::End { value: value(10) }), 3, 4);
    for block in [2, 3, 4] {
        function.get_block_mut(bb(block)).unwrap().set_terminator(MirInstruction::Return { value: None });
    }
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner), vec![], FunctionResultOwnershipV1::None);
    assert!(matches!(verify_ownership_ssa_v1(&function, &abi), Err(OwnershipSsaErrorV1::InvalidAcquisition { .. })));
    let name = function.signature.name.clone();
    let mut module = crate::mir::MirModule::new("object-domain".into());
    module.functions.insert(name.clone(), function);
    let function = &module.functions[&name];
    assert!(super::super::verify_ownership_ssa_with_module_v1(function, &abi, &module).is_ok());
    let foreign = function.clone();
    assert!(matches!(super::super::verify_ownership_ssa_with_module_v1(&foreign, &abi, &module),
        Err(OwnershipSsaErrorV1::InvalidAcquisition { .. })));
    let function = module.functions.get_mut(&name).unwrap();
    if let Some(MirInstruction::Invoke { normal_landing, .. }) = &mut function.get_block_mut(bb(0)).unwrap().terminator {
        *normal_landing = bb(3);
    }
    assert!(matches!(super::super::verify_ownership_ssa_with_module_v1(&module.functions[&name], &abi, &module),
        Err(OwnershipSsaErrorV1::InvalidAcquisition { .. })));
    let function = module.functions.get_mut(&name).unwrap();
    invoke(function, 0, Op::DynamicCarrierSubI64 { carrier: value(7), rhs: value(8) }, 1, 2);
    assert!(matches!(verify_ownership_ssa_v1(function, &abi),
        Err(OwnershipSsaErrorV1::InvalidAcquisition { .. })));
    // The module verifier still rejects a carrier operation with invented operands.
    let errors = crate::mir::MirVerifier::new_strict().verify_module(&module).unwrap_err();
    for missing in [value(7), value(8)] {
        assert!(errors.iter().any(|error| matches!(error,
            crate::mir::verification_types::VerificationError::UndefinedValue { value, block, .. }
                if *value == missing && *block == bb(0)
        )), "{errors:?}");
    }
}

/// The final judgment makes a held Home a proven violation only when the
/// finished ledger lends the function's owner and no use can hand the Home
/// on. Every other walk result, and a function without a lent owner, makes
/// no claim: VR-2a turns only a proven missing End into a failure.
#[test]
fn proven_exit_violation_needs_a_lent_owner_and_an_unhanded_home() {
    use crate::mir::instruction::InvokeOperation;
    use crate::mir::verification::ownership_coverage::{ExitOwnershipRowV1, ExitOwnershipRowsV1};
    use crate::mir::verification_types::VerificationError as E;
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let judge = |function: &MirFunction, lent: bool| {
        let name = function.signature.name.clone();
        let mut module = crate::mir::MirModule::new("vr-2a".into());
        module.functions.insert(name.clone(), function.clone());
        let rows: ExitOwnershipRowsV1 = if lent {
            [(name, ExitOwnershipRowV1 { owner, birth_takes: None, take: None, exits: Ok(()) })].into_iter().collect()
        } else {
            Default::default()
        };
        crate::mir::verification::proven_object_exit_violations(&module, &rows, false)
    };
    let (function, object) = new_home_fixture();
    assert_eq!(judge(&function, true), Ok(()));

    let mut missing_normal_end = function.clone();
    missing_normal_end.get_block_mut(bb(3)).unwrap().set_terminator(MirInstruction::Return { value: None });
    missing_normal_end.blocks.retain(|id, _| *id != bb(5) && *id != bb(6));
    let errors = judge(&missing_normal_end, true).unwrap_err();
    assert!(matches!(errors.as_slice(), [E::ProvenOwnershipViolation { fault: false, exit, acquired, .. }]
        if *exit == bb(3) && *acquired == bb(0)), "{errors:?}");
    assert_eq!(judge(&missing_normal_end, false), Ok(()), "no lent owner, no claim");

    let mut missing_fault_end = function.clone();
    missing_fault_end.get_block_mut(bb(4)).unwrap().set_terminator(MirInstruction::ReturnFault { fault_frame: value(9) });
    missing_fault_end.blocks.retain(|id, _| *id != bb(7) && *id != bb(8));
    let errors = judge(&missing_fault_end, true).unwrap_err();
    assert!(matches!(errors.as_slice(), [E::ProvenOwnershipViolation { fault: true, exit, .. }] if *exit == bb(4)), "{errors:?}");

    // A doubled End, a call that might take the Home, a second Copy and an
    // unmodelled parameter are not proven missing Ends.
    let mut doubled_fault_end = function.clone();
    invoke(&mut doubled_fault_end, 7, InvokeOperation::ReclaimUnpublished { object, value: value(10) }, 8, 8);
    assert_eq!(judge(&doubled_fault_end, true), Ok(()));
    let mut handed = missing_normal_end.clone();
    let target = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Consumer", "run", 1);
    invoke(&mut handed, 3, InvokeOperation::Call {
        call: crate::mir::definitions::call_unified::MirCall::global(None, target.canonical_global_target_v1().unwrap(), vec![value(11)]),
        result: crate::mir::instruction::InvokeCallResultKind::I64,
    }, 5, 6);
    for id in [5, 6] {
        handed.add_block(crate::mir::BasicBlock::new(bb(id)));
        handed.get_block_mut(bb(id)).unwrap().set_terminator(MirInstruction::Return { value: None });
    }
    assert_eq!(judge(&handed, true), Ok(()));
    let mut second_copy = missing_normal_end.clone();
    second_copy.get_block_mut(bb(3)).unwrap().add_instruction(MirInstruction::Copy { dst: value(12), src: value(10) });
    assert_eq!(judge(&second_copy, true), Ok(()));
    let mut float_parameter = missing_normal_end.clone();
    float_parameter.signature.params.push(MirType::Float);
    assert_eq!(judge(&float_parameter, true), Ok(()));
}

/// An ordinary `take` moves the actual when the call is reached, on Normal
/// and Fault alike. A missing declaration, a shifted ordinal, another object,
/// the same share passed twice, a receiver counted as an argument, an End
/// after the moving call, and a receiver that keeps its owned parameter are
/// refused by the walk; the final judgment turns none of them into a proven
/// violation, since no owned parameter is a NewBox Home.
#[test]
fn ordinary_take_moves_at_the_call_and_refuses_shifted_or_doubled_shares() {
    use crate::mir::definitions::call_unified::MirCall;
    use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
    use crate::mir::verification::ownership_coverage::{ExitOwnershipRowV1, FinalTakeFrameV1, FinalTakeSupplyV1};
    let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let other = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let one = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Consumer", "run", 1);
    let two = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Consumer", "pair", 2);
    let caller_with = |args: Vec<ValueId>, key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1| {
        let (mut function, _) = self::function(&[MirOwnershipKindV1::Owned], 3);
        function.signature.return_type = MirType::Void;
        function.get_block_mut(bb(0)).unwrap().add_instruction(MirInstruction::FaultFrameEnter {
            dst: value(9), mode: crate::mir::instruction::FaultFrameMode::RootOwned,
        });
        let args = args.into_iter().map(|arg| if arg == value(0) { function.params[0] } else { arg }).collect();
        invoke(&mut function, 0, InvokeOperation::Call {
            call: MirCall::global(None, key.canonical_global_target_v1().unwrap(), args),
            result: InvokeCallResultKind::I64,
        }, 1, 2);
        for id in [1, 2] {
            function.get_block_mut(bb(id)).unwrap().set_terminator(MirInstruction::Return { value: None });
        }
        function
    };
    let abi = |function: &MirFunction, takes: Vec<(hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, Vec<(u32, hakorune_mir_defs::CanonicalObjectIdV1)>)>| {
        OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner), vec![MirOwnershipKindV1::Owned], FunctionResultOwnershipV1::None)
            .with_source_owned_parameters([(function.params[0], object)].into_iter().collect())
            .with_source_call_takes(takes.into_iter().map(|(key, rows)| (key, rows.into_iter().collect())).collect())
    };
    let caller = caller_with(vec![value(0)], &one);
    assert!(verify_ownership_ssa_v1(&caller, &abi(&caller, vec![(one.clone(), vec![(0, object)])])).is_ok());
    for (takes, case) in [
        (vec![], "missing declaration"),
        (vec![(one.clone(), vec![(1, object)])], "shifted ordinal"),
        (vec![(one.clone(), vec![(0, other)])], "another object"),
    ] {
        assert!(verify_ownership_ssa_v1(&caller, &abi(&caller, takes)).is_err(), "{case}");
    }
    let twice = caller_with(vec![value(0), value(0)], &two);
    assert!(verify_ownership_ssa_v1(&twice, &abi(&twice, vec![(two.clone(), vec![(0, object), (1, object)])])).is_err(),
        "the same share cannot be taken twice");
    let mut fault_end = caller.clone();
    let parameter = fault_end.params[0];
    invoke(&mut fault_end, 2, InvokeOperation::HomeRelease { object, value: parameter }, 1, 1);
    assert!(verify_ownership_ssa_v1(&fault_end, &abi(&fault_end, vec![(one.clone(), vec![(0, object)])])).is_err(),
        "the moving call already took the share on Fault");
    let instance = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Consumer", "keep", 0);
    let mut receiver_call = caller.clone();
    let parameter = receiver_call.params[0];
    invoke(&mut receiver_call, 0, InvokeOperation::Call {
        call: MirCall::new(None, crate::mir::Callee::SameModuleInstance { key: instance.clone(), receiver: parameter }, vec![]),
        result: InvokeCallResultKind::I64,
    }, 1, 2);
    assert!(verify_ownership_ssa_v1(&receiver_call, &abi(&receiver_call, vec![(instance, vec![(0, object)])])).is_err(),
        "an instance receiver is not a take argument");
    let (mut receiver, _) = self::function(&[MirOwnershipKindV1::Owned], 1);
    receiver.signature.return_type = MirType::Void;
    receiver.get_block_mut(bb(0)).unwrap().set_terminator(MirInstruction::Return { value: None });
    assert!(matches!(verify_ownership_ssa_v1(&receiver, &abi(&receiver, vec![])),
        Err(OwnershipSsaErrorV1::MissingDispositionAtExit { .. })), "a receiver must End its owned parameter");
    let name = receiver.signature.name.clone();
    let mut module = crate::mir::MirModule::new("vr-2b3".into());
    module.functions.insert(name.clone(), receiver);
    let frame = FinalTakeFrameV1 {
        parameters: vec![MirOwnershipKindV1::Owned],
        owned_parameters: [(module.functions[&name].params[0], object)].into_iter().collect(),
        aliases: Default::default(), initially_published: Default::default(), shared_descriptors: Vec::new(),
    };
    let rows = [(name, ExitOwnershipRowV1 { owner, birth_takes: None,
        take: Some(FinalTakeSupplyV1 { call_takes: Default::default(), frame: Some(frame) }), exits: Ok(()) })].into_iter().collect();
    assert_eq!(crate::mir::verification::proven_object_exit_violations(&module, &rows, true), Ok(()),
        "an owned parameter is no NewBox Home: unconfirmed, not a proven violation");
}

/// Hand MIR for one Home of `P` whose owned fields are `fields`: the operations
/// run in order from block 3, each continuing on both outcomes.
fn teardown_module(fields: &[(&str, &str)]) -> crate::mir::MirModule {
    use crate::mir::function::{CanonicalObjectDefinitionV1, ObjectDestructionDispositionV1, UserBoxFieldDecl};
    let mut module = crate::mir::MirModule::new("teardown".into());
    let classes = [("P", fields.to_vec()), ("Leaf", vec![("value", "i64")])];
    let definitions = classes.into_iter().map(|(class, fields)| {
        let fields: Vec<_> = fields.into_iter().map(|(name, declared)| UserBoxFieldDecl {
            name: name.into(), declared_type_name: Some(declared.into()), is_weak: false,
        }).collect();
        module.metadata.user_box_decls.insert(class.into(), fields.iter().map(|field| field.name.clone()).collect());
        module.metadata.user_box_field_decls.insert(class.into(), fields.clone());
        CanonicalObjectDefinitionV1::from_source_declaration(class.into(), fields.into_boxed_slice(),
            Ok(()), ObjectDestructionDispositionV1::NUMERIC_NO_HOOK, Box::new([]))
    }).collect::<Vec<_>>();
    module.install_object_definitions_preflighted(definitions.into_boxed_slice());
    module.metadata.canonical_object_membership = Some(["P", "Leaf"].into_iter().enumerate()
        .map(|(index, class)| (class.into(), hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(index).unwrap()))
        .collect());
    module.validate_object_definition_membership().unwrap();
    module
}

fn teardown_function(operations: &[crate::mir::instruction::InvokeOperation]) -> MirFunction {
    use crate::mir::instruction::InvokeOperation;
    let (mut function, _) = new_home_fixture();
    for id in 20..19 + operations.len() as u32 {
        function.add_block(BasicBlock::new(bb(id)));
    }
    // Block 3 keeps the alias; its operations replace the plain End.
    let mut block = 3;
    for (index, operation) in operations.iter().enumerate() {
        let next = if index + 1 == operations.len() { 5 } else { 20 + index as u32 };
        invoke(&mut function, block, operation.clone(), next, next);
        block = next;
    }
    function.blocks.retain(|id, _| *id != bb(6));
    function
}

/// Each field end is one step of the object End: the walk admits exactly that
/// order, on both outcomes, and nothing else on a Home being torn down.
#[test]
fn field_ends_follow_the_teardown_order_once_on_every_path() {
    use crate::mir::instruction::{FieldResidenceEndModeV1 as Mode, InvokeCallResultKind, InvokeOperation,
        ObjectEndStepV1 as Step, StringInvokeOperation};
    use crate::mir::definitions::call_unified::MirCall;
    use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
    let object = CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let child = CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    let field = |ordinal| CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal).unwrap();
    let module = teardown_module(&[("xs", "ArrayBox"), ("c", "Leaf")]);
    let owner = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let abi = OwnershipFunctionAbiV1::new(OwnershipFunctionOwnerV1::source(owner), vec![], FunctionResultOwnershipV1::None)
        .with_source_aliases([(value(11), value(10))].into_iter().collect());
    let c = InvokeOperation::OwnedObjectFieldRelease { field: field(1), base: value(11), child };
    let residence = |mode| InvokeOperation::OwnedFieldResidenceRelease { mode, field: field(0), base: value(11) };
    let x = residence(Mode::ArrayResidence);
    let read = InvokeOperation::String(StringInvokeOperation::FieldMaterialize { field: field(0), base: value(11) });
    let home = InvokeOperation::HomeRelease { object, value: value(11) };
    let call = InvokeOperation::Call {
        call: MirCall::new(None, crate::mir::Callee::SameModuleInstance {
            key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("P", "g", 0),
            receiver: value(11),
        }, vec![]),
        result: InvokeCallResultKind::I64,
    };
    let if_owned = InvokeOperation::ObjectEndIfOwned { object, value: value(11), end: vec![
        Step::ObjectField { field: field(1), child },
        Step::FieldResidence { field: field(0), mode: Mode::ArrayResidence },
        Step::ReleaseOuter,
    ].into_boxed_slice() };
    let walk = |function: &MirFunction| super::super::verify_ownership_ssa_with_module_v1(function, &abi, &module);
    let healthy = teardown_function(&[read.clone(), call.clone(), c.clone(), x.clone(), home.clone()]);
    assert!(walk(&healthy).is_ok(), "{:?}", walk(&healthy));
    assert!(verify_ownership_ssa_v1(&healthy, &abi).is_err(), "no module, no field order");

    let mut refused = vec![
        ("field ended twice", teardown_function(&[c.clone(), x.clone(), x.clone(), home.clone()])),
        ("field ended after the box", teardown_function(&[c.clone(), x.clone(), home.clone(), x.clone()])),
        ("box released with a field left", teardown_function(&[c.clone(), home.clone()])),
        ("field read after its end", teardown_function(&[c.clone(), x.clone(), read.clone(), home.clone()])),
        ("call on a box being torn down", teardown_function(&[c.clone(), call, x.clone(), home.clone()])),
        ("whole End on a box being torn down", teardown_function(&[c.clone(), if_owned])),
        ("declaration order", teardown_function(&[x.clone(), c.clone(), home.clone()])),
        ("child field left", teardown_function(&[x.clone(), home.clone()])),
        ("child field ended twice", teardown_function(&[c.clone(), c.clone(), x.clone(), home.clone()])),
        ("another mode", teardown_function(&[c.clone(), residence(Mode::DynamicResidence), home.clone()])),
    ];
    // The Fault edge of the last field end skips the box release.
    let ends = teardown_function(&[c.clone(), x.clone(), home.clone()]);
    let mut leaked = ends.clone();
    invoke(&mut leaked, 20, x.clone(), 21, 5);
    refused.push(("Fault edge keeps the box", leaked));
    // An unpublished box has no fields to end.
    let mut unpublished = ends.clone();
    unpublished.add_block(BasicBlock::new(bb(30)));
    let reclaim = unpublished.get_block_mut(bb(4)).unwrap().terminator.clone().unwrap();
    unpublished.get_block_mut(bb(30)).unwrap().set_terminator(reclaim);
    invoke(&mut unpublished, 4, InvokeOperation::OwnedObjectFieldRelease { field: field(1), base: value(10), child }, 30, 30);
    refused.push(("field end after a Birth Fault", unpublished));
    // One arm ends a field and the other does not.
    let mut one_arm = ends.clone();
    for id in [30, 31] {
        one_arm.add_block(BasicBlock::new(bb(id)));
    }
    one_arm.get_block_mut(bb(3)).unwrap().set_terminator(MirInstruction::Branch {
        condition: value(9), then_bb: bb(30), else_bb: bb(31), then_edge_args: None, else_edge_args: None,
    });
    invoke(&mut one_arm, 30, c.clone(), 20, 20);
    one_arm.get_block_mut(bb(31)).unwrap().set_terminator(MirInstruction::Jump { target: bb(20), edge_args: None });
    refused.push(("join after one arm", one_arm));
    // A loop body that ends a field cannot run again.
    let mut looped = ends;
    for id in [30, 31] {
        looped.add_block(BasicBlock::new(bb(id)));
    }
    looped.get_block_mut(bb(3)).unwrap().set_terminator(MirInstruction::Jump { target: bb(30), edge_args: None });
    invoke(&mut looped, 30, c, 31, 31);
    looped.get_block_mut(bb(31)).unwrap().set_terminator(MirInstruction::Branch {
        condition: value(9), then_bb: bb(30), else_bb: bb(20), then_edge_args: None, else_edge_args: None,
    });
    refused.push(("field end inside a loop", looped));

    let passed: Vec<_> = refused.iter().filter_map(|(name, function)| {
        let result = walk(function);
        eprintln!("[teardown] {name}: {:?}", result.as_ref().map(|_| "admitted"));
        result.is_ok().then_some(*name)
    }).collect();
    assert!(passed.is_empty(), "{passed:?}");
}
