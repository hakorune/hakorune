//! Original scalar source loans and independent finished-MIR mutations.
use super::*;
use crate::mir::compiler::MirCompiler;

use super::selected_loop_actual_tests::selected_request;

#[test]
fn compound_scalar_publication_rejects_missing_operation_and_changed_divisor() {
    use crate::mir::{BinaryOp, ConstValue};
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let request = scalar_field_request("static box Main { main() { local x = 17 x -= 3 x /= 7 print(x) return 0 } }");
    MirCompiler::with_options(false).compile_normal_with_published(request, |view, _| {
        let source = view.retained_root_source().unwrap();
        let verify = |module: &crate::mir::MirModule| source.visit_finished_scalar_operations_v1(module, |_, _, _| Ok(()));
        verify(view.module())?;
        for remove in [true, false] {
            let mut changed = view.module().clone();
            for block in changed.functions.get_mut("main").unwrap().blocks.values_mut() {
                if remove { block.instructions.retain(|row| !matches!(row, MirInstruction::BinOp { op: BinaryOp::Sub, .. })); }
                else if let Some(MirInstruction::Const { value, .. }) = block.instructions.iter_mut()
                    .find(|row| matches!(row, MirInstruction::Const { value: ConstValue::Integer(7), .. })) { *value = ConstValue::Integer(0); }
            }
            assert!(verify(&changed).is_err(), "remove={remove}");
        }
        Ok(())
    }).unwrap();
}

