use super::*;
use crate::mir::normal_callable_semantic_package::{
    brand_catalog_tests, PackagePhysicalSelectionV1,
};

use crate::mir::instruction::StringInvokeOperation;
use crate::mir::resolved_semantics::SourcePathSegmentV1 as Step;

fn with_draft(
    source: &str,
    check: impl FnOnce(&OrdinaryNewClaimLedgerV1, FunctionOwnerIdV1, &MirFunction),
) {
    let package = brand_catalog_tests::issue_with_brand_catalog_selection(
        source,
        PackagePhysicalSelectionV1::ClosedAppExecutable,
    )
    .unwrap();
    let main = package
        .declaration_catalog()
        .source_backed_app_main()
        .unwrap();
    let owner = package
        .batch()
        .declarations()
        .find(|row| row.identity().same_as(main.parser_identity()))
        .unwrap()
        .owner();
    let ledger = &package.ordinary_new_claim_ledger;
    let draft = brand_catalog_tests::lower_app_main_for_test(
        &mut crate::mir::MirBuilder::new(),
        &package,
        None,
    )
    .unwrap();
    ledger.seal_physical_observations_v1(owner).unwrap();
    validate_draft_placement(ledger, owner, &draft).unwrap();

    check(ledger, owner, &draft);
}

#[test]
fn draft_placement_rejects_swapped_branch_and_fault_edges() {
    with_draft(
        r#"static box Main { main() {
                local n = 1
                print("before")
                if n > 0 { print("then") } else { print("else") }
                print("after")
                return 0
            } }"#,
        |ledger, owner, draft| {
            let (site, split) = ledger
                .branch_emissions
                .0
                .borrow()
                .iter()
                .find_map(|(site, row)| row.split.map(|split| (site.clone(), split)))
                .unwrap();
            let mut wrong_arm = draft.clone();
            let block = wrong_arm.blocks.get_mut(&split.0).unwrap();
            let mut branch = block.terminator.clone().unwrap();
            let MirInstruction::Branch {
                then_bb,
                else_bb,
                then_edge_args,
                else_edge_args,
                ..
            } = &mut branch
            else {
                panic!("if branch")
            };
            std::mem::swap(then_bb, else_bb);
            std::mem::swap(then_edge_args, else_edge_args);
            block.set_terminator(branch);
            assert!(validate_draft_placement(ledger, owner, &wrong_arm)
                .unwrap_err()
                .contains("control-placement/branch-edge"));

            let mut wrong_fault = draft.clone();
            let block = wrong_fault
                .blocks
                .values_mut()
                .find(|block| {
                    matches!(
                        block.terminator,
                        Some(MirInstruction::Invoke {
                            operation: InvokeOperation::String(
                                crate::mir::instruction::StringInvokeOperation::Print { .. }
                            ),
                            ..
                        })
                    )
                })
                .unwrap();
            let mut invoke = block.terminator.clone().unwrap();
            let MirInstruction::Invoke {
                normal_landing,
                fault_landing,
                ..
            } = &mut invoke
            else {
                panic!("print Invoke")
            };
            std::mem::swap(normal_landing, fault_landing);
            block.set_terminator(invoke);
            assert!(validate_draft_placement(ledger, owner, &wrong_fault)
                .unwrap_err()
                .contains("control-placement/entry"));

            let mut duplicate = split;
            duplicate.1 = (split.1 .1, split.1 .0);
            assert!(ledger
                .branch_emissions
                .record_split(site.clone(), duplicate)
                .unwrap_err()
                .contains("split recorded twice"));
            assert_eq!(ledger.branch_emissions.0.borrow()[&site].split, Some(split));

            use crate::mir::normal_callable_semantic_package::BranchPointRoleV1 as Role;
            let (block, index) = ledger.branch_emissions.0.borrow()[&site].entry.unwrap();
            ledger.branch_emissions.record_point(site.clone(), (block, index), Role::StatementEntry).unwrap();
            assert!(ledger.branch_emissions.record_point(site.clone(), (block, index + 1), Role::StatementEntry)
                .unwrap_err().contains("control-placement/point-drift"));
            assert_eq!(ledger.branch_emissions.0.borrow()[&site].entry, Some((block, index)));
        },
    );
}

fn print_binding(
    group: &RootLifecyclePrefixBindingGroupV1,
) -> Option<&(BasicBlockId, MirInstruction)> {
    group.bindings().iter().find(|(_, row)| {
        matches!(
            row,
            MirInstruction::Invoke {
                operation: InvokeOperation::String(StringInvokeOperation::Print { .. }),
                ..
            }
        )
    })
}

fn relocated_print(
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    mir: &MirFunction,
    group: &RootLifecyclePrefixBindingGroupV1,
    replacement: &(BasicBlockId, MirInstruction),
) -> Result<(), String> {
    let rows = ledger.branch_emissions.0.borrow();
    let original = group.site().site().node();
    let interval = (0..=original.segments().len()).rev().find_map(|length| {
        let site = SourceNodeSiteV1::from_segments(original.segments()[..length].to_vec());
        rows.get(&(site, owner)).and_then(|row| row.entry.map(|entry| (entry, row.statement_end)))
    }).expect("ordinary statement driver boundary");
    placement::condition_binding_for_test(mir, original, interval, replacement)
}

