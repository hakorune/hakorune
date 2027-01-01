//! Rebind observation, replacement and receipt contract evidence.
use super::*;
#[test]
fn compound_rebind_rejects_replaced_old_value_and_write_on_rhs_fault() {
    let text = "static box Values { read(a: i64): i64 { return copy a } }
        static box Main { main() { local x: i64 = 3 x += Values.read(2) print(x) return 0 } }";
    let (completed, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(text);
    let (key, module, _, keys, cohort) = completed.document_preflight_parts_for_test(true).unwrap();
    let handoff = ledger.seal_finalized_root_birth_handoff(Some(key.clone()), &module, &keys, cohort, Vec::new()).unwrap();
    let root = handoff.root_source().unwrap();
    let verify = |module| root.visit_finalized_lexical_call_nodes_v1(module, |_, _, _, _, _, _, _| Ok(()));
    verify(&module).unwrap();
    let owner = root.owner().unwrap();
    let packet = root.local_calls[&owner].iter().find_map(|group| group.rebind()).unwrap();
    let expression = packet.expression();
    let original = expression.assignment_operation_binding(CallValidationContextV1::Finalized(root)).unwrap().unwrap();
    let (symbol, (block, operation)) = ledger.finished_binding_for_owner(owner, original).unwrap();
    let mut changed = module.clone();
    let row = changed.functions.get_mut(&symbol).unwrap().blocks.get_mut(&block).unwrap()
        .instructions.iter_mut().find(|row| **row == operation).unwrap();
    let MirInstruction::BinOp { lhs, rhs, .. } = row else { unreachable!() };
    assert_ne!(lhs, rhs);
    *lhs = *rhs;
    assert!(verify(&changed).is_err(), "the stored result must read the previous value");

    let (symbol, (normal, write)) = ledger.finished_binding_for_owner(owner, packet.contract.receipt.contract_write().unwrap()).unwrap();
    let invoke = packet.original.iter().find(|row| matches!(row.1, MirInstruction::Invoke { .. })).unwrap();
    let (_, (_, MirInstruction::Invoke { fault_landing, .. })) = ledger.finished_binding_for_owner(owner, invoke).unwrap() else { unreachable!() };
    let mut changed = module.clone();
    let function = changed.functions.get_mut(&symbol).unwrap();
    let block = function.blocks.get_mut(&normal).unwrap();
    let index = block.instructions.iter().position(|row| *row == write).unwrap();
    let write = block.instructions.remove(index);
    function.blocks.get_mut(&fault_landing).unwrap().instructions.push(write);
    assert!(verify(&changed).is_err(), "RHS Fault must not install the assignment");
}

#[test]
fn owned_compound_rebind_rejects_lifetime_and_write_mutations() {
    use crate::mir::{instruction::StringInvokeOperation as Text, BasicBlock};
    let text = r#"static box Main { main() {
        local s = "ol" + "d" s += ("r" + "s") == "rs" print(s) return 0
    } }"#;
    let (completed, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(text);
    let (key, module, _, keys, cohort) = completed.document_preflight_parts_for_test(true).unwrap();
    let handoff = ledger.seal_finalized_root_birth_handoff(Some(key.clone()), &module, &keys, cohort, Vec::new()).unwrap();
    let root = handoff.root_source().unwrap();
    let verify = |module: &crate::mir::MirModule| root.visit_finalized_lexical_call_nodes_v1(module, |_, _, _, _, _, _, _| Ok(()));
    verify(&module).unwrap();
    let owner = root.owner().unwrap();
    let packet = root.local_calls[&owner].iter().find_map(|group| group.rebind()).unwrap();
    let expression = packet.expression();
    let result = expression.assignment_operation_binding(CallValidationContextV1::Finalized(root)).unwrap().unwrap();
    let (_, (result_block, MirInstruction::InvokeNormalResult { invoke_block: add, dst: result })) =
        ledger.finished_binding_for_owner(owner, result).unwrap() else { panic!("compound Add result") };
    let (symbol, (write, install)) = ledger.finished_binding_for_owner(owner, packet.contract.install.as_ref().unwrap()).unwrap();
    let MirInstruction::StringResidenceInstall { replaces: Some(old), .. } = install else { panic!("owned replacement") };
    let rhs = packet.original.iter().find(|(_, row)| matches!(row, MirInstruction::Invoke {
        operation: InvokeOperation::String(Text::Add { .. }), ..
    })).unwrap();
    let (_, (rhs_add, MirInstruction::Invoke { fault_landing, normal_landing, .. })) =
        ledger.finished_binding_for_owner(owner, rhs).unwrap() else { panic!("RHS Add") };
    let function = module.get_function(&symbol).unwrap();
    let rhs_value = function.blocks[&normal_landing].instructions.iter().find_map(|row| match row {
        MirInstruction::InvokeNormalResult { invoke_block, dst } if *invoke_block == rhs_add => Some(*dst),
        _ => None,
    }).unwrap();
    assert_ne!(result, rhs_value);
    let ends = |value| function.blocks.values().find(|block| matches!(block.terminator.as_ref(),
        Some(MirInstruction::Invoke { operation: InvokeOperation::String(Text::End { value: ended }), .. }) if *ended == value));
    let dom = crate::mir::function::cfg::compute_dominators(function);
    let old_end = function.blocks.values().find(|block| dom.is_reachable(block.id)
        && dom.dominates(write, block.id) && matches!(block.terminator.as_ref(),
            Some(MirInstruction::Invoke { operation: InvokeOperation::String(Text::End { value }), .. }) if *value == old)).unwrap();
    let new_end = ends(result).unwrap();
    let extra = BasicBlockId(function.blocks.keys().map(|block| block.0).max().unwrap() + 1);
    for (end, before) in [(old_end, add), (new_end, new_end.id)] {
        let mut changed = module.clone();
        let function = changed.get_function_mut(&symbol).unwrap();
        let mut moved = end.terminator.clone().unwrap();
        let MirInstruction::Invoke { normal_landing, .. } = &mut moved else { unreachable!() };
        if before == add {
            function.blocks.get_mut(&end.id).unwrap().set_terminator(MirInstruction::Jump {
                target: *normal_landing, edge_args: None,
            });
            let projection = function.blocks.get_mut(&result_block).unwrap().instructions.iter_mut()
                .find(|row| matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == result)).unwrap();
            *projection = MirInstruction::InvokeNormalResult { invoke_block: extra, dst: result };
        }
        *normal_landing = extra;
        let mut continuation = BasicBlock::new(extra);
        let block = function.blocks.get_mut(&before).unwrap();
        continuation.set_terminator(block.terminator.clone().unwrap());
        block.set_terminator(moved);
        function.add_block(continuation);
        assert!(verify(&changed).is_err(), "invalid End before {before:?}");
    }
    for destination in [None, Some(fault_landing)] {
        let mut changed = module.clone();
        let function = changed.get_function_mut(&symbol).unwrap();
        let rows = &mut function.blocks.get_mut(&write).unwrap().instructions;
        let index = rows.iter().position(|row| *row == install).unwrap();
        if let Some(fault) = destination {
            let row = rows.remove(index);
            function.blocks.get_mut(&fault).unwrap().instructions.push(row);
        } else if let MirInstruction::StringResidenceInstall { value, .. } = &mut rows[index] {
            *value = rhs_value;
        }
        assert!(verify(&changed).is_err(), "invalid assignment write at {destination:?}");
    }
}

