use crate::mir::verification::geometry::FunctionVerificationGeometry;
use super::super::super::super::root_cleanup_graph::{ordered_paths::{self, BodyFaultPath}, ordered_structure, FaultOrderV1};
use super::super::super::super::root_home::RootHomeExitEntry;
use super::{origin, RootHomeCleanupOrderV1};
use crate::mir::normal_callable_semantic_package::HomeCleanupActionV1;
use crate::mir::instruction::InvokeOperation;
use crate::mir::{
    BasicBlock, BasicBlockId, EffectMask, MirFunction, MirInstruction, MirType,
    ValueId,
};

fn locals(actions: &[HomeCleanupActionV1]) -> FaultOrderV1 {
    FaultOrderV1::locals(actions.to_vec())
}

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
        &Default::default(), &Default::default(),
    )
    .unwrap();
    // The same path owner also stops at an explicit Loop continuation instead
    // of requiring the root Return. Localized operands vary by actual origin.
    let normal = order
        .normal()
        .iter()
        .map(|row| row.operation().clone())
        .collect::<Vec<_>>();
    let residuals = vec![FaultOrderV1::locals(order
        .fault_after_normal_step(0)
        .unwrap()
        .iter()
        .map(|row| row.operation().clone())
        .collect())];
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
            (BasicBlockId(3), residuals[0].actions()[0].clone()),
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
    let issue = ordered_paths::validate(
        &function,
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![]
        },
        &order,
        None,
        &Default::default(), &Default::default(),
    )
    .unwrap_err();
    assert!(issue.contains("ordered-path/operation"), "{issue}");
    eprintln!("FC-1 joint-record-and-mir: {issue}");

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
                function, fault, &locals(&expected), Some(frame), &Default::default(),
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
                    function, fault, &locals(&expected), Some(frame), &Default::default(),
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
            &Default::default(), &Default::default(),
        )
        .is_err());
    }
}

fn check_fixture_fault(function: &MirFunction, path: &BodyFaultPath<'_>) -> Result<(), String> {
    let invoke = BasicBlockId(4);
    let expected = origin(1);
    ordered_paths::pending_operations(
        function, BasicBlockId(3), &locals(&[expected.operation().clone()]), Some(ValueId(9)),
        &path.from_invoke(invoke),
    )?;
    path.check_incoming(&FunctionVerificationGeometry::new(function))
}