fn move_invoke(
    mir: &mut MirFunction,
    row: &(BasicBlockId, MirInstruction),
    into: BasicBlockId,
) -> MirInstruction {
    let block = mir.blocks.get_mut(&into).unwrap();
    let MirInstruction::Invoke { operation, .. } = &row.1 else {
        panic!("expected Invoke")
    };
    let mut replacement = block.terminator.clone().unwrap();
    let MirInstruction::Invoke {
        operation: destination,
        ..
    } = &mut replacement
    else {
        panic!("expected Invoke destination")
    };
    *destination = operation.clone();
    block.set_terminator(replacement.clone());
    replacement
}

#[test]
fn draft_placement_rejects_relocated_prints_and_effect_census_drift() {
    with_draft(
        r#"static box Main { main() {
            local i = 0
            print("before")
            loop(i < 2) {
                print("loop-one")
                print("loop-two")
                if i == 1 { print("inner") }
                i = i + 1
            }
            if i < 3 {
                print("then-one")
                print("then-two")
            } else {
                print("else-one")
            }
            print("tail")
            return 0
        } }"#,
        |ledger, owner, draft| {
            CallValidationContextV1::Lowering(ledger)
                    .with_local_call_group_tree_v2(owner, |groups| {
                        let at = |path: &[Step]| {
                            groups
                                .iter()
                                .position(|group| {
                                    group.site().site().node().segments().starts_with(path)
                                        && print_binding(group).is_some()
                                })
                                .unwrap_or_else(|| panic!("print group {path:?}"))
                        };
                        let before = at(&[Step::Body(1)]);
                        let loop_first = at(&[Step::Body(2), Step::LoopBody(0)]);
                        let loop_if = at(&[Step::Body(2), Step::LoopBody(2), Step::IfThen(0)]);
                        let then_first = at(&[Step::Body(3), Step::IfThen(0)]);
                        let then_second = at(&[Step::Body(3), Step::IfThen(1)]);
                        let else_first = at(&[Step::Body(3), Step::IfElse(0)]);
                        for (from, to) in [
                            (loop_first, before),
                            (before, then_first),
                            (loop_first, loop_if),
                            (then_first, then_second),
                            (then_first, else_first),
                        ] {
                            let mut mutated = draft.clone();
                            let original = print_binding(&groups[from]).unwrap();
                            let target = print_binding(&groups[to]).unwrap();
                            let moved = move_invoke(&mut mutated, original, target.0);
                            move_invoke(&mut mutated, target, original.0);
                            let error = relocated_print(ledger, owner, &mutated,
                                &groups[from], &(target.0, moved)).unwrap_err();
                            assert!(
                                error.contains("control-placement/interval"),
                                "{from} → {to}: {error}"
                            );
                        }

                    let loop_site = SourceNodeSiteV1::from_segments(vec![Step::Body(2), Step::LoopBody(0)]);
                    let has_driver_boundary = ledger.branch_emissions.0.borrow()
                        .get(&(loop_site, owner)).is_some_and(|row| row.entry.zip(row.statement_end).is_some());
                    assert!(has_driver_boundary, "the recursive loop uses the statement driver");
                    let row = print_binding(&groups[loop_first]).unwrap();
                    let target = print_binding(&groups[loop_if]).unwrap().0;
                    let changed = displace_invoke(draft, row, target);
                    let error = relocated_print(ledger, owner, &changed,
                        &groups[loop_first], &(target, row.1.clone())).unwrap_err();
                    assert!(error.contains("control-placement/interval"), "{error}");

                        let mut mutated = draft.clone();
                        let row = print_binding(&groups[then_first]).unwrap();
                        let MirInstruction::Invoke { normal_landing, .. } = row.1 else {
                            unreachable!()
                        };
                        mutated.blocks.get_mut(&row.0).unwrap().set_terminator(
                            MirInstruction::Jump {
                                target: normal_landing,
                                edge_args: None,
                            },
                        );
                        let mut missing = groups.to_vec();
                        missing.remove(then_first);
                        let error = placement::validate_groups(ledger, owner, &mutated, &missing)
                            .unwrap_err();
                        assert!(error.contains("effect-census/missing"), "{error}");

                        let mut mutated = draft.clone();
                        let row = print_binding(&groups[before]).unwrap();
                        let unreachable_id =
                            BasicBlockId(mutated.blocks.keys().map(|id| id.0).max().unwrap() + 1);
                        let mut unreachable = crate::mir::BasicBlock::new(unreachable_id);
                        unreachable.set_terminator(row.1.clone());
                        mutated.blocks.insert(unreachable_id, unreachable);
                        let error = relocated_print(ledger, owner, &mutated, &groups[before],
                            &(unreachable_id, row.1.clone())).unwrap_err();
                        assert!(error.contains("control-placement/unreachable"), "{error}");

                        let mut extra = groups.to_vec();
                        extra.push(groups[before].clone());
                        let error = placement::validate_groups(ledger, owner, draft, &extra).unwrap_err();
                        assert!(error.contains("effect-census/extra-or-duplicate"), "{error}");

                        {
                            let mut routes = ledger.lifecycle_local_call_sites.borrow_mut();
                            let effects = routes
                                .effects
                                .get_mut(&owner)
                                .unwrap()
                                .as_mut()
                                .unwrap()
                                .as_mut()
                                .unwrap();
                            let mut duplicated = effects.to_vec();
                            let duplicate = duplicated
                                .iter()
                                .find(|effect| effect.site() == groups[before].site())
                                .unwrap()
                                .clone();
                            duplicated.push(duplicate);
                            *effects = duplicated.into();
                        }
                        let error = validate_draft_placement(ledger, owner, draft).unwrap_err();
                        assert!(error.contains("effect-census/duplicate-source"), "{error}");
                        Ok(())
                    })
                    .unwrap();
        },
    );
}

