use super::super::super::super::root_cleanup_graph::ordered_paths;
use super::super::super::super::root_home::RootHomeExitEntry;
use super::{origin, RootHomeCleanupOrderV1};
use crate::mir::normal_callable_semantic_package::HomeCleanupActionV1;
use crate::mir::instruction::InvokeOperation;
use crate::mir::{
    BasicBlock, BasicBlockId, EffectMask, MirFunction, MirInstruction, MirType,
    ValueId,
};

fn invoke_end(action: &HomeCleanupActionV1) -> InvokeOperation {
    let HomeCleanupActionV1::Invoke(operation) = action else {
        panic!("Invoke End expected");
    };
    operation.clone()
}

fn fixture() -> (
    RootHomeCleanupOrderV1,
    MirFunction,
    Vec<(BasicBlockId, MirInstruction)>,
) {
    let full = vec![origin(1), origin(2)];
    let order =
        RootHomeCleanupOrderV1::from_sequences(full.clone(), &[full[1].clone()], &full).unwrap();
    let mut function = crate::mir::test_support::function(
        "ordered".into(),
        vec![],
        MirType::Integer,
        EffectMask::PURE,
        BasicBlockId(10),
    );
    function
        .blocks
        .get_mut(&BasicBlockId(10))
        .unwrap()
        .set_terminator(MirInstruction::Jump {
            target: BasicBlockId(0),
            edge_args: None,
        });
    let bindings = vec![
        (
            BasicBlockId(1),
            MirInstruction::Return {
                value: Some(ValueId(0)),
            },
        ),
        (
            BasicBlockId(2),
            MirInstruction::ReturnFault {
                fault_frame: ValueId(9),
            },
        ),
        (
            BasicBlockId(3),
            MirInstruction::Invoke {
                operation: invoke_end(full[0].operation()),
                fault_frame: ValueId(9),
                normal_landing: BasicBlockId(2),
                fault_landing: BasicBlockId(2),
            },
        ),
        (
            BasicBlockId(4),
            MirInstruction::Invoke {
                operation: invoke_end(full[1].operation()),
                fault_frame: ValueId(9),
                normal_landing: BasicBlockId(1),
                fault_landing: BasicBlockId(3),
            },
        ),
        (
            BasicBlockId(0),
            MirInstruction::Jump {
                target: BasicBlockId(4),
                edge_args: None,
            },
        ),
    ];
    for (id, terminal) in &bindings {
        let mut block = BasicBlock::new(*id);
        block.set_terminator(terminal.clone());
        function.add_block(block);
    }
    (order, function, bindings)
}
#[test]
fn root_ordered_paths_preserve_fault_only_obligation() {
    let (order, function, bindings) = fixture();
    ordered_paths::validate(
        &function,
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![],
        },
        &order,
        None,
        &Default::default(),
    )
    .unwrap();
    // The same path owner also stops at an explicit Loop continuation instead
    // of requiring the root Return. Localized operands vary by actual origin.
    let normal = order
        .normal()
        .iter()
        .map(|row| row.operation().clone())
        .collect::<Vec<_>>();
    let residuals = vec![order
        .fault_after_normal_step(0)
        .unwrap()
        .iter()
        .map(|row| row.operation().clone())
        .collect::<Vec<_>>()];
    for localized in [false, true] {
        let mut loop_function = function.clone();
        loop_function
            .blocks
            .get_mut(&BasicBlockId(1))
            .unwrap()
            .set_terminator(MirInstruction::Jump {
                target: BasicBlockId(10),
                edge_args: None,
            });
        let mut loans = std::collections::BTreeMap::new();
        for (id, source) in [
            (BasicBlockId(4), normal[0].clone()),
            (BasicBlockId(3), residuals[0][0].clone()),
        ] {
            let actual = if localized {
                let InvokeOperation::Map(
                    crate::mir::instruction::MapInvokeOperation::End { map },
                ) = invoke_end(&source)
                else {
                    panic!("source End");
                };
                crate::mir::instruction::InvokeOperation::Map(
                    crate::mir::instruction::MapInvokeOperation::End {
                        map: ValueId(map.0 + 100),
                    },
                )
            } else {
                invoke_end(&source)
            };
            let MirInstruction::Invoke { operation, .. } = loop_function
                .blocks
                .get_mut(&id)
                .unwrap()
                .terminator
                .as_mut()
                .unwrap()
            else {
                panic!("Invoke");
            };
            *operation = actual.clone();
            loans.insert(id, (source, HomeCleanupActionV1::from(actual)));
        }
        let mut resolve = |id, source: &HomeCleanupActionV1| {
            let (original, actual) = loans.get(&id).ok_or_else(|| "foreign origin".to_owned())?;
            if original != source {
                return Err("foreign source End".to_owned());
            }
            Ok(actual.clone())
        };
        ordered_paths::validate_to_continuation_v2(
            &loop_function,
            BasicBlockId(0),
            BasicBlockId(1),
            &normal,
            &residuals,
            Some(ValueId(9)),
            &mut resolve,
            &Default::default(),
            &mut |_, _, _| Ok(true),
            None,
        )
        .unwrap();
        assert!(ordered_paths::validate_to_continuation_v2(
            &loop_function,
            BasicBlockId(0),
            BasicBlockId(9),
            &normal,
            &residuals,
            Some(ValueId(9)),
            &mut resolve,
            &Default::default(),
            &mut |_, _, _| Ok(true),
            None,
        )
        .is_err());
        assert!(ordered_paths::validate_to_continuation_v2(
            &loop_function,
            BasicBlockId(0),
            BasicBlockId(4),
            &normal,
            &residuals,
            Some(ValueId(9)),
            &mut resolve,
            &Default::default(),
            &mut |_, _, _| Ok(true),
            None,
        )
        .unwrap_err()
        .contains("early-continuation"));
        // A matching ReturnFault beyond the caller continuation cannot discharge
        // an obligation owned by this cleanup graph.
        let mut crossed = loop_function.clone();
        crossed
            .blocks
            .get_mut(&BasicBlockId(1))
            .unwrap()
            .set_terminator(MirInstruction::Jump {
                target: BasicBlockId(20),
                edge_args: None,
            });
        let mut outside = BasicBlock::new(BasicBlockId(20));
        outside.set_terminator(MirInstruction::ReturnFault {
            fault_frame: ValueId(9),
        });
        crossed.add_block(outside);
        let MirInstruction::Invoke {
            normal_landing,
            fault_landing,
            ..
        } = crossed
            .blocks
            .get_mut(&BasicBlockId(3))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            panic!("fault End");
        };
        *normal_landing = BasicBlockId(1);
        *fault_landing = BasicBlockId(1);
        assert!(ordered_paths::validate_to_continuation_v2(
            &crossed,
            BasicBlockId(0),
            BasicBlockId(1),
            &normal,
            &residuals,
            Some(ValueId(9)),
            &mut resolve,
            &Default::default(),
            &mut |_, _, _| Ok(true),
            None,
        )
        .unwrap_err()
        .contains("fault-continuation"));
        let MirInstruction::Invoke { operation, .. } = loop_function
            .blocks
            .get_mut(&BasicBlockId(3))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            panic!("fault End");
        };
        *operation = invoke_end(&loans[&BasicBlockId(4)].1);
        assert!(ordered_paths::validate_to_continuation_v2(
            &loop_function,
            BasicBlockId(0),
            BasicBlockId(1),
            &normal,
            &residuals,
            Some(ValueId(9)),
            &mut resolve,
            &Default::default(),
            &mut |_, _, _| Ok(true),
            None,
        )
        .unwrap_err()
        .contains("ordered-path/operation"));
    }
}
#[test]
fn root_ordered_paths_reject_joint_record_and_mir_fault_omission() {
    let (order, mut function, mut bindings) = fixture();
    function.blocks.remove(&BasicBlockId(3));
    bindings.retain(|(id, _)| *id != BasicBlockId(3));
    let MirInstruction::Invoke { fault_landing, .. } = &mut bindings[2].1 else {
        panic!("invoke")
    };
    *fault_landing = BasicBlockId(2);
    function
        .blocks
        .get_mut(&BasicBlockId(4))
        .unwrap()
        .set_terminator(bindings[2].1.clone());
    assert!(ordered_paths::validate(
        &function,
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![]
        },
        &order,
        None,
        &Default::default(),
    )
    .unwrap_err()
    .contains("ordered-path/operation"));

    reject_mutated_child_call_cleanup();
    reject_mutated_branch_text_cleanup();
    reject_ending_older_text_before_retained_branch_text();
}

