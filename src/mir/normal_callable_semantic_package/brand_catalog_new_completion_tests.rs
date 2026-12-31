//! Source-issued New/Home progress and finishing coverage, including multiple Homes.
use super::issue_with_brand_catalog;
use crate::mir::normal_callable_semantic_package::HomeCleanupActionV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

#[test]
fn ordinary_new_home_prefix_retains_order_and_requires_prior_installation() {
    use super::super::ordinary_new_coseal::OrdinaryNewClaimTakeErrorV1;
    use crate::mir::resolved_semantics::SourceBindingSiteV1;
    use crate::mir::ValueId;
    let package = issue_with_brand_catalog(
        "box Page { birth() { } } static box Main { main() { local first = new Page() local alias = first local second = new Page() local third = new Page() return 0 } }"
    ).unwrap();
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    assert_eq!(claims.len(), 3);
    let prefixes: Vec<_> = claims
        .iter()
        .map(|claim| claim.home_prefix().unwrap())
        .collect();
    assert!(prefixes[0].prior_homes().is_empty());
    assert_eq!(
        prefixes[1].prior_homes(),
        &[LiveHomeV1::Stable(prefixes[0].destination())]
    );
    assert_eq!(
        prefixes[2].prior_homes(),
        &[
            LiveHomeV1::Stable(prefixes[1].destination()),
            LiveHomeV1::Stable(prefixes[0].destination())
        ]
    );
    let sites: Vec<_> = claims.iter().map(|claim| claim.core().site().clone()).collect();
    let destinations: Vec<_> = prefixes.iter().map(|prefix| prefix.destination()).collect();
    let declarations: Vec<_> = sites
        .iter()
        .map(|site| {
            let owner = package
                .batch()
                .declarations()
                .find(|row| row.owner() == site.owner())
                .unwrap();
            package
                .batch()
                .with_lowering_input(owner.batch_slot(), |input| {
                    input
                        .core()
                        .expression_source()
                        .initializers()
                        .find(|row| row.initializer_site() == Some(site.site()))
                        .unwrap()
                        .declaration_site()
                        .clone()
                })
                .unwrap()
        })
        .collect();
    drop(claims);
    drop(claim_rows);
    let ledger = package.ordinary_new_claim_ledger;
    let mut physical = crate::mir::test_support::function(
        "binding_witness".into(),
        vec![],
        crate::mir::MirType::Void,
        crate::mir::EffectMask::CONTROL,
        crate::mir::BasicBlockId::new(0),
    );
    ledger.register_new_root(sites[0].owner()).unwrap();
    assert!(ledger.register_new_root(sites[0].owner()).is_err());
    assert_eq!(
        ledger.try_take(&sites[1], "Page", 0),
        Err(OrdinaryNewClaimTakeErrorV1::Mismatch)
    );
    for (index, site) in sites.iter().enumerate() {
        let claim = ledger.try_take(site, "Page", 0).unwrap().unwrap();
        assert!(ledger.prepare_new_emission(&claim).unwrap().is_ok());
        let (prior, reclaim) = ledger.begin_new_emission(site).unwrap();
        let reclaim = reclaim.expect("Birth construction retains reclaim origin");
        assert_eq!(
            prior
                .iter()
                .map(|operation| match operation {
                    HomeCleanupActionV1::Invoke(crate::mir::instruction::InvokeOperation::HomeRelease { value, .. }) => *value,
                    _ => panic!("ordinary Home end operation changed"),
                })
                .collect::<Vec<_>>(),
            (0..index)
                .rev()
                .map(|i| ValueId(i as u32 * 2 + 1))
                .collect::<Vec<_>>()
        );
        let initializer = ValueId(index as u32 * 2);
        let local = ValueId(index as u32 * 2 + 1);
        // The real New shape, so that every Invoke has a proven Fault road:
        // allocation, result and Birth, then the installation.
        use crate::mir::BasicBlockId as Id;
        let alloc_id = Id(if index == 0 { 0 } else { 200 + index as u32 });
        let (block_id, after_id, reclaim_block) =
            (Id(10 + index as u32), Id(20 + index as u32), Id(100 + index as u32));
        // The Homes installed so far end newest first, then the Fault returns.
        // The root exit below shares these roads.
        let unwind = Id([51, 72, 71][index]);
        let cleanup_row = match prior.first() {
            None => crate::mir::MirInstruction::ReturnFault { fault_frame: ValueId(100) },
            Some(HomeCleanupActionV1::Invoke(operation)) => {
                let next = Id([51, 51, 72][index]);
                crate::mir::MirInstruction::Invoke {
                    operation: operation.clone(),
                    fault_frame: ValueId(100),
                    normal_landing: next,
                    fault_landing: next,
                }
            }
            Some(_) => panic!("ordinary Home end operation changed"),
        };
        let frame = crate::mir::MirInstruction::FaultFrameEnter {
            dst: ValueId(100),
            mode: crate::mir::instruction::FaultFrameMode::RootOwned,
        };
        let allocation = crate::mir::MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::NewBox {
                object: reclaim.object(),
            },
            fault_frame: ValueId(100),
            normal_landing: block_id,
            fault_landing: unwind,
        };
        let binding = crate::mir::MirInstruction::InvokeNormalResult {
            invoke_block: alloc_id,
            dst: initializer,
        };
        let reclaim_instruction = crate::mir::MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::ReclaimUnpublished {
                object: reclaim.object(),
                value: initializer,
            },
            fault_frame: ValueId(100),
            normal_landing: unwind,
            fault_landing: unwind,
        };
        let super::super::OrdinaryNewConstructorDispositionV1::Birth(recipe) = claim.into_core().constructor()
        else {
            panic!("source-issued Birth")
        };
        let call = crate::mir::instruction::BirthInvokeV1::from_value_arguments(
            recipe.target_ref().clone(),
            initializer,
            vec![],
            recipe.physical_effect_mask(),
        );
        let birth = crate::mir::MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::Birth(call),
            fault_frame: ValueId(100),
            normal_landing: after_id,
            fault_landing: reclaim_block,
        };
        let mut alloc_block = crate::mir::BasicBlock::new(alloc_id);
        if index == 0 {
            alloc_block.add_instruction(frame.clone());
        }
        alloc_block.set_terminator(allocation.clone());
        physical.add_block(alloc_block);
        let mut block = crate::mir::BasicBlock::new(block_id);
        block.add_instruction(binding.clone());
        block.set_terminator(birth.clone());
        physical.add_block(block);
        // Finishing captures complete block sequences. Connect each prefix to
        // the next New; the last one receives the root cleanup Jump below.
        let mut installed = crate::mir::BasicBlock::new(after_id);
        installed.add_instruction(crate::mir::MirInstruction::Copy {
            dst: local,
            src: initializer,
        });
        if index + 1 < sites.len() {
            installed.set_terminator(crate::mir::MirInstruction::Jump {
                target: Id(201 + index as u32),
                edge_args: None,
            });
        }
        physical.add_block(installed);
        for (id, terminator) in [(reclaim_block, &reclaim_instruction), (unwind, &cleanup_row)] {
            let mut block = crate::mir::BasicBlock::new(id);
            block.set_terminator(terminator.clone());
            physical.add_block(block);
        }
        ledger
            .record_new_argument_emission_v1(
                site,
                initializer,
                Vec::new(),
                Some(super::super::NewArgumentCleanupV1::new(
                    (alloc_id, allocation.clone()),
                    Some((block_id, birth.clone())),
                    after_id,
                    Box::new([]),
                )),
                Some((reclaim, reclaim_block, reclaim_instruction.clone())),
                vec![
                    (Id(0), frame),
                    (alloc_id, allocation),
                    (block_id, binding),
                    (reclaim_block, reclaim_instruction),
                    (block_id, birth),
                    (unwind, cleanup_row),
                ],
            )
            .unwrap();
        ledger
            .complete_new_expression(site, "Page", initializer)
            .unwrap();
        let SourceBindingSiteV1::Local { statement, ordinal } = &declarations[index] else {
            panic!("local")
        };
        ledger
            .complete_local_installation(
                site.owner(),
                statement.node(),
                &[(destinations[index], *ordinal, initializer, local)],
            )
            .unwrap();
    }
    assert!(
        !ledger.is_empty(),
        "local installation alone is not physical completion"
    );
    let mut reclaim_drift = physical.clone();
    if let Some(crate::mir::MirInstruction::Invoke {
        operation: crate::mir::instruction::InvokeOperation::ReclaimUnpublished { value, .. },
        ..
    }) = reclaim_drift
        .blocks
        .get_mut(&crate::mir::BasicBlockId::new(100))
        .unwrap()
        .terminator
        .as_mut()
    {
        *value = ValueId(999);
    }
    // The Birth Fault road names the reclaim before the emission row does.
    let error = ledger
        .validate_new_emissions(sites[0].owner(), &reclaim_drift, None)
        .unwrap_err();
    assert!(error.contains("ordered-path/operation"), "{error}");
    ledger
        .complete_new_emissions(sites[0].owner(), &physical)
        .unwrap();
    assert!(
        !ledger.is_empty(),
        "normal-exit obligation remains after New completion"
    );
    let exit_stmt_site = ledger
        .root_completion_for_test()
        .explicit_site()
        .unwrap()
        .clone();
    let exit_site = exit_stmt_site.node().clone();
    let origins = ledger
        .prepared_root_home_graph_plan_v1(sites[0].owner(), &exit_stmt_site)
        .unwrap();
    assert_eq!(
        origins
            .iter()
            .map(|origin| match origin.operation() {
                HomeCleanupActionV1::Invoke(crate::mir::instruction::InvokeOperation::HomeRelease { value, .. }) => *value,
                _ => panic!("ordinary Home end operation changed"),
            })
            .collect::<Vec<_>>(),
        vec![ValueId(5), ValueId(3), ValueId(1)]
    );
    assert!(origins.iter().all(|origin| origin
        .exit()
        .explicit_site()
        .expect("original explicit return")
        .node()
        == &exit_site));
    let exit_id = crate::mir::BasicBlockId::new(50);
    let result = ValueId(300);
    let literal = ledger
        .prepare_terminal_scalar_literal_return(sites[0].owner(), &exit_site)
        .unwrap()
        .expect("source return literal");
    let exit = crate::mir::MirInstruction::Return {
        value: Some(result),
    };
    let mut exit_block = crate::mir::BasicBlock::new(exit_id);
    exit_block.add_instruction(crate::mir::MirInstruction::Const {
        dst: result,
        value: literal,
    });
    ledger
        .record_terminal_scalar_literal_return(sites[0].owner(), &exit_site, result)
        .unwrap();
    exit_block.set_terminator(exit.clone());
    physical.add_block(exit_block);
    // Match the production emitter: N clean nodes plus N-1 pending-Fault nodes.
    let fault_id = crate::mir::BasicBlockId(51);
    let fault_return = crate::mir::MirInstruction::ReturnFault {
        fault_frame: ValueId(100),
    };
    let mut fault_block = crate::mir::BasicBlock::new(fault_id);
    fault_block.set_terminator(fault_return.clone());
    physical.add_block(fault_block);
    let mut origin_bindings = Vec::new();
    let mut bindings = vec![(exit_id, exit), (fault_id, fault_return)];
    for (index, origin) in origins.into_iter().enumerate() {
        let block_id = crate::mir::BasicBlockId::new(60 + index as u32);
        let normal = if index == 2 {
            exit_id
        } else {
            crate::mir::BasicBlockId(61 + index as u32)
        };
        let fault = if index == 2 {
            fault_id
        } else {
            crate::mir::BasicBlockId(71 + index as u32)
        };
        let HomeCleanupActionV1::Invoke(operation) = origin.operation() else {
            panic!("ordinary Home end operation changed");
        };
        let instruction = crate::mir::MirInstruction::Invoke {
            operation: operation.clone(),
            fault_frame: ValueId(100),
            normal_landing: normal,
            fault_landing: fault,
        };
        let mut block = crate::mir::BasicBlock::new(block_id);
        block.set_terminator(instruction.clone());
        physical.add_block(block);
        bindings.push((block_id, instruction.clone()));
        if index > 0 {
            let pending_id = crate::mir::BasicBlockId(70 + index as u32);
            let pending = crate::mir::MirInstruction::Invoke {
                operation: operation.clone(),
                fault_frame: ValueId(100),
                normal_landing: fault,
                fault_landing: fault,
            };
            let mut block = crate::mir::BasicBlock::new(pending_id);
            block.set_terminator(pending.clone());
            physical.add_block(block);
            bindings.push((pending_id, pending));
        }
        origin_bindings.push((origin, block_id, instruction));
    }
    let entry_id = crate::mir::BasicBlockId(90);
    let entry_jump = crate::mir::MirInstruction::Jump {
        target: crate::mir::BasicBlockId(60),
        edge_args: None,
    };
    let mut entry = crate::mir::BasicBlock::new(entry_id);
    entry.instructions =
        std::mem::take(&mut physical.blocks.get_mut(&exit_id).unwrap().instructions);
    entry.set_terminator(entry_jump.clone());
    physical.add_block(entry);
    physical
        .blocks
        .get_mut(&crate::mir::BasicBlockId(22))
        .unwrap()
        .set_terminator(crate::mir::MirInstruction::Jump {
            target: entry_id,
            edge_args: None,
        });
    bindings.push((entry_id, entry_jump));
    ledger
        .record_terminal_literal_producer_v1(
            sites[0].owner(),
            &exit_stmt_site,
            (entry_id, physical.blocks[&entry_id].instructions[0].clone()),
            &physical,
        )
        .unwrap();
    assert!(ledger
        .prepare_root_home_exit(sites[0].owner(), &exit_site)
        .unwrap());
    assert!(ledger
        .prepare_root_home_exit(sites[0].owner(), &exit_site)
        .is_err());
    assert_eq!(
        ledger
            .begin_root_home_exit(sites[0].owner(), &exit_stmt_site)
            .unwrap(),
        origin_bindings
            .iter()
            .map(|(origin, _, _)| origin.clone())
            .collect::<Vec<_>>()
    );
    let mut reversed = origin_bindings.clone();
    reversed.reverse();
    for origins in [reversed, origin_bindings[1..].to_vec()] {
        let error = ledger
            .record_root_home_exit(sites[0].owner(), &exit_stmt_site, origins, bindings.clone())
            .unwrap_err();
        assert!(error.contains("root-exit-origin-order"), "{error}");
    }
    ledger
        .record_root_home_exit(sites[0].owner(), &exit_stmt_site, origin_bindings, bindings)
        .unwrap();
    ledger.check_recorded_home_order_for_test(sites[0].owner(), &exit_stmt_site, &physical);
    assert!(ledger.is_empty());
    let mut changed_home = physical.clone();
    if let Some(crate::mir::MirInstruction::Invoke {
        operation: crate::mir::instruction::InvokeOperation::HomeRelease { value, .. },
        ..
    }) = changed_home
        .blocks
        .get_mut(&crate::mir::BasicBlockId::new(60))
        .unwrap()
        .terminator
        .as_mut()
    {
        *value = ValueId(999);
    }
    assert!(ledger
        .validate_finalized_new_root(&changed_home)
        .unwrap_err()
        .contains("root-exit-operation-drift"));
    let mut changed_frame = physical.clone();
    for instruction in &mut changed_frame
        .blocks
        .get_mut(&crate::mir::BasicBlockId::new(0))
        .unwrap()
        .instructions
    {
        if let crate::mir::MirInstruction::FaultFrameEnter { mode, .. } = instruction {
            *mode = crate::mir::instruction::FaultFrameMode::Borrowed;
        }
    }
    assert!(ledger
        .validate_new_emissions(sites[0].owner(), &changed_frame, None)
        .unwrap_err()
        .contains("emission-binding-drift"));
    assert!(ledger.validate_finalized_new_root(&changed_frame).is_err());
    let mut changed_copy = physical.clone();
    for block in changed_copy.blocks.values_mut() {
        for instruction in &mut block.instructions {
            if let crate::mir::MirInstruction::Copy { src, .. } = instruction {
                *src = ValueId(99);
            }
        }
    }
    assert!(ledger
        .validate_new_emissions(sites[0].owner(), &changed_copy, None)
        .unwrap_err()
        .contains("emission-local-copy-drift"));
    assert!(ledger.validate_finalized_new_root(&changed_copy).is_err());
    let mut drifted = physical.clone();
    drifted.blocks.clear();
    assert!(ledger.validate_finalized_new_root(&drifted).is_err());
    assert_eq!(
        ledger.validate_finalized_new_root(&physical).unwrap(),
        crate::mir::function::RootOrdinaryNewObservation::SourceCompleteAtFinalization
    );
    assert!(ledger
        .validate_finalized_new_root(&physical)
        .unwrap_err()
        .contains("duplicate-root-validation"));
    physical
        .install_root_ordinary_new_observation(
            crate::mir::function::RootOrdinaryNewObservation::SourceCompleteAtFinalization,
        )
        .unwrap();
    assert!(ledger
        .validate_after_compiler_finishing(&changed_frame)
        .unwrap_err()
        .contains("[ordinary-new/local-commit/physical-boundary/finished-sequence]"));
    let mut changed_exit = physical.clone();
    changed_exit.blocks.remove(&exit_id);
    let error = ledger.validate_after_compiler_finishing(&changed_exit).unwrap_err();
    assert!(
        error.contains("[ordinary-new/local-commit/physical-boundary/unmapped-block]"),
        "{error}"
    );
    for (extra_terminal, expected_error) in [
        (
            crate::mir::MirInstruction::ReturnFault {
                fault_frame: ValueId(100),
            },
            "artifact-unowned-lifecycle-site",
        ),
        (
            physical.blocks[&crate::mir::BasicBlockId(60)]
                .terminator
                .clone()
                .unwrap(),
            "[ordinary-new/local-commit/physical-boundary/incoming-drift",
        ),
    ] {
        let mut extra_lifecycle = physical.clone();
        let mut extra_block = crate::mir::BasicBlock::new(crate::mir::BasicBlockId::new(99));
        extra_block.set_terminator(extra_terminal);
        extra_lifecycle.add_block(extra_block);
        let error = ledger
            .validate_artifact_after_compiler_finishing(&extra_lifecycle)
            .unwrap_err();
        assert!(error.contains(expected_error), "{error}");
        if expected_error == "artifact-unowned-lifecycle-site" {
            assert!(
                error.contains(&format!("function={}", physical.signature.name)),
                "{error}"
            );
            assert!(error.contains("block=BasicBlockId(99)"), "{error}");
            assert!(error.contains("instruction_index=0"), "{error}");
            assert!(error.contains("instruction=ReturnFault"), "{error}");
        }
    }
    ledger
        .validate_artifact_after_compiler_finishing(&physical)
        .unwrap();
    assert!(ledger
        .validate_after_compiler_finishing(&physical)
        .unwrap_err()
        .contains("duplicate-finishing-validation"));
}