#[test]
fn original_scalar_append_observer_retains_three_source_operations() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for optimize in [false, true] {
            let mut compiler = MirCompiler::with_options(optimize);
            compiler
                .compile_normal_with_published(
                    selected_request(),
                    |view, verification| -> Result<(), String> {
                        assert!(verification.is_ok(), "final module verification");
                        let source = view
                            .retained_root_source()
                            .expect("original source retained");
                        let mut count = 0;
                        let mut originals = Vec::new();
                        let mut owners = std::collections::BTreeSet::new();
                        source.visit_scalar_operation_originals_v1(|row| {
                            let proof = row.source();
                            let site = proof.site_v1();
                            let MirInstruction::BinOp { op, .. } = &row.original().1 else {
                                panic!("original Binary append");
                            };
                            let original = source
                                .ledger
                                .prepare_scalar_operation_source_v1(
                                    proof.owner(),
                                    &site,
                                    Some(*op),
                                )?
                                .expect("same original source membership");
                            assert!(std::rc::Rc::ptr_eq(proof, &original));
                            if proof.positive_divisor().is_some() {
                                assert!(row.divisor().is_some());
                            }
                            assert_ne!(row.children().0, row.children().1);
                            let _actual_ordered_copies = row.operand_relations();
                            owners.insert(proof.owner());
                            originals.push(std::rc::Rc::clone(row));
                            count += 1;
                            Ok(())
                        })?;
                        // The three original Sub/Div sources, each mandatory.
                        // The Local Add root keeps no scalar source (its
                        // check lives in the initializer's own evaluation).
                        assert_eq!(count, 3, "the three original Sub/Div sources");
                        let mut finished_count = 0;
                        source.visit_finished_scalar_operations_v1(
                            view.module(),
                            |function, binding, original| {
                                assert!(originals
                                    .iter()
                                    .any(|row| std::ptr::eq(row.as_ref(), original)));
                                assert!(function
                                    .blocks
                                    .get(&binding.0)
                                    .unwrap()
                                    .all_instructions()
                                    .any(|instruction| instruction == &binding.1));
                                finished_count += 1;
                                Ok(())
                            },
                        )?;
                        assert_eq!(
                            finished_count, count,
                            "transport Copies do not repeat source arithmetic"
                        );
                        let mut missing_all = view.module().clone();
                        for function in missing_all.functions.values_mut() {
                            for block in function.blocks.values_mut() {
                                block.instructions.retain(|row| {
                                    !matches!(
                                        row,
                                        MirInstruction::BinOp {
                                            op: crate::mir::BinaryOp::Sub
                                                | crate::mir::BinaryOp::Div,
                                            ..
                                        }
                                    )
                                });
                            }
                        }
                        assert!(
                            source
                                .visit_finished_scalar_operations_v1(&missing_all, |_, _, _| Ok(()))
                                .is_err(),
                            "all selected operations remain mandatory"
                        );
                        let mut derived_scalar_copies = 0;
                        for owner in owners {
                            source.ledger.with_finished_projection(
                                owner,
                                |symbol, projection| {
                                    let function = view
                                        .module()
                                        .functions
                                        .get(symbol)
                                        .expect("same finished owner");
                                    source.ledger.verify_finished_scalar_operations_v1(
                                        owner,
                                        function,
                                        |binding| projection.relation_binding(function, binding),
                                    )?;
                                    let mut derived_probe = None;
                                    source.ledger.visit_scalar_operation_consumers_v1(
                                        owner,
                                        |original, relation| {
                                            assert!(originals
                                                .iter()
                                                .any(|row| std::rc::Rc::ptr_eq(row, original)));
                                            relation.verify_projected(
                                                function,
                                                &mut |binding| {
                                                    projection.relation_binding(function, binding)
                                                },
                                            )?;
                                            {
                                                derived_scalar_copies += 1;
                                                let target = relation
                                                    .target_binding()
                                                    .expect("captured scalar Copy");
                                                let Some((_, actual)) = projection
                                                    .relation_binding(function, target)?
                                                else {
                                                    assert!(
                                                        optimize,
                                                        "unoptimized transport remains observable"
                                                    );
                                                    return Ok(());
                                                };
                                                let MirInstruction::Copy { dst: value, .. } =
                                                    actual
                                                else {
                                                    panic!("derived scalar transport Copy");
                                                };
                                                let divisor_original = originals
                                                    .iter()
                                                    .find(|row| {
                                                        row.source().owner() == owner
                                                            && row
                                                                .source()
                                                                .positive_divisor()
                                                                .is_some()
                                                    })
                                                    .expect("same source owner's original Div");
                                                let (_, original_final) = projection
                                                    .relation_binding(
                                                        function,
                                                        divisor_original.original(),
                                                    )?
                                                    .expect("mandatory original scalar operation");
                                                let MirInstruction::BinOp { rhs, .. } =
                                                    original_final
                                                else {
                                                    panic!("original scalar operation");
                                                };
                                                derived_probe.get_or_insert((value, rhs));
                                            }
                                            Ok(())
                                        },
                                    )?;
                                    if let Some((value, divisor)) = derived_probe {
                                        for mutation in ["missing", "ordered", "zero-divisor"] {
                                            let mut changed = function.clone();
                                            let mut edits = 0;
                                            for block in changed.blocks.values_mut() {
                                                if mutation == "missing" {
                                                    let before = block.instructions.len();
                                                    block.instructions.retain(|row| {
                                                        row.dst_value() != Some(value)
                                                    });
                                                    edits += before - block.instructions.len();
                                                } else {
                                                    for row in &mut block.instructions {
                                                        match row {
                                                            MirInstruction::Copy { dst, src }
                                                                if mutation == "ordered"
                                                                    && *dst == value =>
                                                            {
                                                                *src = *dst;
                                                                edits += 1;
                                                            }
                                                            MirInstruction::Const {
                                                                dst,
                                                                value: constant,
                                                            } if mutation == "zero-divisor"
                                                                && *dst == divisor =>
                                                            {
                                                                assert_eq!(
                                                                    *constant,
                                                                    crate::mir::ConstValue::Integer(
                                                                        4
                                                                    )
                                                                );
                                                                *constant =
                                                                    crate::mir::ConstValue::Integer(
                                                                        0,
                                                                    );
                                                                edits += 1;
                                                            }
                                                            _ => {}
                                                        }
                                                    }
                                                }
                                            }
                                            assert_eq!(
                                                edits, 1,
                                                "one actual final producer mutation: {mutation}"
                                            );
                                            let error = source
                                                .ledger
                                                .verify_finished_scalar_operations_v1(
                                                    owner,
                                                    &changed,
                                                    |binding| {
                                                        projection.relation_binding(&changed, binding)
                                                    },
                                                )
                                                .unwrap_err();
                                            assert!(
                                                error.contains(
                                                    "physical-boundary/relation-finished-producer"
                                                ),
                                                "{mutation}: {error}"
                                            );
                                        }
                                    }
                                    Ok(())
                                },
                            )?;
                        }
                        assert!(
                            derived_scalar_copies > 0,
                            "real source transports selected scalar results without replay"
                        );
                        Ok(())
                    },
                )
                .unwrap();
        }
        // Field assignments retain the original writer's Assignment plan;
        // neither a fake Local initializer nor a second arithmetic writer.
        for optimize in [false, true] {
          for (writes, expected) in [
            ("me.value = me.value - 1 me.value = me.value / 2", 2),
            ("me.value = (me.value - 1) + 2 me.value = (me.value / 2) - 1", 3),
          ] {
            let text = format!("box Counter {{ value: usize sibling: usize birth() {{ me.value = 8 me.sibling = 9 }} tick(): i64 {{ me.value = 8 {writes} return 0 }} }} static box Main {{ main() {{ local counter = new Counter() local out = counter.tick() return 0 }} }}");
            let request = scalar_field_request(&text);
            MirCompiler::with_options(optimize).compile_normal_with_published(request,
                |view, verification| -> Result<(), String> {
                    assert!(verification.is_ok());
                    let source = view.retained_root_source().unwrap();
                    let mut count = 0;
                        let mut mandatory_count = 0;
                    source.visit_scalar_operation_originals_v1(|row| {
                        let proof = row.source();
                        assert!(proof.initializer().is_none());
                        let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { assignment } = proof.plan().root()
                            else { panic!("original assignment root"); };
                        let writer = source.ledger.field_write_claims.original_write_source_v1(
                            proof.owner(), assignment.target_site(),
                        ).map_err(str::to_owned)?.unwrap();
                        assert!(std::rc::Rc::ptr_eq(proof.plan(), writer.write().source().unwrap()));
                        count += 1;
                        Ok(())
                    })?;
                    assert_eq!(count, expected);
                    let mut finished = 0;
                    source.visit_finished_scalar_operations_v1(view.module(), |_, _, _| { finished += 1; Ok(()) })?;
                    assert_eq!(finished, count);
                    let mut changed = view.module().clone();
                    let function = changed.functions.get_mut("Counter.tick/0").unwrap();
                    let field = function.blocks.values_mut()
                        .flat_map(|block| &mut block.instructions)
                        .find_map(|instruction| match instruction {
                            MirInstruction::ObjectFieldGet { field, .. }
                                if field.declaration_ordinal() == 0 => Some(field),
                            _ => None,
                        })
                        .expect("original field read in assignment RHS");
                    *field = hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(
                        field.object(), 1,
                    ).expect("same-type sibling field");
                    let error = source
                        .visit_finished_scalar_operations_v1(&changed, |_, _, _| Ok(()))
                        .unwrap_err();
                    assert!(
                        error.contains("physical-boundary/relation-finished-producer"),
                        "{error}"
                    );
                    for mutation in ["missing", "operator"] {
                        let mut changed = view.module().clone();
                        let function = changed.functions.get_mut("Counter.tick/0").unwrap();
                        for block in function.blocks.values_mut() {
                            if mutation == "missing" {
                                block.instructions.retain(|row| !matches!(row, MirInstruction::BinOp { op: crate::mir::BinaryOp::Sub | crate::mir::BinaryOp::Div, .. }));
                            } else {
                                for row in &mut block.instructions {
                                    if let MirInstruction::BinOp { op, .. } = row {
                                        if *op == crate::mir::BinaryOp::Sub { *op = crate::mir::BinaryOp::Add; }
                                    }
                                }
                            }
                        }
                        assert!(source.visit_finished_scalar_operations_v1(&changed, |_, _, _| Ok(())).is_err(), "field RHS {mutation}");
                    }
                    Ok(())
                }).unwrap_or_else(|issue| panic!("field RHS opt{optimize}: {issue}"));
          }
        }
        for write in [
            "me.value = me.value / 0",
            "me.value = me.value / -1",
            "local divisor = 2 me.value = me.value / divisor",
            "me.value = true - 1",
        ] {
            let text = format!("box Counter {{ value: usize birth() {{ me.value = 8 }} tick(): i64 {{ {write} return 0 }} }} static box Main {{ main() {{ local counter = new Counter() local out = counter.tick() return 0 }} }}");
            let result = MirCompiler::with_options(false).compile_normal_with_published(
                scalar_field_request(&text), |_, _| -> Result<(), String> {
                    panic!("unqualified field RHS reached publication: {write}");
                });
            assert!(result.is_err(), "unqualified field RHS: {write}");
        }
    });
}

