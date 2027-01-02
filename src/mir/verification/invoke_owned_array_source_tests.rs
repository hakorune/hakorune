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
fn finished(
    source: &str,
) -> (MirModule, String, crate::mir::finalized_root_handoff::FinalizedRootHandoffV1) {
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(source);
    let (key, mut module, _, keys, cohort) =
        completed.document_preflight_parts_for_test(true).unwrap();
    use crate::mir::semantic_refresh::{
        refresh_and_validate_for_boundary, ContractRefreshBoundary,
    };
    refresh_and_validate_for_boundary(&mut module, ContractRefreshBoundary::Verifier).unwrap();
    let root = ledger
        .seal_finalized_root_birth_handoff(Some(key.clone()), &module, &keys, cohort, Vec::new())
        .unwrap();
    (module, key, root)
}

fn jump(target: BasicBlockId) -> I {
    I::Jump { target, edge_args: None }
}

fn find_release(
    function: &MirFunction,
    follows: impl Fn(BasicBlockId) -> bool,
) -> (BasicBlockId, ValueId, BasicBlockId) {
    function
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref()? {
            I::Invoke {
                operation:
                    InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release { value, .. }),
                normal_landing,
                ..
            } if follows(*normal_landing) => Some((block.id, *value, *normal_landing)),
            _ => None,
        })
        .unwrap()
}

fn skip_release(function: &mut MirFunction, at: BasicBlockId, normal: BasicBlockId) {
    function.blocks.get_mut(&at).unwrap().set_terminator(jump(normal));
    function.prune_unreachable_blocks();
    function.update_cfg();
}

fn jumps_to(function: &MirFunction, mut at: BasicBlockId, target: BasicBlockId) -> bool {
    for _ in 0..function.blocks.len() {
        if at == target {
            return true;
        }
        let Some(I::Jump { target: next, .. }) = &function.blocks[&at].terminator else {
            return false;
        };
        at = *next;
    }
    false
}

#[test]
fn keep_alive_preserves_ssa_checks_without_observing_array_ownership() {
    use crate::mir::instruction::ArrayReadOperationV1;
    use crate::mir::verification::final_verification::FinalVerificationV1;
    use crate::mir::verification_types::VerificationError;

    let (mut module, key, root) = finished(
        r#"
        static box Main { main() {
            { local b = "y"
              local q = [1]
              print(q.length())
              print(b) }
            return 0
        } }
    "#,
    );
    let rows = Default::default();
    let verify = |module: &MirModule| {
        FinalVerificationV1::artifact(module, Some(&root), &rows).into_result()
    };
    verify(&module).unwrap();
    let function = &module.functions[&key];
    let (at, array, normal) = find_release(function, |landing| {
        function.blocks[&landing].instructions.iter().any(I::is_liveness_marker)
    });

    let mut missing = module.clone();
    skip_release(missing.get_function_mut(&key).unwrap(), at, normal);
    let issue = text(verify(&missing).unwrap_err());
    assert!(issue.contains("MissingDispositionAtExit"), "{issue}");

    let mut read = module.clone();
    let function = read.get_function_mut(&key).unwrap();
    let dst = function.next_value_id();
    function.blocks.get_mut(&normal).unwrap().add_instruction(I::ArrayRead {
        site_id: crate::mir::ArrayReadSiteId::new(1),
        dst: Some(dst),
        receiver: array,
        operation: ArrayReadOperationV1::Count,
    });
    let issue = text(verify(&read).unwrap_err());
    assert!(issue.contains("InvalidCountedSlot"), "{issue}");

    let function = module.get_function_mut(&key).unwrap();
    function
        .blocks
        .get_mut(&function.entry_block)
        .unwrap()
        .add_instruction(I::KeepAlive { values: vec![array] });
    assert!(verify(&module).is_err());
    let errors = MirVerifier::new_strict().verify_module(&module).unwrap_err();
    assert!(
        errors.iter().any(|error| matches!(error, VerificationError::DominatorViolation { .. })),
        "{errors:?}"
    );
}

