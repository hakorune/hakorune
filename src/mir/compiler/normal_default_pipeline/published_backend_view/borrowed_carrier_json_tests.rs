//! Negative mutation of a real published Map program: neither writer
//! branch may turn a reserved borrowed carrier into an i64 transport.
use super::*;
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Carrier;
use crate::mir::compiler::normal_default_pipeline::{MirCompiler, NormalCompileRequestV1};

#[test]
fn borrowed_carrier_writer_refuses_both_parameter_and_actual_encoding() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = "static box Helpers { read_k(m: MapBox): i64 { return m.get(\"k\") } } static box Main { main() { return read_k(%{\"k\" => 7}) } }";
        let request = |text: &str| {
            let parsed = crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
                text, crate::parser::ParserBuildConfig::default(),
            ).unwrap();
            let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
                crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
            else { panic!("source-backed") };
            NormalCompileRequestV1::for_mir_mode_callable_source(
                source, None, std::collections::HashMap::new(),
            )
        };
        // The retained compatibility producer supplies this borrowed-Map
        // snapshot to both independent writer mutation checks.
        let mut compiler = MirCompiler::with_options(false);
        compiler.set_repl_mode(true);
        compiler
            .compile_normal_with_published(request(source), |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let input = view.issue_lifecycle_physical_abi_input()?;
                // A real immutable published snapshot exercises the shared
                // comparison boundary; this is not borrowed source activation.
                let compare =
                    super::super::physical_program_json::corroborate_borrowed_function_snapshot;
                for (ordinal, original) in input.program().functions().iter().enumerate() {
                    let clone = original.clone();
                    compare(&clone, ordinal as u32, &input)?;
                    if original.param_carriers().is_some() {
                        for carriers in [None, Some(&[Carrier::ExistingCallableI64][..])] {
                            let mut changed = clone.clone();
                            changed.param_carriers = carriers;
                            assert!(compare(&changed, ordinal as u32, &input)
                                .unwrap_err()
                                .contains("function-drift"));
                        }
                    }
                }
                let original = &input.program().functions()[0];
                let mut changed = original.clone();
                let (block_index, row_index) = changed
                    .blocks
                    .iter()
                    .enumerate()
                    .find_map(|(bi, block)| {
                        block
                            .instructions
                            .iter()
                            .position(|row| {
                                matches!(
                                    row.instruction,
                                    MirInstruction::Const {
                                        value: crate::mir::ConstValue::Integer(_),
                                        ..
                                    }
                                )
                            })
                            .map(|ri| (bi, ri))
                    })
                    .expect("actual source Integer producer");
                let mut instruction = changed.blocks[block_index].instructions[row_index]
                    .instruction
                    .clone();
                let MirInstruction::Const { dst, value } = &mut instruction else {
                    unreachable!()
                };
                let dst = *dst;
                *value = crate::mir::ConstValue::Integer(999);
                changed.blocks[block_index].instructions[row_index].instruction = &instruction;
                assert!(compare(&changed, 0, &input)
                    .unwrap_err()
                    .contains("projection-drift"));
                let altered_copy = MirInstruction::Copy {
                    dst,
                    src: ValueId(998),
                };
                changed.blocks[block_index].instructions[row_index].instruction = &altered_copy;
                assert!(compare(&changed, 0, &input)
                    .unwrap_err()
                    .contains("projection-drift"));
                let mut program = input.program().clone();
                let callee = program
                    .functions
                    .iter_mut()
                    .find(|f| f.name == "Helpers.read_k/1")
                    .unwrap();
                assert_eq!(
                    callee.param_carriers,
                    Some(&[Carrier::CheckedMapStorage][..])
                );
                // Spoof only the transport metadata; this is deliberately not
                // a valid source-authorized borrowed call.
                callee.param_carriers = Some(&[Carrier::BorrowedTaggedValue]);
                for parameter_first in [true, false] {
                    program.functions.sort_by_key(|f| {
                        if parameter_first {
                            f.name == "main"
                        } else {
                            f.name != "main"
                        }
                    });
                    let first = &program.functions[0];
                    assert_eq!(first.name == "main", !parameter_first);
                    let error =
                        super::super::physical_program_json::emit_lifecycle_physical_program_value(
                            &program, None,
                        )
                        .unwrap_err();
                    assert!(
                        error.contains("borrowed-carrier-activation-missing"),
                        "{error}"
                    );
                }
                Ok(())
            })
            .unwrap();
        // Swapping two canonical Birth targets must not silently redirect
        // the original new_box constructor ordinals during JSON projection.
        let source = "box Pair { left: i64 birth(left) { me.left = left } } box Other { right: i64 birth(right) { me.right = right } } static box Main { main() { local pair = new Pair(7) local other = new Other(8) return pair.left + other.right } }";
        let source_text = source;
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(source), |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let input = view.issue_lifecycle_physical_abi_input()?;
                let births: Vec<_> = input.program().functions().iter().enumerate()
                    .filter(|(_, function)| function.role().birth_target().is_some()).collect();
                assert_eq!(births.len(), 2);
                assert_ne!(births[0].1.role().birth_target(), births[1].1.role().birth_target());
                for (from, to) in [(0, 1), (1, 0)] {
                    let mut changed = births[from].1.clone();
                    changed.role = births[to].1.role().clone();
                    assert!(super::super::physical_program_json::corroborate_borrowed_function_snapshot(
                        &changed, births[from].0 as u32, &input,
                    ).unwrap_err().contains("function-drift"));
                }
                // The same canonical target from another original program
                // cannot substitute its independent construction permission.
                let mut foreign = Vec::new();
                MirCompiler::with_options(false).compile_normal_with_published(request(source_text), |view, verification| {
                    assert!(verification.is_ok(), "{verification:?}");
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    foreign = input.program().handoff().births().unwrap().to_vec();
                    Ok(())
                })?;
                for (index, original) in births {
                    let abi = foreign.iter().find(|abi| Some(abi.target()) == original.role().birth_target()).unwrap().clone();
                    let mut changed = original.clone();
                    changed.role = PublishedLifecyclePhysicalFunctionRoleV1::BirthUnit { abi };
                    assert!(super::super::physical_program_json::corroborate_borrowed_function_snapshot(
                        &changed, index as u32, &input).is_err());
                }
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn borrowed_incoming_rejects_metadata_spoof_and_unit_handle_result_before_filter() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    // The existing fixture owns its environment lock; do not reacquire it.
    {
        let (module, handoff) =
            crate::mir::builder::lexical_call_projection_finished_artifact_fixture();
        // These are the existing source-backed builder/finalization owner
        // invocations. This does not claim the broader compiler/EXE route.
        let view = super::super::PublishedMirBackendView::try_new(&module)
            .unwrap()
            .bind_finalized_root_handoff(Some(&handoff))
            .unwrap();
        let profile =
            super::super::PublishedObjectStorageProfileV1::from_runtime_name(None).unwrap();
        let view =
            super::super::super::lifecycle_admission::admit_lifecycle(view, &profile).unwrap();
        let program = view.issue_lifecycle_physical_program().unwrap();
        let mut visited = 0;
        view.retained_root_source().unwrap().visit_finalized_lexical_call_nodes_v1(view.module(),
                |_, context, _, _, caller, coordinate, _copies| {
                    use crate::mir::normal_callable_semantic_package::FinalizedLexicalCallContextV1 as Context;
                    assert!(matches!(context, Context::Local { .. }));
                    let MirInstruction::Invoke { operation: InvokeOperation::Call { call, result }, .. } =
                        caller.blocks[&coordinate.0].all_instructions().nth(coordinate.1).unwrap()
                        else { panic!("actual Invoke"); };
                    super::super::compiled_entry_contract::corroborate_final_call(call, *result, caller, coordinate)?;
                    for mutation in 0..4 {
                        let mut published = call.clone();
                        let mut published_result = *result;
                        match mutation {
                            0 => published.callee = Callee::SameModuleInstance {
                                key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Pool", "foreign", 1),
                                receiver: match &call.callee { Callee::SameModuleInstance { receiver, .. } => *receiver, _ => panic!("receiver") },
                            },
                            1 => { let Callee::SameModuleInstance { receiver, .. } = &mut published.callee else { panic!("receiver") }; *receiver = ValueId(999); },
                            2 => {
                                if let Some(argument) = published.args.first_mut() { *argument = ValueId(998); }
                                else { published.args.push(ValueId(998)); }
                            },
                            _ => published_result = InvokeCallResultKind::Handle,
                        }
                        assert!(super::super::compiled_entry_contract::corroborate_final_call(
                            &published, published_result, caller, coordinate).unwrap_err().contains("actual-call-mismatch"));
                    }
                    visited += 1;
                    Ok(())
                }).unwrap();
        assert_eq!(visited, 5);
        let (loans, object_views) =
            super::super::compiled_entry_contract::verify_borrowed_call_incoming(
                &program,
                view.module(),
            )
            .unwrap();
        assert!(
            loans.is_empty(),
            "nonborrowed calls must not mint source loans"
        );
        assert!(
            object_views.is_empty(),
            "nonborrowed calls must not mint object views"
        );
        let entry = view.issue_lifecycle_compiled_entry_contract().unwrap();
        assert!(entry
            .ordinary_calls()
            .iter()
            .all(|call| call.borrowed_actuals().is_none()));
        for result in [
            InvokeCallResultKind::I64,
            InvokeCallResultKind::Unit,
            InvokeCallResultKind::Handle,
        ] {
            let mut mutated = program.clone();
            let callee = mutated
                .functions
                .iter_mut()
                .find(|f| f.name == "Pool.give/1")
                .unwrap();
            callee.param_carriers =
                Some(&[Carrier::ExistingCallableI64, Carrier::BorrowedTaggedValue]);
            let caller = mutated
                .functions
                .iter_mut()
                .find(|f| f.name == "main")
                .unwrap();
            let block = caller.blocks.iter_mut().find(|b| matches!(b.terminator.instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Call { call, .. }, .. }
                    if matches!(&call.callee, Callee::SameModuleInstance { key, .. } if key == &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Pool", "give", 1))))
                    .unwrap();
            let mut altered = block.terminator.instruction.clone();
            let MirInstruction::Invoke {
                operation:
                    InvokeOperation::Call {
                        result: observed, ..
                    },
                ..
            } = &mut altered
            else {
                panic!("Call");
            };
            *observed = result;
            block.terminator.instruction = &altered;
            let error = super::super::compiled_entry_contract::verify_borrowed_call_incoming(
                &mutated,
                view.module(),
            )
            .unwrap_err();
            assert!(
                error.contains(if result == InvokeCallResultKind::I64 {
                    "entry-values-missing"
                } else {
                    "borrowed-incoming/result-mismatch"
                }),
                "{error}"
            );
        }
    }
}