#[test]
fn root_ordered_structure_accepts_fault_only_release_without_fixed_count() {
    let (_, mut function, bindings) = fixture();
    let path = BodyFaultPath::default();
    check_fixture_fault(&function, &path).unwrap();
    ordered_structure::validate_original_with_wrapper(
        &FunctionVerificationGeometry::new(&function),
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![],
        },
        Some(crate::mir::instruction::InvokeCallResultKind::I64), &[],
        &[], &path,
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
        let path = BodyFaultPath::default();
        check_fixture_fault(function, &path)?;
        ordered_structure::validate_to_continuation_v2(
            &FunctionVerificationGeometry::new(function), rows, BasicBlockId(0), stop, &path)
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
    let path = BodyFaultPath::default();
    check_fixture_fault(&function, &path).unwrap();
    ordered_structure::validate_original_with_wrapper(
        &FunctionVerificationGeometry::new(&function),
        &bindings,
        &RootHomeExitEntry::Plain {
            local_bindings: vec![],
        },
        Some(crate::mir::instruction::InvokeCallResultKind::I64), &[],
        &[], &path,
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
            (|| -> Result<(), String> {
                let path = BodyFaultPath::default();
                check_fixture_fault(&function, &path)?;
                ordered_structure::validate_original_with_wrapper(
                &FunctionVerificationGeometry::new(&function),
                &bindings,
                &RootHomeExitEntry::Plain {
                    local_bindings: vec![]
                },
                Some(crate::mir::instruction::InvokeCallResultKind::I64), &[],
                &[], &path,
                )
            })().is_err(),
            "mutation {mutation}"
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
    let path = BodyFaultPath::default();
    ordered_paths::validate(&function, &bindings, &entry, &order, Some(&projection), &Default::default(), &path).unwrap();
    ordered_structure::validate_projected(
        &FunctionVerificationGeometry::new(&function),
        &bindings,
        &entry,
        &projection,
        None,
        &[],
        &path,
    )
    .unwrap();
    boundary
        .validate_complete(&function, &mut projection, &bindings)
        .unwrap();
    for end_body in [Vec::new(), vec![crate::mir::instruction::ObjectEndStepV1::ReleaseOuter; 2]] {
        let mut changed = function.clone();
        let Some(MirInstruction::Invoke { operation: InvokeOperation::ObjectEndIfOwned { end, .. }, .. }) =
            &mut changed.blocks.get_mut(&BasicBlockId(0)).unwrap().terminator
        else { panic!("contracted release"); };
        *end = end_body.into_boxed_slice();
        assert!(ordered_paths::validate(&changed, &bindings, &entry, &order, Some(&projection), &Default::default(), &Default::default()).is_err());
    }
}

#[test]
fn root_ordered_paths_fc1_fault_mutations() {
    let (_, mut original, _) = fixture();
    let [origin, first, second, finish, other_origin, foreign, normal, guarded] =
        [20, 21, 22, 23, 24, 25, 26, 27].map(BasicBlockId);
    let frame = ValueId(9);
    let flag = ValueId(40);
    let recent = invoke_end(self::origin(3).operation());
    let older = invoke_end(self::origin(1).operation());
    let stale = invoke_end(self::origin(2).operation());
    let jump = |target| MirInstruction::Jump { target, edge_args: None };
    let end = |operation, next| MirInstruction::Invoke {
        operation,
        fault_frame: frame,
        normal_landing: next,
        fault_landing: next,
    };
    let branch = |then_bb, else_bb| MirInstruction::Branch {
        condition: flag,
        then_bb,
        else_bb,
        then_edge_args: None,
        else_edge_args: None,
    };
    let rows = vec![
        (first, end(recent.clone(), second)),
        (second, end(older.clone(), finish)),
        (finish, MirInstruction::ReturnFault { fault_frame: frame }),
    ];
    let entry = MirInstruction::Invoke {
        operation: stale.clone(), fault_frame: frame, normal_landing: normal, fault_landing: first,
    };
    for (id, terminal) in rows.iter().cloned().chain([
        (origin, entry.clone()),
        (other_origin, entry.clone()),
        (normal, MirInstruction::Return { value: None }),
        (foreign, jump(normal)),
        (guarded, branch(first, second)),
    ]) {
        let mut block = BasicBlock::new(id);
        block.set_terminator(terminal);
        original.add_block(block);
    }
    let expected = [recent.clone().into(), older.clone().into()];
    let guarded_expected = [
        HomeCleanupActionV1::GuardedInvoke { condition: flag, operation: recent.clone() },
        older.clone().into(),
    ];
    let path = |function: &MirFunction, start, expected: &[HomeCleanupActionV1]| {
        ordered_paths::pending_operations(function, start, &locals(expected), Some(frame), &Default::default())
    };
    path(&original, first, &expected).unwrap();
    path(&original, guarded, &guarded_expected).unwrap();
    // This guard is a separate source entry in the path test. Exclude it from
    // the closed two-ingress example used to test foreign edges.
    let mut ingress_original = original.clone();
    ingress_original.blocks.remove(&guarded);
    let ingress = |function: &MirFunction| {
        let path = BodyFaultPath::default();
        for start in [origin, other_origin] {
            ordered_paths::pending_operations(function, first, &locals(&expected), Some(frame), &path.from_invoke(start))?;
        }
        path.check_incoming(&FunctionVerificationGeometry::new(function))
    };
    ingress(&ingress_original).unwrap();

    for case in [
        "omit-end", "repeat-end", "swap-ends", "foreign-middle", "normal-fault",
        "old-generation", "invert-flag", "second-fault-shortcut", "private-bypass", "extra-before-end",
    ] {
        let mut function = ingress_original.clone();
        let mut set = |id, row| function.blocks.get_mut(&id).unwrap().set_terminator(row);
        match case {
            "omit-end" => set(first, jump(second)),
            "repeat-end" => {
                set(second, end(older.clone(), normal));
                set(normal, end(older.clone(), finish));
            }
            "swap-ends" => {
                set(first, end(older.clone(), second));
                set(second, end(recent.clone(), finish));
            }
            "foreign-middle" => set(foreign, jump(second)),
            "normal-fault" => set(normal, jump(finish)),
            "old-generation" => set(first, end(stale.clone(), second)),
            "extra-before-end" => function.blocks.get_mut(&first).unwrap().add_instruction(
                MirInstruction::Const { dst: ValueId(99), value: crate::mir::ConstValue::Integer(3) },
            ),
            "invert-flag" => {
                let mut block = BasicBlock::new(guarded);
                block.set_terminator(branch(second, first));
                function.add_block(block);
            }
            "second-fault-shortcut" => set(first, MirInstruction::Invoke {
                operation: recent.clone(),
                fault_frame: frame,
                normal_landing: second,
                fault_landing: finish,
            }),
            "private-bypass" => set(origin, MirInstruction::Invoke {
                operation: stale.clone(), fault_frame: frame, normal_landing: normal, fault_landing: finish,
            }),
            _ => unreachable!(),
        }
        let result = match case {
            "foreign-middle" | "normal-fault" | "private-bypass" => ingress(&function).map(drop),
            "invert-flag" => path(&function, guarded, &guarded_expected).map(drop),
            _ => path(&function, first, &expected).map(drop),
        };
        let issue = result.expect_err(case);
        let expected_issue = match case {
            "repeat-end" => "ordered-path/fault-terminal",
            "foreign-middle" | "normal-fault" => "root-cleanup-graph/internal-incoming",
            "private-bypass" => "ordered-path/ingress",
            "second-fault-shortcut" => "ordered-path/fault-outcomes",
            _ => "ordered-path/operation",
        };
        assert!(issue.contains(expected_issue), "{case}: {issue}");
        eprintln!("FC-1 {case}: {issue}");
    }
}

#[test]
fn root_ordered_paths_fc1_empty_chain_and_array_shape() {
    let at = BasicBlockId(31);
    let finish = BasicBlockId(32);
    let frame = ValueId(9);
    let terminal = MirInstruction::ReturnFault { fault_frame: frame };
    let verify = |bindings: Vec<(BasicBlockId, MirInstruction)>, expected: &[HomeCleanupActionV1], projected| {
        let (_, mut function, _) = fixture();
        for (id, row) in bindings {
            let block = function.blocks.entry(id).or_insert_with(|| BasicBlock::new(id));
            if block.is_terminator(&row) {
                block.set_terminator(row);
            } else {
                block.add_instruction(row);
            }
        }
        ordered_paths::check_array_fault(&function, at, frame, None, &locals(expected), projected, &Default::default())
    };
    verify(vec![(at, terminal.clone())], &[], false).unwrap();
    for (case, rows) in [
        ("empty-wrong-frame", vec![(at, MirInstruction::ReturnFault { fault_frame: ValueId(1) })]),
        ("first-jump", vec![(at, MirInstruction::Jump { target: finish, edge_args: None }), (finish, terminal.clone())]),
        ("extra-terminal-instruction", vec![
            (at, MirInstruction::Copy { dst: ValueId(31), src: ValueId(30) }),
            (at, terminal.clone()),
        ]),
    ] {
        let issue = verify(rows, &[], false).expect_err(case);
        assert!(issue.contains("ordered-path/fault-terminal"), "{case}: {issue}");
        eprintln!("FC-1 {case}: {issue}");
    }
    let forwarding = vec![
        (at, MirInstruction::Jump { target: finish, edge_args: None }),
        (finish, terminal.clone()),
    ];
    verify(forwarding.clone(), &[], true).unwrap();
    let mut dirty = forwarding;
    dirty.insert(0, (at, MirInstruction::Copy { dst: ValueId(31), src: ValueId(30) }));
    assert!(verify(dirty, &[], true).unwrap_err().contains("ordered-path/operation"));

    let reclaim = InvokeOperation::ReclaimUnpublished {
        object: hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap(),
        value: ValueId(31),
    };
    let reclaim_expected = [HomeCleanupActionV1::Invoke(reclaim.clone())];
    let other = BasicBlockId(33);
    let reclaim_outcomes = |fault_landing| vec![
        (at, MirInstruction::Invoke {
            operation: reclaim.clone(), fault_frame: frame, normal_landing: finish, fault_landing,
        }),
        (finish, terminal.clone()),
        (other, terminal.clone()),
    ];
    verify(reclaim_outcomes(finish), &reclaim_expected, true).unwrap();
    assert!(verify(reclaim_outcomes(other), &reclaim_expected, true).unwrap_err()
        .contains("ordered-path/fault-outcomes"));

    let expected = [HomeCleanupActionV1::ArrayRelease(ValueId(40))];
    let release = MirInstruction::ArrayResidenceRelease { value: ValueId(40) };
    let exact = vec![(at, release.clone()), (at, terminal.clone())];
    verify(exact, &expected, true).unwrap();
    let inserted = vec![
        (at, MirInstruction::Copy { dst: ValueId(21), src: ValueId(20) }),
        (at, release),
        (at, terminal),
    ];
    let issue = verify(inserted, &expected, true).expect_err("extra row before inline Array release");
    assert!(issue.contains("ordered-path/operation"), "{issue}");

}

#[test]
fn root_ordered_paths_fc1_checks_the_source_wrappers_outer_release() {
    use crate::mir::{MirCompiler, NormalCompileRequestV1, NormalPublishedCompileOutcome};

    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for parameters in ["args", ""] {
        let source = format!("static box Main {{ main({parameters}) {{
            local values = [1, 2]
            print(values.get(0))
            return 0
        }} }}");
        let source = crate::mir::test_support::callable_source_without_macros_with_config(
            &source, Default::default(),
        );
        let outcome = MirCompiler::with_options(true).compile_normal_with_published(
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
            |view, verified| {
                verified.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let handoff = view.retained_root_source().unwrap();
                let function = view.retained_root().unwrap();
                let (origin, fault, frame) = function.blocks.iter().find_map(|(&origin, block)| {
                    match &block.terminator {
                        Some(MirInstruction::Invoke {
                            operation: InvokeOperation::IntrinsicArrayNew { .. },
                            fault_landing, fault_frame, ..
                        }) => Some((origin, *fault_landing, *fault_frame)),
                        _ => None,
                    }
                }).expect("Array allocation after Main entry");
                let exit = handoff.ledger.with_finished_projection(handoff.owner.unwrap(), |_, projection| {
                    BodyFaultPath::projected(&handoff.ledger, function, handoff.owner.unwrap(), Some(projection))
                        .map(|path| path.exit)
                })?;
                let exit = BodyFaultPath::from(exit);
                let verify = |function: &MirFunction, start, exit: &super::super::super::super::root_cleanup_graph::ordered_paths::BodyFaultPath<'_>| {
                    ordered_paths::pending_operations(function, start, &locals(&[]), Some(frame), exit)
                };
                verify(function, fault, &exit)?;
                let end = ordered_paths::skip_until(function, fault, None)?;
                let mut changed = function.clone();
                changed.blocks.get_mut(&end).unwrap().set_terminator(MirInstruction::ReturnFault {
                    fault_frame: ValueId(900_001),
                });
                let issue = ordered_paths::pending_operations(
                    &changed, fault, &locals(&[]), Some(frame), &exit.from_invoke(origin),
                ).expect_err("wrong frame in finished coordinates");
                assert!(issue.contains("ordered-path/fault-terminal"), "{issue}");
                if let Some(release) = &exit.exit.outer {
                    for replacement in [
                        Vec::new(),
                        vec![release.clone(), release.clone()],
                        vec![MirInstruction::ArrayResidenceRelease { value: ValueId(900_001) }],
                    ] {
                        let mut changed = function.clone();
                        changed.blocks.get_mut(&end).unwrap().instructions = replacement;
                        let issue = verify(&changed, fault, &exit).expect_err("wrong argv release");
                        assert!(issue.contains("ordered-path/fault-terminal"), "{issue}");
                    }
                    let (failed, terminal) = exit.exit.allocation_failure.clone().expect("argv acquisition Fault");
                    for outer in [Some(release.clone()), None] {
                        let before_or_after_finish = crate::mir::builder::BodyFaultExit {
                            allocation_failure: Some((failed, terminal.clone())),
                            outer,
                        };
                        let issue = verify(function, failed, &before_or_after_finish.into())
                            .expect_err("body entering argv acquisition failure");
                        assert!(issue.contains("ordered-path/fault-terminal"), "{issue}");
                    }
                } else {
                    assert!(parameters.is_empty());
                    let mut changed = function.clone();
                    changed.blocks.get_mut(&end).unwrap().add_instruction(
                        MirInstruction::ArrayResidenceRelease { value: ValueId(900_001) },
                    );
                    let issue = verify(&changed, fault, &exit).expect_err("release without argv");
                    assert!(issue.contains("ordered-path/fault-terminal"), "{issue}");
                }
                Ok(())
            },
        ).expect("source-backed Main Fault cleanup");
        assert!(matches!(outcome, NormalPublishedCompileOutcome::Consumed(())));
    }
}