#[test]
fn draft_placement_rejects_swapped_break_and_continue_arms() {
    for transfer in ["break", "continue"] {
        with_draft(
            &format!(
                "static box Main {{ main() {{
                local i = 0
                loop(i < 5) {{
                    i = i + 1
                    if i == 3 {{ {transfer} }}
                }}
                return i
            }} }}"
            ),
            |ledger, owner, draft| {
                let branch = draft
                    .blocks
                    .iter()
                    .filter_map(|(block, row)| {
                        matches!(row.terminator, Some(MirInstruction::Branch { .. }))
                            .then_some(*block)
                    })
                    .nth(1)
                    .expect("loop and transfer branches");
                let mut changed = draft.clone();
                let block = changed.blocks.get_mut(&branch).unwrap();
                let mut terminator = block.terminator.clone().unwrap();
                let MirInstruction::Branch {
                    then_bb,
                    else_bb,
                    then_edge_args,
                    else_edge_args,
                    ..
                } = &mut terminator
                else {
                    unreachable!()
                };
                std::mem::swap(then_bb, else_bb);
                std::mem::swap(then_edge_args, else_edge_args);
                block.set_terminator(terminator);
                let error = validate_draft_placement(ledger, owner, &changed).unwrap_err();
                assert!(
                    error.contains("control-placement/branch-edge"),
                    "{transfer}: {error}"
                );
            },
        );
    }
    with_draft(
        r#"static box Main { main() {
            local i = 0
            local sum = 0
            loop (i < 3) {
                local j = 0
                loop (j < 2) {
                    j = j + 1
                    if j == 1 { continue }
                    sum = sum + 1
                }
                i = i + 1
            }
            print(sum)
            return 0
        } }"#,
        |ledger, owner, draft| {
            use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
            let (from, target) = {
                let roles = ledger.loop_cond_after_roles.borrow();
                let (inside, edge) = roles.values().find_map(|role| {
                    let proof = role.source_proof_v2();
                    let edge = proof.graph.edges.iter().find(|edge| matches!(edge.source, Edge::Continue(_)))?;
                    Some((role, edge))
                }).unwrap();
                let parent = Step::nearest_enclosing_loop(inside.site().node().segments()).unwrap();
                let outside = roles.values().find(|role| role.site().node().segments() == parent).unwrap();
                (edge.predecessor, outside.source_proof_v2().header())
            };
            ledger.capture_owner_physical_boundary_v1(owner, draft).unwrap();
            let mut changed = draft.clone();
            changed.blocks.get_mut(&from).unwrap().set_terminator(
                MirInstruction::Jump { target, edge_args: None },
            );
            changed.update_cfg();
            assert!(ledger.capture_owner_physical_boundary_v1(owner, &changed).is_err());
        },
    );
}

fn displace_invoke(
    draft: &MirFunction,
    original: &(BasicBlockId, MirInstruction),
    target: BasicBlockId,
) -> MirFunction {
    let mut changed = draft.clone();
    let MirInstruction::Invoke { normal_landing, .. } = original.1 else {
        panic!("expected Invoke")
    };
    changed
        .blocks
        .get_mut(&original.0)
        .unwrap()
        .set_terminator(MirInstruction::Jump {
            target: normal_landing,
            edge_args: None,
        });
    // Leave the target's original Branch/Jump and its edges intact to
    // isolate placement from the independent branch-geometry check.
    let target = changed.blocks.get_mut(&target).unwrap();
    target.instructions.push(original.1.clone());
    target.instruction_spans.push(crate::ast::Span::unknown());
    changed
}

#[test]
fn draft_placement_rejects_prints_crossing_pure_control_boundaries() {
    for control in ["if i < 2 { i = i + 1 }", "loop(i < 2) { i = i + 1 }"] {
        with_draft(
            &format!(
                r#"static box Main {{ main() {{
                local i = 0
                print("before")
                {control}
                print("after")
                return 0
            }} }}"#
            ),
            |ledger, owner, draft| {
                CallValidationContextV1::Lowering(ledger)
                    .with_local_call_group_tree_v2(owner, |groups| {
                        let branch = draft
                            .blocks
                            .iter()
                            .find_map(|(id, block)| {
                                matches!(block.terminator, Some(MirInstruction::Branch { .. }))
                                    .then_some(*id)
                            })
                            .unwrap();
                        let records = ledger.branch_emissions.0.borrow();
                        let (before_branch, _) = records
                            .iter()
                            .find(|((site, _), _)| site.segments() == [Step::Body(2)])
                            .unwrap()
                            .1
                            .entry
                            .unwrap();
                        let directions = if control.starts_with("loop") {
                            vec![(1, branch), (3, before_branch)]
                        } else {
                            vec![(3, before_branch)]
                        };
                        for (index, target) in directions {
                            let position = groups
                                .iter()
                                .position(|group| {
                                    group
                                        .site()
                                        .site()
                                        .node()
                                        .segments()
                                        .starts_with(&[Step::Body(index)])
                                        && print_binding(group).is_some()
                                })
                                .unwrap();
                            let row = print_binding(&groups[position]).unwrap();
                            let changed = displace_invoke(draft, row, target);
                            let error = relocated_print(ledger, owner, &changed,
                                &groups[position], &(target, row.1.clone())).unwrap_err();
                            assert!(
                                error.contains("control-placement/interval"),
                                "{control} statement {index}: {error}"
                            );
                        }
                        Ok(())
                    })
                    .unwrap();
            },
        );
    }
}