fn scalar_field_request(text: &str) -> crate::mir::NormalCompileRequestV1 {
    let source = crate::mir::test_support::callable_source(text, crate::parser::ParserBuildConfig::default());
    crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, std::collections::HashMap::new())
}

#[test]
fn not_over_a_bool_or_integer_local_is_checked_down_to_its_tested_value() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let text = "static box Main { main(args) { local a = true local n = 5 local c = 1 \
        if c == 1 { print(\"k\") } if not a { print(\"y\") } if not n { print(\"z\") } return 0 } }";
    let source = crate::mir::test_support::callable_source(text, Default::default());
    let mut consumed = false;
    MirCompiler::with_options(false)
        .compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .for_closed_app_executable(),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "final module verification");
                let root = view.retained_root_source().expect("original source retained");
                let owner = root.ledger.root_owner().expect("root owner");
                let function = &view.module().functions["main"];
                let check = |function: &crate::mir::MirFunction| root.with_finished_bool_bindings_v1(owner, function, |_, _| Ok(()));
                check(function)?;
                let mut mutated = 0;
                for (block, body) in &function.blocks {
                    for (index, row) in body.instructions.iter().enumerate() {
                        let replacement = match row {
                            MirInstruction::UnaryOp { dst, op, operand } => MirInstruction::UnaryOp {
                                dst: *dst, op: *op, operand: crate::mir::ValueId(operand.0 + 99999) },
                            MirInstruction::Compare { dst, op: crate::mir::CompareOp::Ne, lhs, rhs } =>
                                MirInstruction::Compare {
                                    dst: *dst, op: crate::mir::CompareOp::Eq, lhs: *lhs, rhs: *rhs },
                            _ => continue,
                        };
                        let mut changed = function.clone();
                        changed.blocks.get_mut(block).unwrap().instructions[index] = replacement;
                        assert!(check(&changed).is_err(), "{row:?}");
                        mutated += 1;
                    }
                }
                assert_eq!(mutated, 3, "two `not` and one Integer truth test");
                consumed = true;
                Ok(())
            },
        )
        .unwrap();
    assert!(consumed);
}