fn reject_ending_older_text_before_retained_branch_text() {
    use crate::mir::{MirCompiler, NormalCompileRequestV1};

    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        r#"static box Main { main() {
            local s = "lit"
            if 1 == 1 {
                local t = "a" + "b"
                if t.length() == 2 { s = s + "!" }
                print(t)
            }
            print(s)
            return 0
        } }"#,
        Default::default(),
    );
    let request = NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default());
    let issue = MirCompiler::with_options(false).compile_normal_with_published::<()>(request, |_, _| {
        panic!("a younger branch Text is still live at the lexical End");
    }).err().expect("the cleanup order must reject before publishing");
    assert!(issue.contains("root-cleanup-order/retained-text-order-unavailable"), "{issue}");
}

fn reject_mutated_branch_text_cleanup() {
    use crate::mir::instruction::StringInvokeOperation;
    use crate::mir::{MirCompiler, NormalCompileRequestV1, NormalPublishedCompileOutcome};

    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        r#"box P { x: i64 birth(v: i64) { me.x = v } }
           static box Main { main() { local older = new P(3)
               local s = "a"
               local t = "d"
               if 1 == 1 { s = "b" + "c" }
               if 1 == 1 { t = "e" + "f" }
               local newer = new P(4)
               print(s)
               print(t)
               return 0
           } }"#,
        Default::default(),
    );
    let outcome = MirCompiler::with_options(false).compile_normal_with_published(
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
        |view, verified| {
            verified.as_ref().map_err(|errors| format!("{errors:?}"))?;
            let main = view.module().get_function("main").unwrap();
            let (fault, first, frame, text, next) = main.blocks.values().find_map(|block| {
                let MirInstruction::Invoke {
                    operation: InvokeOperation::NewBox { .. }, fault_landing, fault_frame, ..
                } = block.terminator.as_ref()? else { return None };
                let first = ordered_paths::skip_until(main, *fault_landing, None).expect("New Fault landing");
                match main.blocks[&first].terminator.as_ref()? {
                    MirInstruction::Invoke {
                        operation: text @ InvokeOperation::String(StringInvokeOperation::EndIfOwned { .. }),
                        normal_landing, ..
                    } => Some((*fault_landing, first, *fault_frame, text.clone(), *normal_landing)),
                    _ => None,
                }
            }).expect("Box acquisition Fault closes the branch text first");
            let second = ordered_paths::skip_until(main, next, None)?;
            let Some(MirInstruction::Invoke {
                operation: other @ InvokeOperation::String(StringInvokeOperation::EndIfOwned { .. }),
                normal_landing: next_home, ..
            }) = &main.blocks[&second].terminator else { panic!("second branch text End") };
            assert_ne!(&text, other);
            let home_block = ordered_paths::skip_until(main, *next_home, None)?;
            let Some(MirInstruction::Invoke { operation: home @ InvokeOperation::HomeRelease { .. }, .. }) =
                &main.blocks[&home_block].terminator else { panic!("older Box End") };
            let expected = [text.clone().into(), other.clone().into(), home.clone().into()];
            let check_path = |function: &MirFunction| ordered_paths::pending_operations(
                function, fault, &expected, Some(frame), &Default::default(),
            );
            check_path(main)?;
            let retained = view.retained_root_source().expect("original allocation");
            retained.visit_finished_text_carriers_v2(view.module(), |_, _| Ok(()))?;
            for mutation in ["omit", "swap", "wrong branch", "record only"] {
                let mut changed = view.module().clone();
                let function = changed.functions.get_mut("main").unwrap();
                let replace = |function: &mut MirFunction, block, replacement: &InvokeOperation| {
                    let Some(MirInstruction::Invoke { operation, .. }) =
                        &mut function.blocks.get_mut(&block).unwrap().terminator else { unreachable!() };
                    *operation = replacement.clone();
                };
                match mutation {
                    "omit" => function.blocks.get_mut(&first).unwrap().set_terminator(
                        MirInstruction::Jump { target: next, edge_args: None },
                    ),
                    "swap" => {
                        replace(function, first, home);
                        replace(function, home_block, &text);
                    }
                    "wrong branch" => replace(function, first, other),
                    "record only" => { function.blocks.remove(&first).unwrap(); }
                    _ => unreachable!(),
                }
                let path_issue = check_path(function).expect_err(mutation);
                let handoff_issue = retained.visit_finished_text_carriers_v2(&changed, |_, _| Ok(()))
                    .expect_err(mutation);
                assert!(path_issue.contains("ordered-path/"), "{mutation}: {path_issue}");
                assert!(handoff_issue.contains("freeze:contract"), "{mutation}: {handoff_issue}");
            }
            Ok(())
        },
    ).expect("checked lexical branch text");
    assert!(matches!(outcome, NormalPublishedCompileOutcome::Consumed(())));
}