#[test]
fn draft_placement_rejects_displaced_condition_calls() {
    use crate::mir::compiler::{MirCompiler, NormalCompileRequestV1};

    for (control, is_loop) in [
        ("loop(Main.pred(i)) { i = i + 1 }", true),
        ("if Main.pred(i) && Main.pred(i + 1) { i = i + 1 }", false),
    ] {
        let text = format!(
            "static box Main {{
                pred(v: i64) {{ return v < 2 }}
                main() {{
                    local i = 0
                    {control}
                    return i
                }}
            }}"
        );
        let source = crate::mir::test_support::callable_source(&text, Default::default());
        let request =
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default());
        MirCompiler::with_options(false)
            .compile_normal_with_published(request, |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let draft = &view.module().functions["main"];
                let geometry = FunctionVerificationGeometry::new(draft);
                let dominators = geometry.dominators();
                let calls: Vec<_> = draft
                    .blocks
                    .iter()
                    .filter_map(|(id, block)| {
                        let row = block.terminator.as_ref()?;
                        matches!(
                            row,
                            MirInstruction::Invoke {
                                operation: InvokeOperation::Call { .. },
                                ..
                            }
                        )
                        .then(|| (*id, row.clone()))
                    })
                    .collect();
                assert_eq!(calls.len(), if is_loop { 1 } else { 2 });
                let dominates = |start, end| dominators.dominates(start, end);
                let row = calls
                    .iter()
                    .find(|row| calls.iter().all(|first| dominates(first.0, row.0)))
                    .unwrap();
                let source_site = SourceNodeSiteV1::from_segments(vec![Step::Body(1)]);
                // Publication may reindex the draft. Locate the same control
                // points from the fixture's finished CFG when mutating it.
                let (site, entry, split, target) = if is_loop {
                    let header = draft
                        .blocks
                        .iter()
                        .find_map(|(id, block)| {
                            let Some(MirInstruction::Jump { target, .. }) = block.terminator else {
                                return None;
                            };
                            (*id != target && dominates(target, *id)).then_some(target)
                        })
                        .expect("loop backedge target");
                    let MirInstruction::Invoke { normal_landing, .. } = row.1 else {
                        unreachable!()
                    };
                    (
                        Step::LoopCondition,
                        (header, 0),
                        normal_landing,
                        draft.entry_block,
                    )
                } else {
                    let after_if = draft
                        .blocks
                        .iter()
                        .find_map(|(id, block)| {
                            matches!(block.terminator, Some(MirInstruction::Return { .. }))
                                .then_some(*id)
                        })
                        .expect("normal return after the if");
                    let branches = draft
                        .blocks
                        .iter()
                        .filter_map(|(id, block)| {
                            (matches!(block.terminator, Some(MirInstruction::Branch { .. }))
                                && dominates(*id, after_if))
                            .then_some(*id)
                        })
                        .collect::<Vec<_>>();
                    let split = *branches
                        .iter()
                        .find(|candidate| {
                            branches
                                .iter()
                                .all(|earlier| dominates(*earlier, **candidate))
                        })
                        .expect("branch entering the if arms");
                    let first = calls
                        .iter()
                        .find(|first| dominates(first.0, row.0) && first.0 != row.0)
                        .unwrap();
                    let branch = draft.blocks.values().find_map(|block| match block.terminator {
                        Some(MirInstruction::Branch { then_bb, .. }) if dominates(then_bb, row.0)
                            && dominates(first.0, block.id) => Some(then_bb),
                        _ => None,
                    }).expect("short-circuit right entry");
                    (Step::Rhs, (branch, 0), split, after_if)
                };
                assert_ne!(row.0, target);
                let source = crate::mir::resolved_semantics::SourcePathV1::from_node(&source_site)
                    .child(site)
                    .node();
                let end = (split, draft.blocks[&split].draft_instruction_count());
                placement::condition_binding_for_test(draft, &source, (entry, Some(end)), row)?;
                let changed = displace_invoke(draft, row, target);
                let rebound = (target, row.1.clone());
                let error = placement::condition_binding_for_test(
                    &changed,
                    &source,
                    (entry, Some(end)),
                    &rebound,
                )
                .unwrap_err();
                assert!(
                    error.contains("control-placement/interval"),
                    "{control}: {error}"
                );
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn draft_placement_uses_exclusive_exit_and_instruction_order() {
    use super::placement::contains;
    let interval = ((1, 2), Some((1, 4)));
    let dominates = |a, b| a == b;
    assert!(!contains(interval, (1, 1), dominates));
    assert!(contains(interval, (1, 2), dominates));
    assert!(contains(interval, (1, 3), dominates));
    assert!(!contains(interval, (1, 4), dominates));
    assert!(!contains(interval, (2, 3), dominates));
}

#[test]
fn completed_loop_draft_refuses_a_false_arm_that_bypasses_its_port() {
    use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
    with_draft(
        "static box Main { main() {
            local i = 0
            loop(i < 5) {
                if i == 2 { break }
                i = i + 1
            }
            return i
        } }",
        |ledger, owner, draft| {
            let mut changed = draft.clone();
            {
                let roles = ledger.loop_cond_after_roles.borrow();
                let proof = roles.values().next().unwrap().source_proof_v2();
                let branch = proof.graph.condition.0;
                let port = proof.graph.edges.iter().find(|edge| edge.source == Edge::ConditionFalse).unwrap();
                let other = proof.graph.edges.iter().find(|edge| matches!(edge.source, Edge::Break(_))).unwrap();
                let mut rewritten = changed.blocks[&branch].terminator.clone().unwrap();
                let MirInstruction::Branch { else_bb, .. } = &mut rewritten else { unreachable!() };
                assert_eq!(*else_bb, port.predecessor);
                assert!(matches!(changed.blocks[&port.predecessor].terminator,
                    Some(MirInstruction::Jump { target, .. }) if target == port.target));
                *else_bb = other.predecessor;
                changed.blocks.get_mut(&branch).unwrap().set_terminator(rewritten);
            }
            changed.update_cfg();
            let error = validate_draft_placement(ledger, owner, &changed).unwrap_err();
            assert!(error.contains("control-placement/branch-edge"), "{error}");
            let error = ledger.capture_owner_physical_boundary_v1(owner, &changed).unwrap_err();
            assert!(error.contains("source-loop/condition-branch"), "{error}");
            ledger.root_local_call_bindings.borrow_mut().remove(&owner);
            ledger.loop_cond_after_roles.borrow_mut().retain(|(actual, _), _| *actual != owner);
            ledger.branch_emissions.0.borrow_mut().retain(|(_, actual), _| *actual != owner);
            let original = ledger.completion_for_owner(owner).unwrap().cleanup().root_flow().unwrap();
            assert_eq!(original.expression_plans().iter().filter(|plan| plan.loop_product_v2().is_some()).count(), 1);
            let error = validate_draft_placement(ledger, owner, draft).unwrap_err();
            assert!(error.contains("loop-census/group-missing"), "{error}");
        },
    );
}