#[test]
fn counted_array_backedge_requires_cleanup_normal_flow_and_a_normal_exit() {
    use crate::mir::verification::final_verification::FinalVerificationV1;

    let (module, key, root) = finished(
        r#"
        static box Main { main() {
            local i = 0
            loop(i < 2) {
                local q = ["x"]
                print(q.length())
                i = i + 1
            }
            return 0
        } }
    "#,
    );
    let rows = Default::default();
    let verify = |module: &MirModule| {
        FinalVerificationV1::artifact(module, Some(&root), &rows).into_result()
    };
    verify(&module).unwrap();
    // The artifact entry also checks source correspondence. Exercise the
    // counted phase independently, since a changed edge can fail earlier.
    let verify_counted = |module: &MirModule| {
        let function = super::FunctionVerificationGeometry::new(&module.functions[&key]);
        let lane = crate::mir::verification::ModuleVerifyLaneV1::Final(Some(&root));
        super::check_counted_function(module, &function, lane)
    };
    let function = &module.functions[&key];
    let header = function
        .blocks
        .values()
        .find(|block| matches!(block.terminator, Some(I::Branch { .. })))
        .unwrap()
        .id;
    let exit = function
        .blocks
        .values()
        .find(|block| matches!(block.terminator, Some(I::Return { .. })))
        .unwrap()
        .id;
    let (at, _, normal) = find_release(function, |landing| jumps_to(function, landing, header));
    let write_cleanup = function
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref()? {
            I::Invoke {
                operation: InvokeOperation::ArrayElementWrite { .. },
                fault_landing,
                ..
            } => Some(*fault_landing),
            _ => None,
        })
        .unwrap();
    let Some(I::Invoke {
        operation: InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release { .. }),
        normal_landing: fault_after_cleanup,
        ..
    }) = function.blocks[&write_cleanup].terminator
    else {
        panic!("the write's Fault must clean up the array");
    };
    let preheader = function.entry_block;

    let mut missing = module.clone();
    skip_release(missing.get_function_mut(&key).unwrap(), at, normal);
    assert!(verify(&missing).is_err());
    let issue = text(verify_counted(&missing).unwrap_err());
    assert!(issue.contains("LiveSetMismatch"), "{issue}");
    let report = MirVerifier::new_strict().verify_module(&missing);
    let standalone = MirVerifier::new_strict().verify_function(&missing.functions[&key]);
    for result in [report, standalone] {
        let issue = text(result.unwrap_err());
        assert!(issue.contains("owned-array-lifetime-cycle"), "{issue}");
    }

    let mut fault_reentry = module.clone();
    let function = fault_reentry.get_function_mut(&key).unwrap();
    function.blocks.get_mut(&fault_after_cleanup).unwrap().set_terminator(jump(header));
    for instruction in &mut function.blocks.get_mut(&header).unwrap().instructions {
        if let I::Phi { inputs, .. } = instruction {
            let (_, value) = inputs.iter().find(|(from, _)| *from == preheader).copied().unwrap();
            inputs.push((fault_after_cleanup, value));
        }
    }
    function.update_cfg();
    assert!(verify(&fault_reentry).is_err());
    let issue = text(verify_counted(&fault_reentry).unwrap_err());
    assert!(issue.contains("owned-array-lifetime-cycle"), "{issue}");

    let mut exitless = module.clone();
    let function = exitless.get_function_mut(&key).unwrap();
    let loop_id = BasicBlockId(function.blocks.keys().map(|id| id.0).max().unwrap() + 1);
    let mut stuck = BasicBlock::new(loop_id);
    stuck.set_terminator(jump(loop_id));
    function.add_block(stuck);
    function.blocks.get_mut(&exit).unwrap().set_terminator(jump(loop_id));
    function.update_cfg();
    assert!(verify(&exitless).is_err());
    let issue = text(verify_counted(&exitless).unwrap_err());
    assert!(issue.contains("owned-array-lifetime-cycle"), "{issue}");
}
