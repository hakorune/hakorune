//! Exercise the full child finishing validator against the original source ledger.
use super::*;
use crate::mir::compiler::{MirCompiler, NormalCompileRequestV1};
use crate::mir::{BasicBlock, ConstValue};

#[test]
fn stored_child_finishing_rejects_missing_duplicate_and_drifted_receiver_reads() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "box Item { value: i64 birth() { me.value = 5 } }
            box Leaf { flag: i64 birth() { me.flag = 0 }
                read(p: Item) { if p == null { return 7 } return p.value } }
            box Parent { left: Leaf right: Leaf
                birth() { me.left = new Leaf() me.right = new Leaf() }
                first(p: Item) { return me.left.read(p) }
                second(p: Item) { return me.right.read(p) } }
            static box Main { main() { local parent = new Parent() local item = new Item()
                local ignored = parent.second(item) return parent.first(item) } }";
        let source = crate::mir::test_support::callable_source(
            text,
            crate::parser::ParserBuildConfig::default(),
        );
        let request =
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default());
        MirCompiler::with_options(false).compile_normal_with_published(request, |view, _| -> Result<(), String> {
            let source = view.retained_root_source().unwrap();
            let ledger = &source.ledger;
            let original = view.module().clone();
            rearm_children(ledger, &original);
            ledger.validate_finalized_child_functions(&original, false)?;
            let reader = &original.functions["Parent.first/1"];
            let (read_block, read_index, read) = reader.blocks.iter().find_map(|(id, block)| {
                block.instructions.iter().enumerate().find_map(|(index, instruction)| {
                    matches!(instruction, MirInstruction::ObjectFieldGet { .. })
                        .then(|| (*id, index, instruction.clone()))
                })
            }).expect("healthy original receiver read");
            let MirInstruction::ObjectFieldGet { dst, base, field } = read else { unreachable!() };
            for change in 0..6 {
                let mut changed = original.clone();
                let reader = changed.functions.get_mut("Parent.first/1").unwrap();
                match change {
                    0 => {
                        let block = reader.blocks.get_mut(&read_block).unwrap();
                        block.instructions.remove(read_index);
                        block.instruction_spans.remove(read_index);
                    }
                    1 => reader.blocks.get_mut(&read_block).unwrap().add_instruction(read.clone()),
                    2..=4 => {
                        reader.blocks.get_mut(&read_block).unwrap().instructions[read_index] =
                            MirInstruction::ObjectFieldGet {
                                dst: if change == 2 { ValueId(9999) } else { dst },
                                base: if change == 3 { dst } else { base },
                                field: if change == 4 {
                                    hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(field.object(), 1).unwrap()
                                } else { field },
                            };
                    }
                    _ => {
                        let block = reader.blocks.get_mut(&read_block).unwrap();
                        let instruction = block.instructions.remove(read_index);
                        block.instruction_spans.remove(read_index);
                        let mut orphan = BasicBlock::new(BasicBlockId(99998));
                        orphan.add_instruction(instruction);
                        orphan.set_terminator(MirInstruction::Return { value: Some(dst) });
                        reader.add_block(orphan);
                    }
                }
                rearm_children(ledger, &original);
                let error = ledger.validate_finalized_child_functions(&changed, false)
                    .expect_err("changed stored receiver cannot finish");
                if change == 5 {
                    assert!(error.contains("ordinary-new/local-commit/call-binding-drift")
                        || error.contains("physical-boundary/finished-sequence"), "{error}");
                } else {
                    assert!(error.contains("physical-boundary/")
                        || error.contains("ordinary-field-read/"), "change={change}: {error}");
                }
            }
            Ok(())
        }).unwrap();
    });
}