#[test]
fn completed_loop_draft_refuses_a_lost_false_edge_and_exchanged_loop_rows() {
    with_draft(
        "static box Main { main() {
            local i = 0
            loop(i < 5) {
                if i == 2 { break }
                i = i + 1
            }
            return i
        } }",
        |ledger, owner, draft| {
            let (branch, header, after) = {
                let roles = ledger.loop_cond_after_roles.borrow();
                let graph = &roles.values().next().unwrap().source_proof_v2().graph;
                (graph.condition.0, graph.header, graph.after_block().unwrap())
            };
            // The condition keeps only its true arm.
            let mut lost = draft.clone();
            let Some(MirInstruction::Branch { then_bb, .. }) = lost.blocks[&branch].terminator.clone()
            else { unreachable!() };
            lost.blocks.get_mut(&branch).unwrap().set_terminator(
                MirInstruction::Jump { target: then_bb, edge_args: None });
            lost.update_cfg();
            let error = ledger.capture_owner_physical_boundary_v1(owner, &lost).unwrap_err();
            assert!(error.contains("source-loop/condition-branch"), "{error}");
            // The Header Phi and the After Phi of the one carrier trade places.
            let phi = |block: &crate::mir::BasicBlockId| draft.blocks[block].instructions.iter()
                .position(|row| matches!(row, MirInstruction::Phi { .. })).unwrap();
            let (at_header, at_after) = (phi(&header), phi(&after));
            let mut exchanged = draft.clone();
            exchanged.blocks.get_mut(&header).unwrap().instructions[at_header] =
                draft.blocks[&after].instructions[at_after].clone();
            exchanged.blocks.get_mut(&after).unwrap().instructions[at_after] =
                draft.blocks[&header].instructions[at_header].clone();
            exchanged.update_cfg();
            let error = ledger.capture_owner_physical_boundary_v1(owner, &exchanged).unwrap_err();
            assert!(error.contains("source-loop/original-write"), "{error}");
        },
    );
}