#[test]
fn root_ordered_paths_fc1_rejects_edges_without_a_source_fault_obligation() {
    use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog;

    let package = issue_with_brand_catalog("static box Main { main() { return 0 } }").unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let owner = package.batch().declarations().next().unwrap().owner();
    let (_, mut base, _) = fixture();
    let origin = BasicBlockId(4);
    let normal = BasicBlockId(1);
    let head = BasicBlockId(3);
    let end = BasicBlockId(2);
    let peer = BasicBlockId(83);
    let first = base.blocks[&origin].terminator.clone().unwrap();
    let mut block = BasicBlock::new(peer);
    block.set_terminator(first);
    base.add_block(block);
    let mut expected = vec![self::origin(1).operation().clone()];
    if let Some(MirInstruction::Invoke { operation, .. }) = &base.blocks[&head].terminator {
        expected[0] = operation.clone().into();
    }
    let verify_order = |function: &MirFunction, wrong_residual, order: [BasicBlockId; 2], memo: bool| -> Result<(), String> {
        let _scope = memo.then(|| ledger.physical_validation_scope.open(function, None, false));
        let path = BodyFaultPath::projected(ledger, function, owner, None)?;
        let mut stopped = Vec::new();
        for at in order {
            let Some(MirInstruction::Invoke { fault_landing, fault_frame, .. }) =
                function.blocks[&at].terminator
            else { panic!("source Invoke"); };
            let expected = if wrong_residual && at == peer { &[][..] } else { &expected[..] };
            ordered_paths::pending_operations(
                function, fault_landing, &locals(expected), Some(fault_frame), &path.from_invoke(at),
            )?;
            stopped.push((at, 1, fault_landing));
        }
        path.stopped_blocks(function, &stopped)?;
        path.check_incoming(&FunctionVerificationGeometry::new(function))
    };
    // A replacement and a held return can each leave exactly the same
    // sequence as a later settled call. Matching End operands alone is
    // insufficient: the second entrance cannot enter the private prefix.
    for (source, private) in [(origin, 1), (peer, 1)] {
        let path = BodyFaultPath::default();
        for inlet in [origin, peer] {
            let owed = if inlet == source {
                FaultOrderV1::owned(expected[..private].to_vec(), &locals(&expected[private..]), &[])
            } else {
                locals(&expected)
            };
            ordered_paths::pending_operations(
                &base, head, &owed, Some(ValueId(9)), &path.from_invoke(inlet),
            ).unwrap();
        }
        let issue = path.check_incoming(&FunctionVerificationGeometry::new(&base))
            .expect_err("equal End sequences have different source inlets");
        assert!(issue.contains("ordered-path/private-inlet"), "{issue}");
    }
    {
        use super::super::super::super::physical_validation_scope::function_fault_tail_v1;
        let package = issue_with_brand_catalog("static box Main { main() { return 0 } }").unwrap();
        let owner = package.batch().declarations().next().unwrap().owner();
        let ledger = &package.ordinary_new_claim_ledger;
        let scope = ledger.physical_validation_scope.open(&base, None, false);
        let wrapper = Default::default();
        let issue = scope.validate_fault_incoming(owner, &wrapper)
            .expect_err("an unrecorded Invoke is refused without a shared table");
        assert!(issue.contains("unproved-entry"), "{issue}");
        let _table = function_fault_tail_v1(ledger, owner);
        let issue = scope.validate_fault_incoming(owner, &wrapper)
            .expect_err("a shared table requires proof even when no Fault path was recorded");
        assert!(issue.contains("unproved-entry"), "{issue}");
        let path = BodyFaultPath::projected(ledger, &base, owner, None).unwrap();
        ordered_paths::pending_operations(
            &base, head, &locals(&expected), Some(ValueId(9)), &path.from_invoke(origin),
        ).unwrap();
        // The peer is unreachable in this fixture. The separate incoming
        // census still refuses its extra edge into the now-proved chain.
        let issue = scope.validate_fault_incoming(owner, &wrapper).unwrap_err();
        assert!(issue.contains("internal-incoming"), "{issue}");
    }
    let verify = |function: &MirFunction, wrong_residual| verify_order(function, wrong_residual, [origin, peer], true);
    for memo in [false, true] {
        for order in [[origin, peer], [peer, origin]] {
            verify_order(&base, false, order, memo).unwrap();
            assert!(verify_order(&base, true, order, memo).is_err());
        }
    }
    let path = BodyFaultPath::default();
    ordered_paths::pending_operations(&base, head, &locals(&expected), Some(ValueId(9)), &path.from_invoke(origin)).unwrap();
    for edge in [(peer, 1, head), (head, 1, end)] {
        let issue = path.stopped_blocks(&base, &[edge]).expect_err("only the certified source inlet qualifies");
        assert!(issue.contains("unproved-entry"), "{issue}");
    }
    let issue = ordered_paths::pending_operations(&base, head, &locals(&[]), Some(ValueId(9)), &path.from_invoke(origin))
        .expect_err("a proven inlet cannot substitute a different source expectation");
    assert!(issue.contains("ordered-path/fault-terminal"), "{issue}");
    ordered_paths::pending_operations(&base, head, &locals(&expected), Some(ValueId(9)), &path.from_invoke(origin))
        .expect("an invalid obligation must leave the proven entrance intact");
    path.stopped_blocks(&base, &[(origin, 1, head)]).unwrap();
    ordered_paths::pending_operations(&base, end, &locals(&[]), Some(ValueId(9)), &path.from_invoke(head)).unwrap();
    assert!(path.check_incoming(&FunctionVerificationGeometry::new(&base)).unwrap_err()
        .contains("ordered-path/internal-entry"));
    let issue = verify(&base, true).expect_err("different source residual at a cached stage");
    assert!(issue.contains("ordered-path/operation"), "{issue}");
    for target in [head, end] {
        let mut changed = base.clone();
        changed.blocks.get_mut(&normal).unwrap().set_terminator(MirInstruction::Jump {
            target, edge_args: None,
        });
        let issue = verify(&changed, false).expect_err("Normal ingress");
        assert!(issue.contains("normal-fault-overlap"), "{issue}");
    }
    let shim = BasicBlockId(88);
    let outsider = BasicBlockId(89);
    let mut forwarded = base.clone();
    let jump = |target| MirInstruction::Jump { target, edge_args: None };
    let mut empty = BasicBlock::new(shim);
    empty.set_terminator(jump(head));
    forwarded.add_block(empty);
    let Some(MirInstruction::Invoke { fault_landing, .. }) =
        forwarded.blocks.get_mut(&origin).unwrap().terminator.as_mut()
    else { panic!("source Invoke"); };
    *fault_landing = shim;
    verify(&forwarded, false).unwrap();
    for target in [shim, end] {
        let mut changed = forwarded.clone();
        let mut foreign = BasicBlock::new(outsider);
        foreign.set_terminator(jump(target));
        changed.add_block(foreign);
        assert!(verify(&changed, false).unwrap_err().contains("internal-incoming"));
    }
    let mut bypass = base.clone();
    let Some(MirInstruction::Invoke { fault_landing, .. }) =
        bypass.blocks.get_mut(&peer).unwrap().terminator.as_mut()
    else { panic!("source Invoke"); };
    *fault_landing = end;
    let issue = verify(&bypass, false).expect_err("private edge bypass while peer reaches the stage");
    assert!(issue.contains("ordered-path/operation"), "{issue}");

    // Both source obligations can be proved separately. The second still
    // cannot enter the first path's guard-owned arm, even through a shim.
    let [gate, taken, peer_shim, peer_end] = [84, 85, 86, 87].map(BasicBlockId);
    let guard = ValueId(50);
    let mut guarded = base;
    let peer_release = guarded.blocks[&head].terminator.clone().unwrap();
    let jump = |target| MirInstruction::Jump { target, edge_args: None };
    for (at, terminal) in [
        (gate, MirInstruction::Branch {
            condition: guard, then_bb: taken, else_bb: end, then_edge_args: None, else_edge_args: None,
        }),
        (taken, jump(head)),
        (peer_shim, jump(peer_end)),
        (peer_end, peer_release),
    ] {
        let mut block = BasicBlock::new(at);
        block.set_terminator(terminal);
        guarded.add_block(block);
    }
    for (at, target) in [(origin, gate), (peer, peer_shim)] {
        let Some(MirInstruction::Invoke { fault_landing, .. }) =
            guarded.blocks.get_mut(&at).unwrap().terminator.as_mut()
        else { panic!("source Invoke"); };
        *fault_landing = target;
    }
    let check_guarded = |function: &MirFunction| -> Result<(), String> {
        let scope = ledger.physical_validation_scope.open(function, None, false);
        let path = BodyFaultPath::projected(ledger, function, owner, None)?;
        ordered_paths::pending_operations(
            function, gate,
            &locals(&[HomeCleanupActionV1::GuardedInvoke {
                condition: guard, operation: invoke_end(&expected[0]),
            }]),
            Some(ValueId(9)), &path.from_invoke(origin),
        )?;
        ordered_paths::pending_operations(
            function, peer_shim, &locals(&expected), Some(ValueId(9)), &path.from_invoke(peer),
        )?;
        scope.validate_fault_incoming(owner, &Default::default())
    };
    check_guarded(&guarded).unwrap();
    guarded.blocks.get_mut(&peer_shim).unwrap().set_terminator(jump(head));
    guarded.blocks.remove(&peer_end);
    let issue = check_guarded(&guarded).expect_err("a forwarding path into a taken guard arm");
    assert!(issue.contains("internal-incoming"), "{issue}");

    let scope = ledger.physical_validation_scope.open(&guarded, None, false);
    let path = BodyFaultPath::projected(ledger, &guarded, owner, None).unwrap();
    ordered_paths::pending_operations(&guarded, end, &locals(&[]), Some(ValueId(9)), &path).unwrap();
    let issue = scope.validate_fault_incoming(owner, &Default::default()).expect_err("borrowed empty tail with unproved incoming edges");
    assert!(issue.contains("internal-incoming"), "{issue}");
}