fn request(text: Option<&str>) -> NormalCompileRequestV1 {
    let text = text.unwrap_or("box Item { value: i64 other: i64 birth() { me.value = 5 me.other = 9 } }
        box Transport { flag: i64 birth() { me.flag = 0 }
            read(p: Item?): i64 { if p == null { return 7 } return p.value } }
        static box Main { main() { local recv = new Transport() return recv.read(null) } }");
    let source = crate::mir::test_support::callable_source(text, crate::parser::ParserBuildConfig::default());
    NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
}

/// Re-arm only the test's finishing checkpoint from the pristine source-issued
/// functions. Semantic facts, emission rows and entry proofs stay unchanged.
fn rearm_children(ledger: &OrdinaryNewClaimLedgerV1, original: &crate::mir::MirModule) {
    let rows: Vec<_> = ledger
        .child_physical_validation
        .borrow()
        .iter()
        .map(|(owner, state)| {
            let symbol = match state {
                ChildPhysicalValidation::Checked { symbol, .. }
                | ChildPhysicalValidation::FinishingChecked { symbol, .. } => symbol.clone(),
            };
            (*owner, symbol)
        })
        .collect();
    for (owner, symbol) in rows {
        let function = &original.functions[&symbol];
        let bindings = ledger.lifecycle_bindings(owner, CallValidationContextV1::Lowering(&ledger)).unwrap();
        let copies = ledger.source_local_copies(owner).unwrap();
        let aliases = ledger.borrowed_ordinary_alias_bindings_v1(owner).unwrap();
        let boundary =
            super::super::physical_boundary::PhysicalBoundary::capture_with_source_loop_roles_v2(
                function, &bindings, &copies, &aliases,
                &Default::default(),
                &[],
                &[],
            )
            .unwrap();
        ledger
            .child_physical_validation
            .borrow_mut()
            .insert(owner, ChildPhysicalValidation::Checked { symbol, boundary });
    }
}

#[test]
fn full_child_finishing_rejects_foreign_field_positions_and_masked_exits() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (text, symbol, dynamic) in [(None, "Transport.read/1", false),
            (Some(include_str!("../../../../apps/typed-object-method-min/main.hako")), "Pair.sum/0", false),
            (Some("box Counter { n: i64 other: i64 birth(capacity) { me.n = capacity me.other = 9 } read() { return me.n } }
                static box Main { main() { local c = new Counter(7) return c.read() } }"), "Counter.read/0", false),
            (Some("box Counter { n other: i64 birth(capacity) { me.n = capacity me.other = 9 } read() { return me.n } }
                static box Main { main() { local c = new Counter(7) return c.read() } }"), "Counter.read/0", true)] {
        let outcome = MirCompiler::with_options(false).compile_normal_with_published(
            request(text), |view, verification| -> Result<(), String> {
                let source = view.retained_root_source().expect("same original ledger");
                let ledger = &source.ledger;
                let original = view.module().clone();
                rearm_children(ledger, &original);
                ledger.validate_finalized_child_functions(&original, false)?;
                let reader = &original.functions[symbol];
                if symbol == "Counter.read/0" {
                    assert_eq!(reader.signature.return_type, crate::mir::MirType::Integer);
                    assert_eq!(reader.params.len(), 1, "original implicit receiver ABI");
                    let reads = ledger.local_field_reads.rows();
                    let (site, _) = reads.iter().find(|(_, row)| row.numeric_source().is_some())
                        .expect("same result-owner numeric field loan");
                    let target = ledger.terminal_relation.values().find_map(|relation| {
                        let crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1::Call(call) = relation else { return None };
                        call.source_scalar().map(|loan| loan.source()).filter(|target| target.callee_owner() == site.owner())
                    }).expect("original getter incoming target");
                    let (selected, signatures) = ledger.original_instance_input_issuance.get().unwrap();
                    let arguments = ledger.checked_completed_original_instance_target_arguments_v1(
                        target, selected, ledger.original_parameter_contracts.as_ref(), signatures,
                    )?.expect("whole original empty input cohort finished");
                    assert!(arguments.is_empty());
                }
                use crate::mir::instruction::InvokeOperation;
                if dynamic {
                    verification.as_ref().expect("verified checked field read");
                }
                let (read_block, read_index, read) = reader.blocks.iter().find_map(|(id, block)| {
                    block.all_instructions().enumerate().find_map(|(index, instruction)| {
                        let selected = if dynamic {
                            matches!(instruction, MirInstruction::Invoke {
                                operation: InvokeOperation::FieldGet { .. }, ..
                            })
                        } else {
                            matches!(instruction, MirInstruction::ObjectFieldGet { .. })
                        };
                        selected.then(|| (*id, index, instruction.clone()))
                    })
                }).expect("original exact read");
                let (dst, base, field, checked) = match &read {
                    MirInstruction::ObjectFieldGet { dst, base, field } => (*dst, *base, *field, None),
                    MirInstruction::Invoke {
                        operation: InvokeOperation::FieldGet { base, field }, normal_landing, ..
                    } => {
                        let (result_index, dst) = reader.blocks[normal_landing].instructions.iter()
                            .enumerate().find_map(|(index, row)| match row {
                                MirInstruction::InvokeNormalResult { invoke_block, dst }
                                    if *invoke_block == read_block => Some((index, *dst)),
                                _ => None,
                            }).expect("original checked field result");
                        (dst, *base, *field, Some((*normal_landing, result_index)))
                    }
                    _ => unreachable!(),
                };
                let replace_read = |reader: &mut crate::mir::MirFunction, dst, base, field| {
                    match checked {
                        Some((normal, result_index)) => {
                            let mut invoke = read.clone();
                            let MirInstruction::Invoke { operation, .. } = &mut invoke else {
                                unreachable!("original checked field read");
                            };
                            *operation = InvokeOperation::FieldGet { base, field };
                            reader.blocks.get_mut(&read_block).unwrap().set_terminator(invoke);
                            reader.blocks.get_mut(&normal).unwrap().instructions[result_index] =
                                MirInstruction::InvokeNormalResult { invoke_block: read_block, dst };
                        }
                        None => reader.blocks.get_mut(&read_block).unwrap().instructions[read_index] =
                            MirInstruction::ObjectFieldGet { dst, base, field },
                    }
                };
                if symbol == "Pair.sum/0" {
                    let (add_block, add_index, add) = reader.blocks.iter().find_map(|(block, row)|
                        row.instructions.iter().enumerate().find_map(|(index, instruction)|
                            matches!(instruction, MirInstruction::BinOp { op: crate::mir::BinaryOp::Add, .. })
                                .then(|| (*block, index, instruction.clone())))).expect("original Add");
                    let MirInstruction::BinOp { dst: result, lhs, rhs, .. } = add else { unreachable!() };
                    for mutation in 0..8 {
                        let mut changed = original.clone();
                        let reader = changed.functions.get_mut(symbol).unwrap();
                        match mutation {
                            0 => {
                                let block = reader.blocks.get_mut(&add_block).unwrap();
                                block.instructions.remove(add_index);
                                block.instruction_spans.remove(add_index);
                            }
                            1 => reader.blocks.get_mut(&add_block).unwrap().instructions[add_index] =
                                MirInstruction::BinOp { dst: result, op: crate::mir::BinaryOp::Add, lhs: rhs, rhs: lhs },
                            2 => reader.blocks.get_mut(&add_block).unwrap().add_instruction(add.clone()),
                            3 | 4 => {
                                for block in reader.blocks.values_mut() {
                                    if matches!(block.terminator, Some(MirInstruction::Return { value: Some(value) }) if value == result) {
                                        block.set_terminator(MirInstruction::Return { value: Some(lhs) });
                                    }
                                }
                                if mutation == 4 {
                                    let mut orphan = BasicBlock::new(BasicBlockId(99998));
                                    orphan.set_terminator(MirInstruction::Return { value: Some(result) });
                                    reader.add_block(orphan);
                                }
                            }
                            5 => {
                                let other = reader.blocks.iter().find_map(|(id, block)|
                                    block.instructions.iter().enumerate().find_map(|(index, instruction)|
                                        (matches!(instruction, MirInstruction::ObjectFieldGet { .. })
                                            && (*id, index) != (read_block, read_index))
                                            .then_some((*id, index, instruction.clone())))).unwrap();
                                reader.blocks.get_mut(&read_block).unwrap().instructions[read_index] = other.2;
                                reader.blocks.get_mut(&other.0).unwrap().instructions[other.1] = read.clone();
                            }
                            6 => {
                                for block in reader.blocks.values_mut() {
                                    if matches!(block.terminator, Some(MirInstruction::Return { value: Some(value) }) if value == result) {
                                        block.terminator = None;
                                    }
                                }
                            }
                            7 => {
                                let mut duplicate = BasicBlock::new(BasicBlockId(99998));
                                duplicate.set_terminator(MirInstruction::Return { value: Some(result) });
                                reader.add_block(duplicate);
                            }
                            _ => unreachable!(),
                        }
                        rearm_children(ledger, &original);
                        let issue = ledger.validate_finalized_child_functions(&changed, false)
                            .expect_err(&format!("same child Add and exact Return cannot drift: mutation={mutation}"));
                        assert!(issue.contains("[freeze:contract]"), "{mutation}: {issue}");
                        assert!(!issue.contains("duplicate-child"), "{issue}");
                    }
                }
                let orphan = BasicBlockId(99998);
                assert!(!reader.blocks.contains_key(&orphan));
                for change in 0..6 {
                    let mut changed = original.clone();
                    let reader = changed.functions.get_mut(symbol).unwrap();
                    match change {
                        0 | 4 if checked.is_some() => {
                            let (normal, _) = checked.unwrap();
                            if change == 0 {
                                reader.blocks.get_mut(&read_block).unwrap().set_terminator(
                                    MirInstruction::Jump { target: normal, edge_args: None },
                                );
                            }
                            let mut isolated = BasicBlock::new(orphan);
                            isolated.set_terminator(read.clone());
                            reader.add_block(isolated);
                        }
                        0 => {
                            let block = reader.blocks.get_mut(&read_block).unwrap();
                            let instruction = block.instructions.remove(read_index);
                            block.instruction_spans.remove(read_index);
                            let mut isolated = BasicBlock::new(orphan);
                            isolated.add_instruction(instruction);
                            isolated.set_terminator(MirInstruction::Return { value: Some(dst) });
                            reader.add_block(isolated);
                        }
                        1..=3 => {
                            let field = if change == 3 {
                                hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(
                                    field.object(), if field.declaration_ordinal() == 0 { 1 } else { 0 },
                                ).unwrap()
                            } else { field };
                            replace_read(reader, if change == 1 { ValueId(9999) } else { dst },
                                         if change == 2 { dst } else { base }, field);
                        }
                        4 => reader.blocks.get_mut(&read_block).unwrap().add_instruction(read.clone()),
                        5 => {
                            let replacement = if symbol == "Counter.read/0" || symbol == "Pair.sum/0" {
                                let replacement = ValueId(99997);
                                reader.blocks.get_mut(&reader.entry_block).unwrap().add_instruction(MirInstruction::Const {
                                    dst: replacement, value: ConstValue::Integer(7),
                                });
                                replacement
                            } else { reader.blocks.values().flat_map(|b| &b.instructions)
                                .find_map(|i| match i {
                                    MirInstruction::Const { value: ConstValue::Integer(7), .. } => i.dst_value(),
                                    _ => None,
                                }).expect("existing null-arm value") };
                            for block in reader.blocks.values_mut() {
                                if matches!(block.terminator, Some(MirInstruction::Return { value: Some(value) }) if value == dst || symbol == "Pair.sum/0") {
                                    block.set_terminator(MirInstruction::Return { value: Some(replacement) });
                                }
                            }
                            let mut isolated = BasicBlock::new(orphan);
                            isolated.set_terminator(MirInstruction::Return { value: Some(dst) });
                            reader.add_block(isolated);
                        }
                        _ => unreachable!(),
                    }
                    rearm_children(ledger, &original);
                    let error = ledger.validate_finalized_child_functions(&changed, false)
                        .expect_err(&format!("mutation {change} must fail child finishing"));
                    assert!(error.contains("[freeze:contract]"), "{change}: {error}");
                    assert!(!error.contains("duplicate-child"), "must exercise the final semantic boundary: {error}");
                }
                if symbol == "Counter.read/0" {
                    // Matching source-row and physical corruption must still
                    // lose the immutable original field-source loan.
                    let site = ledger.local_field_reads.rows().iter()
                        .find(|(_, row)| row.numeric_source().is_some()).unwrap().0.clone();
                    let foreign = hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(field.object(), 1).unwrap();
                    let original_source = ledger.local_field_reads.rows().get(&site).unwrap().source().clone();
                    rearm_children(ledger, &original);
                    let changed_source = crate::mir::normal_callable_semantic_package::LocalFieldReadSourceV1::from_declaration(
                        foreign, original_source.result().clone(), original_source.declared_type_name().map(Into::into));
                    let mut changed = original.clone();
                    replace_read(changed.functions.get_mut(symbol).unwrap(), dst, base, foreign);
                    let outcome = ledger.local_field_reads.with_swapped_source_for_test(&site, changed_source, || {
                        let rows = ledger.local_field_reads.rows();
                        let issue = ledger.recheck_local_field_source_v1(&site, &rows[&site],
                            CallValidationContextV1::Lowering(ledger)).unwrap_err();
                        assert!(issue.contains("integer-field/"), "immutable common source rejects the changed field: {issue}");
                        drop(rows);
                        ledger.validate_finalized_child_functions(&changed, false)
                    });
                    let issue = outcome.unwrap_err();
                    assert!(issue.contains("integer-field/") || issue.contains("ordinary-field-read/")
                        || issue.contains("physical-boundary/finished-sequence"), "{issue}");
                }
                Ok(())
            },
        );
        outcome.unwrap_or_else(|issue| panic!("{symbol}: {issue}"));
        }
    });
}

#[test]
fn indexed_root_field_storage_requires_both_same_site_owners() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "box Page { slot: i64 birth() { me.slot = 7 } }
            static box Main {
                main() { local page = new Page() local ignored = Main.helper() return page.slot }
                helper(): i64 { local page = new Page() local ignored = 30 return page.slot }
            }";
        MirCompiler::with_options(false).compile_normal_with_published(request(Some(text)), |view, _| -> Result<(), String> {
            let source = view.retained_root_source().expect("same common source");
            let ledger = &source.ledger;
            let root = source.owner().unwrap();
            let reads = ledger.local_field_reads.rows();
            let root_site = reads.keys().find(|site| site.owner() == root).unwrap().clone();
            let child_site = reads.keys().find(|site| site.owner() != root).unwrap().clone();
            assert_eq!(root_site.site(), child_site.site(), "same source site under separate owners");
            let root_exit = ledger.source_field_requirement_v1(&root_site)?.unwrap().plan().root().statement().clone();
            let child_exit = ledger.source_field_requirement_v1(&child_site)?.unwrap().plan().root().statement().clone();
            assert_eq!(root_exit, child_exit);
            drop(reads);
            assert!(ledger.root_home_exit_is_complete());
            for site in [&root_site, &child_site] {
                assert!(ledger.take_local_field_read(site, |_| panic!("a finished owner cannot consume twice"))
                    .unwrap_err().contains("root-exit-phase"));
                let key = (site.owner(), root_exit.clone().into());
                let saved = ledger.root_exits.borrow_mut().remove(&key).unwrap();
                assert!(!ledger.root_home_exit_is_complete(), "the sibling owner's row cannot satisfy this exit");
                let sibling = if site.owner() == root { child_site.owner() } else { root };
                assert!(ledger.root_exits.borrow().contains_key(&(sibling, root_exit.clone().into())));
                ledger.root_exits.borrow_mut().insert(key, saved);
                assert!(ledger.root_home_exit_is_complete());
            }
            Ok(())
        }).unwrap();
    });
}