#[test]
fn rebind_record_rejects_shared_and_replacement_mutations() {
    use super::super::expression_projection::mutation_evidence::check_observation_mutations;
    let text = "static box Values { read(a: i64): i64 { return copy a } }
        static box Main { main() { local spare = \"other\" + \"binding\"
            local text = \"old\" + \"value\"
            text = (\"n=\" + Values.read(7)) + Values.read(7)
            print(text) return 0 } }";
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(text);
    let (key, module, same, keys, cohort) =
        completed.document_preflight_parts_for_test(true).unwrap();
    assert!(Rc::ptr_eq(&same, &ledger));
    let handoff = ledger
        .seal_finalized_root_birth_handoff(Some(key), &module, &keys, cohort, Vec::new())
        .unwrap();
    let root = handoff.root_source().unwrap();
    root.visit_finalized_lexical_call_nodes_v1(&module, |_, _, _, _, _, _, _| Ok(()))
        .unwrap();
    let context = CallValidationContextV1::Finalized(root);
    let mut count = 0;
    for group in root.local_calls.values().flatten() {
        let Some(packet) = group.rebind() else {
            continue;
        };
        assert!(check_observation_mutations(
            "Rebind",
            packet.expression(),
            context,
            root,
            &module
        ));
        let old = ledger
            .text_rebind_displaced_end_v1(packet.frame())
            .unwrap()
            .unwrap();
        let (symbol, (install_id, install)) = ledger
            .finished_binding_for_owner(
                packet.frame().source().owner(),
                packet.contract.install.as_ref().unwrap(),
            )
            .unwrap();
        let function = module.get_function(&symbol).unwrap();
        assert!(matches!(
            install,
            MirInstruction::StringResidenceInstall { .. }
        ));
        assert_eq!(
            function.blocks[&install_id]
                .instructions
                .iter()
                .filter(|row| **row == install)
                .count(),
            1
        );
        let MirInstruction::StringResidenceInstall {
            value, replaces: Some(previous), ..
        } = install else {
            panic!("replacement install");
        };
        let other = function.blocks.values()
            .flat_map(|block| &block.instructions)
            .find_map(|row| match row {
                MirInstruction::StringResidenceInstall {
                    value, replaces: None, returning: false,
                } if *value != previous => Some(*value),
                _ => None,
            })
            .expect("another live Text binding");
        let mut changed = module.clone();
        let block = changed.get_function_mut(&symbol).unwrap().blocks.get_mut(&install_id).unwrap();
        let actual = block.instructions.iter_mut().find(|row| **row == install).unwrap();
        *actual = MirInstruction::StringResidenceInstall {
            value, replaces: Some(other), returning: false,
        };
        let error = root
            .visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(()))
            .unwrap_err();
        assert!(error.contains("freeze:contract"), "{error}");
        // Recording order also contains RHS Fault cleanup. Select execution
        // order instead: both Ends must follow this install on its Normal path.
        let mut current = install_id;
        let mut visited = std::collections::BTreeSet::new();
        let mut ends = Vec::new();
        while ends.len() < 2 {
            assert!(visited.insert(current), "acyclic replacement cleanup");
            match function.blocks[&current].terminator.as_ref().unwrap() {
                MirInstruction::Jump { target, .. } => current = *target,
                instruction @ MirInstruction::Invoke {
                    operation,
                    normal_landing,
                    ..
                } => {
                    assert!(
                        matches!(
                            operation,
                            InvokeOperation::String(
                                crate::mir::instruction::StringInvokeOperation::End { .. }
                                    | crate::mir::instruction::StringInvokeOperation::EndIfOwned { .. }
                            )
                        ),
                        "only End after install"
                    );
                    ends.push((current, instruction.clone()));
                    current = *normal_landing;
                }
                _ => panic!("two sequential Ends after install"),
            }
        }
        let (id, instruction) = &ends[1];
        let MirInstruction::Invoke { operation, .. } = instruction else {
            unreachable!()
        };
        assert_eq!(operation, &old, "displaced old value ends after the temporary");
        let id = *id;
        let instruction = instruction.clone();
        for duplicate in [false, true] {
            let mut changed = module.clone();
            let block = changed
                .get_function_mut(&symbol)
                .unwrap()
                .blocks
                .get_mut(&id)
                .unwrap();
            assert_eq!(block.terminator.as_ref(), Some(&instruction));
            if duplicate {
                block.instructions.push(instruction.clone());
            } else {
                block.terminator = None;
            }
            let error = root
                .visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(()))
                .unwrap_err();
            eprintln!(
                "EXPR_MUTATION\tRebind\told-end-{}\t{error}",
                if duplicate { "duplicate" } else { "missing" }
            );
        }
        let mut changed = module.clone();
        let function = changed.get_function_mut(&symbol).unwrap();
        let block = function.blocks.get_mut(&install_id).unwrap();
        let position = block
            .instructions
            .iter()
            .position(|row| row == &install)
            .unwrap();
        block.instructions.remove(position);
        let MirInstruction::Invoke {
            normal_landing,
            fault_landing,
            ..
        } = &instruction
        else {
            unreachable!()
        };
        assert_ne!(*normal_landing, install_id);
        assert_ne!(normal_landing, fault_landing);
        function
            .blocks
            .get_mut(normal_landing)
            .unwrap()
            .instructions
            .push(install.clone());
        assert_eq!(
            function
                .blocks
                .values()
                .flat_map(|block| block.all_instructions())
                .filter(|row| **row == install)
                .count(),
            1,
            "move one exact install without duplication"
        );
        let error = root
            .visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(()))
            .unwrap_err();
        eprintln!("EXPR_MUTATION\tRebind\tinstall-after-old-end\t{error}");
        let (other_id, other_instruction) = ends[0].clone();
        let MirInstruction::Invoke {
            operation: other_operation,
            ..
        } = other_instruction
        else {
            panic!("temporary End")
        };
        assert_ne!(
            other_operation, old,
            "the first End owns the temporary"
        );
        let mut changed = module.clone();
        let function = changed.get_function_mut(&symbol).unwrap();
        for (block_id, replacement) in [(id, other_operation), (other_id, old)] {
            let MirInstruction::Invoke { operation, .. } = function
                .blocks
                .get_mut(&block_id)
                .unwrap()
                .terminator
                .as_mut()
                .unwrap()
            else {
                panic!("End terminator")
            };
            *operation = replacement;
        }
        let error = root
            .visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(()))
            .unwrap_err();
        eprintln!("EXPR_MUTATION\tRebind\treplacement-end-order\t{error}");
        let absent = RootLifecyclePrefixBindingGroupV1::new(
            group.site().clone(),
            group.bindings().to_vec(),
            None,
        )
        .unwrap();
        let expected = LifecyclePrefixSourceV1::BindingRebind {
            site: group.site().clone(),
            frame: Rc::clone(packet.frame()),
        };
        assert!(group.matches_source(&expected));
        assert!(!absent.matches_source(&expected));
        eprintln!("EXPR_MUTATION\tRebind\trecord-absent\tsource-membership-rejected");
        let error = packet
            .validate_recorded(&[], None)
            .unwrap_err();
        eprintln!("EXPR_MUTATION\tRebind\tincomplete-retention\t{error}");
        count += 1;
    }
    assert_eq!(count, 1, "selected root Rebind, not an unrelated child");
    check_joined_text_replacement_fault();
}