#[test]
fn array_construction_fault_rejects_foreign_inlet_to_private_release() {
    use crate::mir::instruction::{ArrayElementWriteValueV1, CountedBoxInvokeOperation, CountedBoxTargetV1};

    let [first, second, release, other_release, fault, normal] = [0, 1, 2, 3, 4, 5].map(BasicBlockId);
    let [frame, array, element] = [0, 1, 2].map(ValueId);
    let mut function = crate::mir::test_support::function(
        "array_fault_inlets".into(), vec![], MirType::Void, EffectMask::PURE, first,
    );
    let expected = HomeCleanupActionV1::from(InvokeOperation::CountedBox(
        CountedBoxInvokeOperation::release_share(CountedBoxTargetV1::Array, array, false),
    ));
    let append = |site| InvokeOperation::ArrayElementWrite {
        site_id: crate::mir::ArrayWriteSiteId(site),
        kind: crate::mir::ArrayElementWriteKind::LiteralAppend,
        producer: crate::mir::ArrayWriteProducerKind::Literal, receiver: array,
        index: None, value: ArrayElementWriteValueV1::Scalar(element),
    };
    let invoke = |operation, normal_landing, fault_landing| MirInstruction::Invoke {
        operation, fault_frame: frame, normal_landing, fault_landing,
    };
    for (id, terminal) in [
        (first, invoke(append(0), second, release)),
        (second, invoke(append(1), normal, other_release)),
        (release, invoke(invoke_end(&expected), fault, fault)),
        (other_release, invoke(invoke_end(&expected), fault, fault)),
        (fault, MirInstruction::ReturnFault { fault_frame: frame }),
        (normal, MirInstruction::Return { value: None }),
    ] {
        let mut block = BasicBlock::new(id);
        block.set_terminator(terminal);
        function.add_block(block);
    }

    let check = |function: &MirFunction, second_landing| {
        let path = BodyFaultPath::default();
        for (origin, landing) in [(first, release), (second, second_landing)] {
            // The release of the unfinished Array is the construction's own.
            let owed = FaultOrderV1::owned([expected.clone()], &locals(&[]), &[]);
            ordered_paths::check_array_fault(
                function, landing, frame, None, &owed,
                false, &path.from_invoke(origin),
            )?;
        }
        path.check_incoming(&FunctionVerificationGeometry::new(function))
    };
    check(&function, other_release).unwrap();
    function.blocks.get_mut(&second).unwrap().set_terminator(invoke(append(1), normal, release));
    function.blocks.remove(&other_release);
    let issue = check(&function, release).expect_err("foreign Fault inlet to unfinished Array release");
    assert!(issue.contains("ordered-path/private-inlet"), "{issue}");
}