#[test]
fn completed_closed_if_refuses_an_unowned_merge_acquisition() {
    use crate::mir::instruction::DynamicMaterializationOperandV1;
    use crate::mir::normal_callable_semantic_package::{brand_catalog_tests, PackagePhysicalSelectionV1};

    for (open, close) in [("", ""), ("loop(i < 2) {", "i = i + 1 }")] {
        let text = format!("static box Main {{ main() {{
            local i = 0
            {open}
            if i < 0 {{ return i }}
            print(i)
            {close}
            return i
        }} }}");
        let package = brand_catalog_tests::issue_with_brand_catalog_selection(
            &text, PackagePhysicalSelectionV1::ClosedAppExecutable,
        ).unwrap();
        let main = package.declaration_catalog().source_backed_app_main().unwrap();
        let owner = package.batch().declarations()
            .find(|row| row.identity().same_as(main.parser_identity())).unwrap().owner();
        let ledger = &package.ordinary_new_claim_ledger;
        let mut draft = brand_catalog_tests::lower_app_main_for_test(
            &mut crate::mir::MirBuilder::new(), &package, None,
        ).unwrap();
        ledger.seal_physical_observations_v1(owner).unwrap();
        let authorized = ledger.lifecycle_bindings(owner, CallValidationContextV1::Lowering(ledger)).unwrap();
        ledger.validate_artifact_lifecycle_coverage(owner, &draft, &authorized).unwrap();

        let (departure, jump) = {
            let rows = ledger.branch_emissions.0.borrow();
            let merge = rows.values().find_map(|row| row.if_merge.as_ref()).unwrap();
            assert_eq!(merge.jumps.len(), 1, "exactly one source arm reaches the merge");
            merge.jumps[0].clone()
        };
        let input = draft.blocks[&draft.entry_block].instructions.iter().find_map(|row| {
            match row {
                MirInstruction::Const { dst, value: ConstValue::Integer(_) } => Some(*dst),
                _ => None,
            }
        }).unwrap();
        let (fault_frame, fault_landing) = draft.blocks.values().find_map(|block| {
            match block.terminator {
                Some(MirInstruction::Invoke { fault_frame, fault_landing, .. }) => Some((fault_frame, fault_landing)),
                _ => None,
            }
        }).unwrap();
        let id = BasicBlockId(draft.blocks.keys().next_back().unwrap().0 + 1);
        let mut landing = BasicBlock::new(id);
        landing.add_instruction(MirInstruction::InvokeNormalResult {
            invoke_block: departure, dst: draft.next_value_id(),
        });
        landing.set_terminator(jump);
        draft.add_block(landing);
        draft.blocks.get_mut(&departure).unwrap().set_terminator(MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::DynamicMaterializeBorrowed {
                operand: DynamicMaterializationOperandV1::I64(input),
            },
            fault_frame, normal_landing: id, fault_landing,
        });
        draft.update_cfg();
        let error = ledger.validate_artifact_lifecycle_coverage(owner, &draft, &authorized).unwrap_err();
        assert!(error.contains("artifact-unowned-lifecycle-site") && error.contains("DynamicMaterializeBorrowed"),
            "{open}: {error}");
    }
}