fn check_joined_text_replacement_fault() {
    use crate::mir::instruction::StringInvokeOperation as Text;
    use crate::mir::{BasicBlock, MirModule, MirVerifier};

    let (completed, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(
        r#"static box Main {
            main() {
                local spare = "other" + "binding"
                local s = "a"
                if 1 < 2 { s = s + "b" }
                s = s + "c"
                print(s)
                print(spare)
                return 0
            }
        }"#,
    );
    let (key, module, _, keys, cohort) = completed.document_preflight_parts_for_test(true).unwrap();
    let handoff = ledger.seal_finalized_root_birth_handoff(Some(key), &module, &keys, cohort, Vec::new()).unwrap();
    let verify = |module: &MirModule| {
        MirVerifier::new().verify_document_module_with_finalized_root(module, Some(&handoff))
    };
    verify(&module).expect("joined Text replacement verifies");
    let function = module.get_function("main").unwrap();
    let (install_block, installed, previous) = function.blocks.values().find_map(|block| {
        block.instructions.iter().find_map(|row| match row {
            MirInstruction::StringResidenceInstall { value, replaces: Some(previous), .. } =>
                Some((block.id, *value, *previous)),
            _ => None,
        })
    }).expect("replacement of the first join");
    assert!(function.blocks.values().flat_map(|block| &block.instructions)
        .any(|row| matches!(row, MirInstruction::Phi { dst, .. } if *dst == previous)));
    let Some(MirInstruction::Invoke {
        operation: InvokeOperation::String(Text::EndIfOwned { value: ended }), fault_landing, ..
    }) = function.blocks[&install_block].terminator.as_ref() else { panic!("conditional old End"); };
    assert_eq!(*ended, previous);
    let fault_block = *fault_landing;
    let end = function.blocks[&fault_block].terminator.as_ref().unwrap().clone();
    let MirInstruction::Invoke {
        operation: InvokeOperation::String(Text::End { value: canceled }), normal_landing, ..
    } = end else { panic!("Fault cancels the new Home"); };
    assert_eq!(canceled, installed);

    let mut skipped = module.clone();
    skipped.get_function_mut("main").unwrap().blocks.get_mut(&fault_block).unwrap()
        .set_terminator(MirInstruction::Jump { target: normal_landing, edge_args: None });
    assert!(verify(&skipped).is_err(), "missing new-Home End on the old-End Fault");

    let mut repeated = module.clone();
    let changed = repeated.get_function_mut("main").unwrap();
    let extra_id = BasicBlockId(changed.blocks.keys().map(|id| id.0).max().unwrap() + 1);
    let resume_id = BasicBlockId(extra_id.0 + 1);
    let normal = changed.blocks.get_mut(&normal_landing).unwrap();
    let mut resume = BasicBlock::new(resume_id);
    resume.set_terminator(normal.terminator.as_ref().unwrap().clone());
    normal.set_terminator(MirInstruction::Jump { target: extra_id, edge_args: None });
    let mut extra_end = end;
    if let MirInstruction::Invoke { normal_landing, .. } = &mut extra_end {
        *normal_landing = resume_id;
    }
    let mut extra = BasicBlock::new(extra_id);
    extra.set_terminator(extra_end);
    changed.add_block(extra);
    changed.add_block(resume);
    assert!(verify(&repeated).is_err(), "repeated new-Home End on the old-End Fault");

    let other = function.blocks.values().flat_map(|block| &block.instructions)
        .find_map(|row| match row {
            MirInstruction::StringResidenceInstall { value, replaces: None, .. } => Some(*value),
            _ => None,
        }).expect("another Text Home");
    let mut wrong = module.clone();
    let changed = wrong.get_function_mut("main").unwrap().blocks.get_mut(&install_block).unwrap();
    let replaces = changed.instructions.iter_mut().find_map(|row| match row {
        MirInstruction::StringResidenceInstall { value, replaces, .. } if *value == installed => Some(replaces),
        _ => None,
    }).unwrap();
    *replaces = Some(other);
    assert!(verify(&wrong).is_err(), "a different generation cannot replace the joined Home");
}