fn reject_mutated_child_call_cleanup() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        "box P { x: i64 birth(v: i64) { me.x = v } g(): i64 { return me.x } }
         static box Main { f(a) { return a } main() { local p = new P(4)
             local r = Main.f(1) + (Main.f(2) + p.g()) print(r) return 0 } }",
        Default::default(),
    );
    use crate::mir::{Callee, MirCompiler, NormalCompileRequestV1, NormalPublishedCompileOutcome};
    let outcome = MirCompiler::with_options(false).compile_normal_with_published(
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
        |view, verified| {
            verified.as_ref().map_err(|errors| format!("{errors:?}"))?;
            let main = view.module().get_function("main").unwrap();
            let (fault, frame) = main.blocks.values().find_map(|block| match &block.terminator {
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::Call { call, .. },
                    fault_landing,
                    fault_frame,
                    ..
                }) if matches!(&call.callee, Callee::SameModuleInstance { .. }) => {
                    Some((*fault_landing, *fault_frame))
                }
                _ => None,
            }).expect("instance Call Fault edge");
            let invoke_at = |mut cursor| loop {
                match main.blocks[&cursor].terminator.as_ref().unwrap() {
                    MirInstruction::Invoke { operation, normal_landing, .. } => {
                        break (cursor, operation.clone(), *normal_landing)
                    }
                    MirInstruction::Jump { target, .. } => cursor = *target,
                    other => panic!("expected a cleanup Invoke, found {other:?}"),
                }
            };
            let (first, newest, next) = invoke_at(fault);
            let (_, older, after_carriers) = invoke_at(next);
            let (home_block, home, _) = invoke_at(after_carriers);
            assert!(matches!(newest, InvokeOperation::DynamicCarrierEnd { .. }));
            assert!(matches!(older, InvokeOperation::DynamicCarrierEnd { .. }));
            assert_ne!(newest, older);
            assert!(matches!(home, InvokeOperation::HomeRelease { .. }));
            let expected = [newest.clone().into(), older.clone().into(), home.clone().into()];
            let check_path = |function: &MirFunction| {
                ordered_paths::pending_operations(
                    function, fault, &expected, Some(frame), &Default::default(),
                )
            };
            check_path(main)?;
            let retained = view.retained_root_source().expect("original expression");
            retained.visit_finalized_lexical_call_nodes_v1(
                view.module(), |_, _, _, _, _, _, _| Ok(()),
            )?;
            for mutation in ["omit", "swap", "wrong-carrier"] {
                let mut changed = view.module().clone();
                let function = changed.functions.get_mut("main").unwrap();
                if mutation == "swap" {
                    let Some(MirInstruction::Invoke { operation, .. }) =
                        &mut function.blocks.get_mut(&home_block).unwrap().terminator
                    else { unreachable!() };
                    *operation = newest.clone();
                }
                let row = function.blocks.get_mut(&first).unwrap().terminator.as_mut().unwrap();
                if mutation == "omit" {
                    *row = MirInstruction::Jump { target: next, edge_args: None };
                } else {
                    let MirInstruction::Invoke { operation, .. } = row else { unreachable!() };
                    *operation = if mutation == "swap" { home.clone() } else { older.clone() };
                }
                let issue = check_path(function).expect_err(mutation);
                assert!(issue.contains("ordered-path/operation"), "{mutation}: {issue}");
                let retained_issue = retained.visit_finalized_lexical_call_nodes_v1(
                    &changed, |_, _, _, _, _, _, _| Ok(()),
                ).expect_err(mutation);
                assert!(retained_issue.starts_with("[freeze:contract]"), "{mutation}: {retained_issue}");
                eprintln!("{mutation}: {issue}; {retained_issue}");
            }
            Ok(())
        },
    ).expect("checked source expression");
    assert!(matches!(outcome, NormalPublishedCompileOutcome::Consumed(())));
}
#[test]
fn root_ordered_paths_reject_normal_substitution_fault_retry_and_wrong_outcome() {
    for mutation in 0..3 {
        let (order, mut function, bindings) = fixture();
        let id = if mutation == 0 { 4 } else { 3 };
        let MirInstruction::Invoke {
            operation,
            normal_landing,
            ..
        } = function
            .blocks
            .get_mut(&BasicBlockId(id))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            panic!("invoke")
        };
        match mutation {
            0 => *operation = invoke_end(order.full()[0].operation()),
            1 => *operation = invoke_end(order.full()[1].operation()),
            2 => *normal_landing = BasicBlockId(1),
            _ => unreachable!(),
        }
        assert!(ordered_paths::validate(
            &function,
            &bindings,
            &RootHomeExitEntry::Plain {
                local_bindings: vec![]
            },
            &order,
            None,
            &Default::default(),
        )
        .is_err());
    }
}