#[test]
fn completed_function_return_census_refuses_extra_missing_and_duplicate_exits() {
    for (open, close) in [("", ""), ("loop(i < 2) {", "i = i + 1 }")] {
        with_draft(
            &format!("static box Main {{ main() {{
                local i = 0
                {open}
                if i < 1 {{ print(i) }}
                {close}
                return i
            }} }}"),
            |ledger, owner, draft| {
                let extra = ledger.branch_emissions.0.borrow().values()
                    .find_map(|row| row.if_merge.as_ref().and_then(|merge| merge.jumps.first()))
                    .unwrap().0;
                let value = draft.blocks[&draft.entry_block].instructions.iter()
                    .find_map(|row| match row {
                        MirInstruction::Const { dst, value: crate::mir::ConstValue::Integer(_) } => Some(*dst),
                        _ => None,
                    }).unwrap();
                let mut changed = draft.clone();
                changed.blocks.get_mut(&extra).unwrap().set_terminator(
                    MirInstruction::Return { value: Some(value) },
                );
                changed.update_cfg();
                // Project the intact draft so the mutation reaches the completed Return check.
                let boundary = ledger.capture_owner_physical_boundary_v1(owner, draft).unwrap();
                let projection = boundary.project(draft).unwrap();
                ledger.validate_root_home_exit(owner, draft, Some(&projection)).unwrap();
                assert!(ledger.validate_root_home_exit(owner, &changed, Some(&projection))
                    .unwrap_err().contains("root-exit-return-census"), "{open}");

                let returned = draft.blocks.values().find(|block| {
                    matches!(block.terminator, Some(MirInstruction::Return { .. }))
                }).unwrap().id;
                let mut changed = draft.clone();
                changed.blocks.get_mut(&returned).unwrap().set_terminator(
                    MirInstruction::Jump { target: returned, edge_args: None },
                );
                changed.update_cfg();
                assert!(ledger.validate_root_home_exit(owner, &changed, Some(&projection)).is_err(),
                    "{open}: missing Return");

                let mut exits = ledger.root_exits.borrow_mut();
                let bindings = exits.values_mut().find_map(|row| match row {
                    RootHomeExitProgress::Emitted { bindings, .. } => Some(bindings),
                    _ => None,
                }).unwrap();
                let duplicate = bindings.iter().find(|(_, row)| matches!(row, MirInstruction::Return { .. }))
                    .unwrap().clone();
                bindings.push(duplicate);
                drop(exits);
                assert!(ledger.validate_root_home_exit(owner, draft, Some(&projection)).is_err(),
                    "{open}: duplicate Return record");
            },
        );
    }
    with_draft("static box Main { main() {
        local i = 0
        loop(i < 2) {
            if i < 1 { return i }
            i = i + 1
        }
        return i
    } }", |ledger, owner, draft| {
        let boundary = ledger.capture_owner_physical_boundary_v1(owner, draft).unwrap();
        let projection = boundary.project(draft).unwrap();
        ledger.validate_root_home_exit(owner, draft, Some(&projection)).unwrap();
        let body_exit = ledger.root_exits.borrow().iter().find_map(|((actual, key), progress)| {
            if *actual != owner || Step::nearest_enclosing_loop(key.explicit_site()?.node().segments()).is_none() {
                return None;
            }
            let RootHomeExitProgress::Emitted { bindings, .. } = progress else { return None; };
            bindings.iter().find_map(|(block, row)| matches!(row, MirInstruction::Return { .. }).then_some(*block))
        }).expect("original ordinary Return inside loop");
        let entry_value = draft.blocks[&draft.entry_block].instructions.iter().find_map(|row| match row {
            MirInstruction::Const { dst, value: crate::mir::ConstValue::Integer(0) } => Some(*dst),
            _ => None,
        }).unwrap();
        let mut missing = draft.clone();
        missing.blocks.get_mut(&body_exit).unwrap().set_terminator(
            MirInstruction::Jump { target: body_exit, edge_args: None },
        );
        missing.update_cfg();
        assert!(ledger.validate_root_home_exit(owner, &missing, Some(&projection)).is_err());

        let mut changed = draft.clone();
        changed.blocks.get_mut(&body_exit).unwrap()
            .set_terminator(MirInstruction::Return { value: Some(entry_value) });
        assert!(ledger.validate_root_home_exit(owner, &changed, Some(&projection)).is_err());

        let mut extra = draft.clone();
        let dead = BasicBlockId(draft.blocks.keys().map(|block| block.as_u32()).max().unwrap() + 1);
        let mut block = crate::mir::BasicBlock::new(dead);
        block.set_terminator(MirInstruction::Return { value: Some(entry_value) });
        extra.blocks.insert(dead, block);
        extra.update_cfg();
        let error = ledger.validate_root_home_exit(owner, &extra, Some(&projection)).unwrap_err();
        assert!(error.contains("root-exit-return-census"), "{error}");
    });
}