#[test]
fn scalar_rebind_keeps_assignment_and_alias_provenance_through_both_final_consumers() {
    for rhs in ["x", "x + 1", "7", "(\"a\" + \"b\").length()"] {
        let text = format!(
            "static box Main {{ main() {{ local x = 0 local before = x
        x = {rhs} local alias = x x = x local after = x local y = 0 y = x
        local text = \"\" + before + alias + after print(text) return 0 }} }}"
        );
        let (completed, ledger) =
            crate::mir::builder::lexical_call_projection_document_completion_fixture(&text);
        let (key, module, same, keys, cohort) =
            completed.document_preflight_parts_for_test(true).unwrap();
        assert!(Rc::ptr_eq(&same, &ledger));
        let mut handoff = ledger
            .seal_finalized_root_birth_handoff(Some(key.clone()), &module, &keys, cohort, Vec::new())
            .unwrap();
        let root = handoff.root_source().unwrap();
        root.visit_finalized_lexical_call_nodes_v1(&module, |_, _, _, _, _, _, _| Ok(()))
            .unwrap();
        let packets: Vec<_> = root
            .local_calls
            .get(&root.owner().unwrap())
            .unwrap()
            .iter()
            .filter_map(|group| group.rebind())
            .filter(|packet| packet.contract.receipt.target() == "x")
            .collect();
        assert_eq!(
            packets.len(),
            2,
            "both original rebinds remain mandatory: {rhs}"
        );
        assert_ne!(
            packets[0].frame().source().root().statement(),
            packets[1].frame().source().root().statement()
        );
        assert!(!packets[0]
            .contract
            .receipt
            .matches_rebind_frame_v1(packets[1].frame()));
        assert!(!packets[1]
            .contract
            .receipt
            .matches_rebind_frame_v1(packets[0].frame()));
        assert_eq!(
            packets[0].value(),
            packets[1].value(),
            "self-assignment reuses RHS, never a fresh definition"
        );
        assert!(
            !module
                .functions
                .get(&key)
                .unwrap()
                .blocks
                .values()
                .flat_map(|block| block.all_instructions())
                .any(|row| matches!(row, MirInstruction::ReleaseStrong { .. })),
            "a scalar rebind owns no Home to release"
        );
        let mut changed = module.clone();
        let mut count = 0;
        for block in changed.functions.get_mut(&key).unwrap().blocks.values_mut() {
            for row in &mut block.instructions {
                if let MirInstruction::Const {
                    value: crate::mir::ConstValue::Integer(value),
                    ..
                } = row
                {
                    *value += 1;
                    count += 1;
                }
            }
        }
        assert!(count > 0);
        assert!(
            root.visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(()))
                .is_err(),
            "changed producer: {rhs}"
        );
        let original_frame = Rc::clone(packets[0].frame());
        let foreign_packet = root.local_calls[&root.owner().unwrap()]
            .iter()
            .filter_map(|group| group.rebind())
            .find(|packet| packet.contract.receipt.target() == "y")
            .unwrap();
        assert_ne!(
            packets[0].contract.receipt.target(),
            foreign_packet.contract.receipt.target()
        );
        assert_ne!(packets[0].frame().target(), foreign_packet.frame().target());
        assert_eq!(
            packets[0].value(),
            foreign_packet.value(),
            "only the destination differs"
        );
        let foreign_frame = Rc::clone(foreign_packet.frame());
        let original_site = root.local_calls[&root.owner().unwrap()]
            .iter()
            .find(|g| {
                g.rebind()
                    .is_some_and(|p| Rc::ptr_eq(p.frame(), &original_frame))
            })
            .unwrap()
            .site()
            .clone();
        let source = match &mut handoff {
            crate::mir::finalized_root_handoff::FinalizedRootHandoffV1::Callable {
                root_source: Some(source),
                ..
            } => source,
            _ => panic!("retained original source"),
        };
        super::super::local_binding_group::expression_emission_tests::mutate_rebind_observation(
            source,
            &original_site,
            |packet| packet.contract.frame = foreign_frame,
        );
        let packet = source.local_calls[&source.owner.unwrap()]
            .iter()
            .find(|g| g.site() == &original_site)
            .unwrap()
            .rebind()
            .unwrap();
        ledger
            .with_finished_projection(source.owner.unwrap(), |symbol, projection| {
                let error = packet
                    .validate_paths(
                        CallValidationContextV1::Finalized(source),
                        module.get_function(symbol).unwrap(),
                        Some(projection),
                    )
                    .unwrap_err();
                assert!(error.contains("rebind-expression/target-name"));
                eprintln!("EXPR_MUTATION\tRebind\twrong-receipt-target-{rhs}\t{error}");
                Ok(())
            })
            .unwrap();
        super::super::local_binding_group::expression_emission_tests::mutate_rebind_observation(
            source,
            &original_site,
            |packet| packet.contract.frame = original_frame,
        );
        source
            .visit_finalized_lexical_call_nodes_v1(&module, |_, _, _, _, _, _, _| Ok(()))
            .unwrap();
    }
}