#[test]
fn root_ordered_structure_accepts_fault_only_release_without_fixed_count() {
    let (_, mut function, bindings) = fixture();
    super::super::super::super::root_cleanup_graph::ordered_structure::validate_original_with_wrapper(
        &function,
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![],
        },
        Some(crate::mir::instruction::InvokeCallResultKind::I64), &[], None,
    )
    .unwrap();
    // The same structural owner recognizes one explicit caller continuation,
    // while all other outgoing edges and all unreachable owned nodes fail.
    let loop_bindings = bindings
        .iter()
        .filter(|(id, _)| *id != BasicBlockId(1))
        .cloned()
        .collect::<Vec<_>>();
    let validate = |function: &MirFunction, rows: &Vec<(BasicBlockId, MirInstruction)>, stop| {
        super::super::super::super::root_cleanup_graph::ordered_structure::validate_to_continuation_v2(
            function, rows, BasicBlockId(0), stop)
    };
    validate(&function, &loop_bindings, BasicBlockId(1)).unwrap();
    for mutation in 0..6 {
        let mut changed = function.clone();
        let mut rows = loop_bindings.clone();
        let stop = if mutation == 5 {
            BasicBlockId(4)
        } else {
            BasicBlockId(1)
        };
        match mutation {
            0 => {
                let terminal = MirInstruction::ReturnFault {
                    fault_frame: ValueId(9),
                };
                let mut extra = BasicBlock::new(BasicBlockId(8));
                extra.set_terminator(terminal.clone());
                changed.add_block(extra);
                rows.push((BasicBlockId(8), terminal));
            }
            1 | 3 => {
                let terminal = rows
                    .iter_mut()
                    .find(|(id, _)| *id == BasicBlockId(3))
                    .unwrap();
                let MirInstruction::Invoke { normal_landing, .. } = &mut terminal.1 else {
                    panic!("fault End");
                };
                *normal_landing = BasicBlockId(if mutation == 1 { 9 } else { 3 });
                changed
                    .blocks
                    .get_mut(&terminal.0)
                    .unwrap()
                    .set_terminator(terminal.1.clone());
            }
            2 => {
                let mut extra = BasicBlock::new(BasicBlockId(8));
                extra.set_terminator(MirInstruction::Jump {
                    target: BasicBlockId(3),
                    edge_args: None,
                });
                changed.add_block(extra);
            }
            4 => rows.push(bindings[0].clone()),
            5 => {}
            _ => unreachable!(),
        }
        assert!(
            validate(&changed, &rows, stop).is_err(),
            "mutation {mutation}"
        );
    }
    // The Plain entry is an original source continuation, unlike cleanup nodes.
    let phi = MirInstruction::Phi {
        dst: ValueId(30),
        inputs: vec![(BasicBlockId(10), ValueId(31))],
        type_hint: None,
    };
    function
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions
        .push(phi.clone());
    super::super::super::super::root_cleanup_graph::ordered_structure::validate_original_with_wrapper(
        &function,
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![],
        },
        Some(crate::mir::instruction::InvokeCallResultKind::I64), &[], None,
    )
    .expect("source prefix is outside the cleanup instruction owner");
    let boundary = super::super::super::super::physical_boundary::PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function, &bindings,
        &[],
        &[],
        &Default::default(),
        &[],
        &[],
    )
    .unwrap_err();
    assert!(boundary.contains("phi-in-recorded-block"), "{boundary}");
    let roles =
        std::collections::BTreeMap::from([(BasicBlockId(0), (vec![phi].into_boxed_slice(), None))]);
    super::super::super::super::physical_boundary::PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &roles,
        &[],
        &[],
    )
    .expect("independent physical owner still requires the exact source prefix role");
}
#[test]
fn root_ordered_structure_rejects_extra_missing_foreign_cycle_and_duplicate_nodes() {
    for mutation in 0..7 {
        let (_, mut function, mut bindings) = fixture();
        match mutation {
            0 => function
                .blocks
                .get_mut(&BasicBlockId(3))
                .unwrap()
                .instructions
                .push(MirInstruction::Copy {
                    dst: ValueId(30),
                    src: ValueId(31),
                }),
            1 => {
                function.blocks.remove(&BasicBlockId(3));
            }
            2 => {
                bindings.insert(0, (BasicBlockId(8), MirInstruction::Return { value: None }));
            }
            3 => {
                let MirInstruction::Invoke { normal_landing, .. } = &mut bindings[2].1 else {
                    panic!("invoke")
                };
                *normal_landing = BasicBlockId(3);
                function
                    .blocks
                    .get_mut(&BasicBlockId(3))
                    .unwrap()
                    .set_terminator(bindings[2].1.clone());
            }
            4 => {
                bindings.insert(0, bindings[0].clone());
            }
            5 => {
                let mut block = BasicBlock::new(BasicBlockId(8));
                block.set_terminator(MirInstruction::Jump {
                    target: BasicBlockId(3),
                    edge_args: None,
                });
                function.add_block(block);
            }
            6 => function
                .blocks
                .get_mut(&BasicBlockId(3))
                .unwrap()
                .instructions
                .push(MirInstruction::Phi {
                    dst: ValueId(30),
                    inputs: vec![(BasicBlockId(4), ValueId(31))],
                    type_hint: None,
                }),
            _ => unreachable!(),
        }
        assert!(
            super::super::super::super::root_cleanup_graph::ordered_structure::validate_original_with_wrapper(
                &function,
                &bindings,
                &RootHomeExitEntry::Plain {
                    local_bindings: vec![]
                },
                Some(crate::mir::instruction::InvokeCallResultKind::I64), &[], None,
            )
            .is_err(),
            "mutation {mutation}"
        );
    }
    // A source-validated expression may lend one Fault ingress. The same
    // ownership boundary still rejects unknown callers and interior entries.
    let (_, mut function, bindings) = fixture();
    let caller = (
        BasicBlockId(8),
        MirInstruction::Jump {
            target: BasicBlockId(3),
            edge_args: None,
        },
    );
    let mut block = BasicBlock::new(caller.0);
    block.set_terminator(caller.1.clone());
    function.add_block(block);
    let entry = RootHomeExitEntry::Plain {
        local_bindings: vec![],
    };
    let allowed = [caller.clone()];
    let validate = |function: &MirFunction| {
        super::super::super::super::root_cleanup_graph::ordered_structure::validate_original_with_wrapper(
            function, &bindings, &entry, None,
            &[], Some((BasicBlockId(3), &allowed)))
    };
    validate(&function).unwrap();
    super::super::super::super::root_cleanup_graph::validate_projected_ingress(
        &function,
        &bindings,
        BasicBlockId(0),
        Some((BasicBlockId(3), &allowed)),
    )
    .unwrap();
    for (block, target) in [
        (BasicBlockId(9), BasicBlockId(3)),
        (caller.0, BasicBlockId(2)),
    ] {
        let mut changed = function.clone();
        let mut foreign = BasicBlock::new(block);
        foreign.set_terminator(MirInstruction::Jump {
            target,
            edge_args: None,
        });
        changed.blocks.insert(block, foreign);
        assert!(validate(&changed).is_err());
        assert!(
            super::super::super::super::root_cleanup_graph::validate_projected_ingress(
                &changed,
                &bindings,
                BasicBlockId(0),
                Some((BasicBlockId(3), &allowed))
            )
            .is_err()
        );
    }
}