#[test]
fn completed_if_merge_census_refuses_an_unobserved_source_join() {
    completed_if_refuses_a_continuation_from_a_closed_arm();
    with_draft(r#"static box Main { main() {
        local a = [1, 2]
        local s = null
        local d = a[1]
        if a[0] == 1 {
            s = a[1]
            d = a[0]
        }
        print(s)
        print(d)
        return 0
    } }"#, |ledger, owner, draft| {
        ledger.capture_owner_physical_boundary_v1(owner, draft).unwrap();
    });
    with_draft(r#"static box Main { main() {
        local a = [7, 8]
        local i = 0
        loop(i < 2) {
            local x = 0
            local y = 3
            if i == 1 {
                x = a[0]
                y = a[1]
            }
            print(x)
            print(y)
            i = i + 1
        }
        return 0
    } }"#, crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::assert_branch_acquisition_order);
    for (open, close) in [("", ""), ("loop(i < 2) {", "i = i + 1 }")] {
        let source = format!("static box Main {{ main() {{
            local i = 0
            local x = 9
            {open}
            if i < 1 {{ x = 2 }} else {{ x = 3 }}
            print(x)
            {close}
            return 0
        }} }}");
        with_draft(&source, |ledger, owner, draft| {
            let mut branches = ledger.branch_emissions.0.borrow_mut();
            let row = branches.values_mut().find(|row| {
                row.if_merge.as_ref().is_some_and(|merge| !merge.scalars.is_empty())
            }).expect("the source needs a scalar join");
            let original = row.if_merge.take().unwrap();
            let target = original.condition.merge();
            let split = original.condition.block();
            let value = original.scalars[0].relation().values().0;
            drop(branches);
            assert!(ledger.capture_owner_physical_boundary_v1(owner, draft)
                .unwrap_err().contains("if-form/merge-census"), "{open}");
            ledger.branch_emissions.0.borrow_mut().values_mut()
                .find(|row| row.split.is_some_and(|row| row.0 == split))
                .unwrap().if_merge = Some(original);

            for swap in [true, false] {
                let mut changed = draft.clone();
                let prior = changed.blocks[&changed.entry_block].instructions.iter()
                    .find_map(|row| match row {
                        MirInstruction::Const { dst, value: crate::mir::ConstValue::Integer(_) } => Some(*dst),
                        _ => None,
                    }).unwrap();
                let phi = changed.blocks.get_mut(&target).unwrap().instructions.iter_mut()
                    .find(|row| row.dst_value() == Some(value)).unwrap();
                let MirInstruction::Phi { inputs, .. } = phi else { unreachable!() };
                if swap {
                    let first = inputs[0].1;
                    inputs[0].1 = inputs[1].1;
                    inputs[1].1 = first;
                } else {
                    inputs[0].1 = prior;
                }
                assert!(ledger.capture_owner_physical_boundary_v1(owner, &changed).is_err(), "{open}: swap={swap}");
            }

            let original_value = draft.blocks[&draft.entry_block].instructions.iter().find_map(|row| match row {
                MirInstruction::Const { dst, value: crate::mir::ConstValue::Integer(9) } => Some(*dst),
                _ => None,
            }).unwrap();
            let mut changed = draft.clone();
            let body = changed.blocks.get_mut(&target).unwrap();
            let index = body.instructions.iter().position(|row| row.dst_value() == Some(value)).unwrap();
            body.instructions.remove(index);
            body.instruction_spans.remove(index);
            for body in changed.blocks.values_mut() {
                for row in body.instructions.iter_mut().chain(body.terminator.iter_mut()) {
                    row.rewrite_value_uses(|operand| {
                        if *operand == value { *operand = original_value; }
                    });
                }
            }
            let geometry = crate::mir::verification::geometry::FunctionVerificationGeometry::new(&changed);
            assert!(geometry.ssa_errors().is_empty(), "{open}: {:?}", geometry.ssa_errors());
            assert!(geometry.dominance_errors().is_empty(), "{open}: {:?}", geometry.dominance_errors());
            assert!(super::super::super::branch_source_index::validate_completed_if_merges_v1(
                ledger, owner, &changed,
            ).is_err(), "{open}: replacing every read with a dominating stale value hid the missing Phi");
        });
    }
}

#[test]
fn completed_if_merge_census_allows_only_absent_unused_generic_phis() {
    with_draft(
        "static box Main { main() {
            local i = 0
            local unused = 9
            if i < 1 { unused = 2 } else { unused = 3 }
            print(i)
            return 0
        } }",
        |ledger, owner, draft| {
            use super::super::super::branch_source_index::validate_completed_if_merges_v1;
            let (target, value) = {
                let rows = ledger.branch_emissions.0.borrow();
                let merge = rows.values().find_map(|row| row.if_merge.as_ref()).unwrap();
                assert!(merge.scalars.is_empty());
                let (target, phi) = merge.bindings.first().unwrap().original().unwrap();
                (*target, phi.dst_value().unwrap())
            };
            validate_completed_if_merges_v1(ledger, owner, draft).unwrap();
            let mut changed = draft.clone();
            let body = changed.blocks.get_mut(&target).unwrap();
            let index = body.instructions.iter().position(|row| row.dst_value() == Some(value)).unwrap();
            body.instructions.remove(index);
            body.instruction_spans.remove(index);
            validate_completed_if_merges_v1(ledger, owner, &changed).unwrap();

            let returned = changed.blocks.values_mut().find(|body| {
                matches!(body.terminator, Some(MirInstruction::Return { .. }))
            }).unwrap();
            returned.return_env = Some(vec![value]);
            assert!(validate_completed_if_merges_v1(ledger, owner, &changed)
                .unwrap_err().contains("if-form/merge-census"));
            let returned = changed.blocks.values_mut().find(|body| body.return_env == Some(vec![value])).unwrap();
            returned.return_env = None;
            returned.set_terminator(MirInstruction::Return { value: Some(value) });
            assert!(validate_completed_if_merges_v1(ledger, owner, &changed)
                .unwrap_err().contains("if-form/merge-census"));
        },
    );
}


#[test]
fn capture_rejects_a_changed_live_preheader_value() {
    with_draft("static box Main { main() {
        local i = 0
        loop(i < 3) { i = i + 1 }
        return i
    } }", |ledger, owner, draft| {
        let mut changed = draft.clone();
        use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
        let roles = ledger.loop_cond_after_roles.borrow();
        let graph = &roles.values().next().unwrap().source_proof_v2().graph;
        let edge = graph.edges.iter().find(|edge| edge.source == Edge::LoopEntry).unwrap();
        let mut input = edge.values[0].localized.values().0;
        drop(roles);
        loop {
            let row = changed.blocks.values_mut().flat_map(|block| &mut block.instructions)
                .find(|row| row.dst_value() == Some(input)).unwrap();
            match row {
                MirInstruction::Copy { src, .. } => input = *src,
                MirInstruction::Const { value, .. } => {
                    assert_eq!(*value, crate::mir::ConstValue::Integer(0));
                    *value = crate::mir::ConstValue::Integer(1);
                    break;
                }
                _ => panic!("live preheader initializer"),
            }
        }
        let error = validate_draft_placement(ledger, owner, &changed).unwrap_err();
        assert!(error.contains("source-loop/original-producer-drift"), "{error}");
        let error = ledger.capture_owner_physical_boundary_v1(owner, &changed).unwrap_err();
        assert!(error.contains("local-ssa-correspondence/original-producer"), "{error}");
    });
}