#[test]
fn shared_fault_terminal_on_the_normal_road_is_refused() {
    use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog;
    use super::super::super::super::physical_validation_scope::function_fault_tail_v1;

    let package = issue_with_brand_catalog("static box Main { main() { return 0 } }").unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let owner = package.batch().declarations().next().unwrap().owner();
    let [entry, normal, returns, shared, owed] = [0, 1, 2, 3, 4].map(BasicBlockId);
    let [frame, condition] = [0, 1].map(ValueId);
    let mut function = crate::mir::test_support::function(
        "normal_fault_return".into(), vec![], MirType::Void, EffectMask::PURE, entry,
    );
    let (order, _, _) = fixture();
    let terminal = MirInstruction::ReturnFault { fault_frame: frame };
    for (id, row) in [
        (entry, MirInstruction::Invoke {
            operation: invoke_end(order.normal()[0].operation()),
            fault_frame: frame, normal_landing: normal, fault_landing: owed,
        }),
        (normal, MirInstruction::Branch {
            condition, then_bb: returns, else_bb: shared, then_edge_args: None, else_edge_args: None,
        }),
        (returns, MirInstruction::Return { value: None }),
        (shared, terminal.clone()),
        (owed, terminal.clone()),
    ] {
        let mut block = BasicBlock::new(id);
        block.set_terminator(row);
        function.add_block(block);
    }
    let scope = ledger.physical_validation_scope.open(&function, None, false);
    function_fault_tail_v1(ledger, owner).borrow_mut()
        .record_terminal(frame, (shared, terminal)).unwrap();
    let path = BodyFaultPath::projected(ledger, &function, owner, None).unwrap();
    ordered_paths::pending_operations(&function, owed, &locals(&[]), Some(frame), &path.from_invoke(entry)).unwrap();
    let issue = scope.validate_fault_incoming(owner, &Default::default())
        .expect_err("a Branch may not return the Fault");
    assert!(issue.contains("normal-fault-return"), "{issue}");
}