#[test]
fn root_ordered_structure_and_paths_accept_finished_plain_entry_contraction() {
    let (mut order, mut original, mut bindings) = fixture();
    let release = InvokeOperation::ObjectEndIfOwned {
        object: hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(1).unwrap(),
        value: ValueId(2),
        end: Box::new([crate::mir::instruction::ObjectEndStepV1::ReleaseOuter]),
    };
    order.full[1].operation = release.clone().into();
    let (_, row) = bindings.iter_mut().find(|(id, _)| *id == BasicBlockId(4)).unwrap();
    let MirInstruction::Invoke { operation, .. } = row else { panic!("Normal release") };
    *operation = release;
    original.blocks.get_mut(&BasicBlockId(4)).unwrap().set_terminator(row.clone());
    let boundary = super::super::super::super::physical_boundary::PhysicalBoundary::capture_with_source_loop_roles_v2(
        &original, &bindings,
        &[],
        &[],
        &Default::default(),
        &[],
        &[],
    )
    .unwrap();
    let mut function = original.clone();
    let removed = function.blocks.remove(&BasicBlockId(4)).unwrap();
    function
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .set_terminator(removed.terminator.unwrap());
    let mut projection = boundary.project(&function).unwrap();
    let entry = RootHomeExitEntry::Plain {
        local_bindings: vec![],
    };
    super::super::super::super::root_cleanup_graph::ordered_structure::validate_projected(
        &function,
        &bindings,
        &entry,
        &projection,
        None,
        None,
    )
    .unwrap();
    ordered_paths::validate(&function, &bindings, &entry, &order, Some(&projection), &Default::default()).unwrap();
    boundary
        .validate_complete(&function, &mut projection, &bindings)
        .unwrap();
    for end_body in [Vec::new(), vec![crate::mir::instruction::ObjectEndStepV1::ReleaseOuter; 2]] {
        let mut changed = function.clone();
        let Some(MirInstruction::Invoke { operation: InvokeOperation::ObjectEndIfOwned { end, .. }, .. }) =
            &mut changed.blocks.get_mut(&BasicBlockId(0)).unwrap().terminator
        else { panic!("contracted release"); };
        *end = end_body.into_boxed_slice();
        assert!(ordered_paths::validate(&changed, &bindings, &entry, &order, Some(&projection), &Default::default()).is_err());
    }
}