#[test]
fn statement_boundary_rejects_a_normal_path_around_an_intact_effect() {
    completed_statements_reject_a_normal_edge_past_the_next_statement();
    with_draft(r#"static box Main { main() {
        local i = 0
        loop(i < 2) {
            print("loop")
            i = i + 1
        }
        return i
    } }"#, |ledger, owner, draft| {
        let site = SourceNodeSiteV1::from_segments(vec![Step::Body(1), Step::LoopBody(0)]);
        let (entry, exit) = {
            let records = ledger.branch_emissions.0.borrow();
            let row = &records[&(site.clone(), owner)];
            (row.entry.unwrap(), row.statement_end.unwrap())
        };
        let (print_block, printed) = CallValidationContextV1::Lowering(ledger)
            .with_local_call_group_tree_v2(owner, |groups| {
                Ok(groups.iter().filter(|group| group.site().site().node().segments().starts_with(site.segments()))
                    .find_map(print_binding).expect("the actual loop Print").clone())
            }).unwrap();
        let MirInstruction::Invoke { normal_landing, .. } = printed else { panic!("loop print") };
        let condition = draft.blocks.values().find_map(|block| match block.terminator {
            Some(MirInstruction::Branch { condition, .. }) => Some(condition),
            _ => None,
        }).unwrap();
        let mut changed = draft.clone();
        let moved = BasicBlockId(draft.blocks.keys().map(|id| id.as_u32()).max().unwrap() + 1);
        let mut block = crate::mir::BasicBlock::new(moved);
        block.set_terminator(printed.clone());
        changed.blocks.insert(moved, block);
        changed.blocks.get_mut(&print_block).unwrap().set_terminator(MirInstruction::Branch {
            condition, then_bb: moved, else_bb: normal_landing, then_edge_args: None, else_edge_args: None,
        });
        changed.update_cfg();
        let error = placement::condition_binding_for_test(&changed, &site, (entry, Some(exit)), &(moved, printed))
            .unwrap_err();
        assert!(error.contains("control-placement/effect-bypass"), "{error}");
    });
}

fn completed_statements_reject_a_normal_edge_past_the_next_statement() {
    with_draft(r#"static box Main { main() {
        local i = 0
        loop(i < 2) {
            i = i + 1
            if i > 1 { print(1) }
            print(2)
        }
        return i
    } }"#, |ledger, owner, draft| {
        let site = SourceNodeSiteV1::from_segments(vec![Step::Body(1), Step::LoopBody(1)]);
        let next = SourceNodeSiteV1::from_segments(vec![Step::Body(1), Step::LoopBody(2)]);
        let records = ledger.branch_emissions.0.borrow();
        let merge = records[&(site, owner)].if_merge.as_ref().unwrap();
        let targets = merge.condition.arms();
        let from = merge.jumps.iter().find(|(block, _)| *block == targets.1).unwrap().0;
        let target = records[&(next, owner)].statement_end.unwrap().0;
        let mut changed = draft.clone();
        changed.blocks.get_mut(&from).unwrap().set_terminator(MirInstruction::Branch {
            condition: merge.condition.values().1,
            then_bb: merge.condition.merge(),
            else_bb: target,
            then_edge_args: None,
            else_edge_args: None,
        });
        drop(records);
        changed.update_cfg();
        for error in [
            validate_draft_placement(ledger, owner, &changed).unwrap_err(),
            ledger.capture_owner_physical_boundary_v1(owner, &changed).unwrap_err(),
        ] {
            assert!(error.contains("control-placement/statement-continuation"), "{error}");
        }
    });
}

fn completed_if_refuses_a_continuation_from_a_closed_arm() {
    with_draft(r#"static box Main { main() {
        local i = 0
        if i == 0 { return 1 }
        print(2)
        return 0
    } }"#, |ledger, owner, draft| {
        let mut changed = draft.clone();
        let records = ledger.branch_emissions.0.borrow();
        let merge = records.values().find_map(|row| row.if_merge.as_ref()).unwrap();
        let (then_arm, _) = merge.condition.arms();
        let Some(MirInstruction::Jump { target, edge_args: None }) = changed.blocks[&then_arm].terminator else {
            panic!("independent arm jump to the Return");
        };
        changed.blocks.get_mut(&then_arm).unwrap().set_terminator(MirInstruction::Branch {
            condition: merge.condition.values().1, then_bb: merge.condition.merge(), else_bb: target,
            then_edge_args: None, else_edge_args: None,
        });
        drop(records);
        changed.update_cfg();
        let error = super::super::super::branch_source_index::validate_completed_if_merges_v1(
            ledger, owner, &changed,
        ).unwrap_err();
        assert!(error.contains("if-form/merge-census"), "{error}");
        let error = ledger.capture_owner_physical_boundary_v1(owner, &changed).unwrap_err();
        assert!(error.contains("root-exit-binding-drift"), "{error}");
    });
}
