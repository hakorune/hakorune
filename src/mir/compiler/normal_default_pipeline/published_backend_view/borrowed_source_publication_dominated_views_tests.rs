/// The borrowed tagged carrier keeps its physical identity while the
/// checked-compare view lends exactly one Normal-Integer operand read: the
/// `me.<numeric field>` sibling resolves through the entry-receiver proof,
/// and the condition consumes the one checked comparison result.
#[test]
fn checked_compare_view_publishes_from_original_source() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (suffix, sibling, argument) in [
            ("hi", "me.limit", "15"),
            ("lo", "me.limit", "5"),
            ("neg", "me.limit", "-1"),
            ("bool", "me.limit", "true"),
            ("null", "me.limit", "null"),
            ("object", "me.limit", "c"),
            ("literal", "10", "15"),
            ("alias-hi", "me.limit", "15"),
            ("alias-lo", "me.limit", "5"),
            ("alias-bool", "me.limit", "true"),
            ("alias-null", "me.limit", "null"),
            ("alias-object", "me.limit", "c"),
            ("le-hi", "me.limit", "15"),
            ("le-lo", "me.limit", "5"),
            ("le-edge", "me.limit", "10"),
            ("le-neg", "me.limit", "-1"),
            ("le-bool", "me.limit", "true"),
            ("le-null", "me.limit", "null"),
            ("le-object", "me.limit", "c"),
            ("le-alias-hi", "me.limit", "15"),
            ("le-alias-lo", "me.limit", "5"),
            ("le-alias-bool", "me.limit", "true"),
        ] {
            let (prefix, operand) = if suffix.contains("alias-") {
                ("local first = requested local alias = first", "alias")
            } else {
                ("", "requested")
            };
            let (operator, predicate) = if suffix.starts_with("le-") {
                ("<=", "sle")
            } else {
                (">", "sgt")
            };
            let text = format!(
                "box Counter {{ limit: usize birth() {{ me.limit = 10 }} \
                 check(requested): i64 {{ {prefix} if {operand} {operator} {sibling} {{ return 7 }} \
                 return 3 }} }} static box Main {{ main() {{ \
                 local c = new Counter() return c.check({argument}) }} }}"
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let wire =
                            super::super::physical_program_json::emit_lifecycle_physical_abi_json(
                                &input,
                            )?;
                        let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                        let callee = json["functions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|f| f["name"] == "Counter.check/1")
                            .unwrap();
                        assert!(callee["params"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|p| { p["representation"] == "borrowed_kind_payload_v1" }));
                        let compares: Vec<_> = callee["blocks"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|b| b["instructions"].as_array().unwrap())
                            .filter(|row| row["instruction"]["op"] == "compare")
                            .collect();
                        // The checked source operation executes once; its Bool
                        // feeds the condition without replaying the comparison.
                        assert_eq!(compares.len(), 1, "{suffix}");
                        assert!(compares
                            .iter()
                            .all(|row| { row["instruction"]["predicate"] == predicate }));
                        reject_erased_carriers(&input);
                        reject_drifted_compare_view(&input);
                        std::fs::write(
                            std::env::temp_dir()
                                .join(format!("hako-issued-checked-compare-{suffix}.json")),
                            wire,
                        )
                        .unwrap();
                        Ok(())
                    },
                )
                .unwrap_or_else(|error| panic!("{suffix}: {error}"));
        }
    });
}

/// The dominated ordered-Add view reads the same lent Normal-Integer
/// projection inside the checked compare's dominance cone; the fresh i64
/// result writes back through the checked usize store lane, whose emitted
/// range check is the sole write-side authority.
#[test]
fn dominated_add_view_publishes_from_original_source() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (suffix, argument) in [
            ("hi", "5"),
            ("over", "20"),
            ("neg", "-1"),
            ("bool", "true"),
            ("object", "c"),
        ] {
            let text = format!(
                "box Counter {{ limit: usize total: usize \
                 birth() {{ me.limit = 10 me.total = 0 }} \
                 check(requested): i64 {{ if requested > me.limit {{ return 0 }} \
                 me.total = me.total + requested return 1 }} }} static box Main {{ \
                 main() {{ local c = new Counter() return c.check({argument}) }} }}"
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let wire =
                            super::super::physical_program_json::emit_lifecycle_physical_abi_json(
                                &input,
                            )?;
                        let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                        let callee = json["functions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|f| f["name"] == "Counter.check/1")
                            .unwrap();
                        assert!(callee["params"].as_array().unwrap().iter().any(|p| {
                            p["representation"] == "borrowed_kind_payload_v1"
                        }));
                        let rows: Vec<_> = callee["blocks"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|b| b["instructions"].as_array().unwrap())
                            .collect();
                        let compares: Vec<_> = rows
                            .iter()
                            .filter(|row| row["instruction"]["op"] == "compare")
                            .collect();
                        // The checked source operation executes once; its Bool
                        // feeds the condition without replaying the comparison.
                        assert_eq!(compares.len(), 1, "{suffix}");
                        assert!(compares.iter().all(|row| {
                            row["instruction"]["predicate"] == "sgt"
                        }));
                        let adds: Vec<_> = rows
                            .iter()
                            .filter(|row| row["instruction"]["op"] == "add")
                            .collect();
                        assert_eq!(adds.len(), 2, "{suffix}");
                        let stores: Vec<_> = rows
                            .iter()
                            .filter(|row| row["instruction"]["op"] == "field_set")
                            .collect();
                        assert_eq!(stores.len(), 1, "{suffix}");
                        let store = stores[0]["instruction"].clone();
                        assert!(store["site"].is_u64(), "{suffix}");
                        assert_eq!(
                            store["exact_numeric_runtime_check"]["kind"],
                            "dynamic_integer_range",
                            "{suffix}"
                        );
                        assert_eq!(
                            store["exact_numeric_runtime_check"]["declared_type"],
                            "usize",
                            "{suffix}"
                        );
                        reject_erased_carriers(&input);
                        reject_drifted_add_view(&input);
                        std::fs::write(
                            std::env::temp_dir()
                                .join(format!("hako-issued-add-view-{suffix}.json")),
                            wire,
                        )
                        .unwrap();
                        Ok(())
                    },
                )
                .unwrap_or_else(|error| panic!("{suffix}: {error}"));
        }
    });
}

/// The lent operand projection is pinned to its carrier: rewiring the view
/// copy to any other source is projection drift, never a silently widened
/// or dropped admitted use.
fn reject_drifted_compare_view(input: &super::super::PublishedLifecyclePhysicalAbiInputV1<'_>) {
    let mut views = 0;
    for (fi, function) in input.program().functions().iter().enumerate() {
        for (bi, block) in function.blocks().iter().enumerate() {
            for (ri, row) in block.instructions().iter().enumerate() {
                let MirInstruction::Copy { dst, .. } = row.instruction() else {
                    continue;
                };
                let operand = *dst;
                let feeds_compare = block.instructions().iter().any(|candidate| {
                    matches!(
                        candidate.instruction(),
                        MirInstruction::Compare { lhs, rhs, .. }
                            if *lhs == operand || *rhs == operand
                    )
                });
                if !feeds_compare {
                    continue;
                }
                let mut program = input.program().clone();
                let changed = MirInstruction::Copy {
                    dst: operand,
                    src: ValueId(998),
                };
                program.functions[fi].blocks[bi].instructions[ri].instruction = &changed;
                let error =
                    super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program,
                        Some(input),
                    )
                    .unwrap_err();
                assert!(
                    error.contains("borrowed-carrier-projection-drift"),
                    "{error}"
                );
                views += 1;
            }
        }
    }
    if views == 0 {
        let mut changed = 0;
        for (fi, function) in input.program().functions().iter().enumerate() {
            for (bi, block) in function.blocks().iter().enumerate() {
                for (ri, row) in block.instructions().iter().enumerate() {
                    let MirInstruction::Compare { dst, op, lhs, .. } = row.instruction() else { continue; };
                    let drift = MirInstruction::Compare { dst: *dst, op: *op, lhs: *lhs, rhs: ValueId(998) };
                    let mut program = input.program().clone();
                    program.functions[fi].blocks[bi].instructions[ri].instruction = &drift;
                    assert!(super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program, Some(input)).is_err(), "original comparison drift");
                    changed += 1;
                }
            }
        }
        assert!(changed > 0, "original comparison present");
    }
}

/// `me.sizes.set(index, requested)` reads the same lent Normal-Integer view
/// as the dominating compare: the ArrayBox receiver is proven by its own
/// resolver route, the index stays a committed i64, and the kernel call owns
/// bounds/element faults at the exact site. `index == len` is the array's
/// own append-at-end contract; index 3 on an empty array is the bounds arm.
#[test]
fn dominated_set_view_publishes_from_original_source() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (suffix, index, argument) in [
            ("ok", "0", "5"),
            ("over", "0", "20"),
            ("oob", "3", "5"),
            ("bool", "0", "true"),
            ("object", "0", "c"),
        ] {
            let text = format!(
                "box Store {{ limit: usize sizes: ArrayBox = new ArrayBox() \
                 birth() {{ me.limit = 10 }} \
                 check(requested): i64 {{ if requested > me.limit {{ return 0 }} \
                 me.sizes.set({index}, requested) return 1 }} }} static box Main {{ \
                 main() {{ local s = new Store() local c = new Store() return s.check({argument}) }} }}"
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let wire =
                            super::super::physical_program_json::emit_lifecycle_physical_abi_json(
                                &input,
                            )?;
                        let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                        let callee = json["functions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|f| f["name"] == "Store.check/1")
                            .unwrap();
                        assert!(callee["params"].as_array().unwrap().iter().any(|p| {
                            p["representation"] == "borrowed_kind_payload_v1"
                        }));
                        let rows: Vec<_> = callee["blocks"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|b| b["instructions"].as_array().unwrap())
                            .collect();
                        let compares: Vec<_> = rows
                            .iter()
                            .filter(|row| row["instruction"]["op"] == "compare")
                            .collect();
                        assert_eq!(compares.len(), 1, "one original checked execution: {suffix}");
                        let sets: Vec<_> = rows
                            .iter()
                            .filter(|row| row["instruction"]["op"] == "array_set")
                            .collect();
                        assert_eq!(sets.len(), 1, "{suffix}");
                        let set = sets[0]["instruction"].clone();
                        assert!(set["site"].is_u64(), "{suffix}");
                        assert!(set["array"].is_u64(), "{suffix}");
                        assert!(set["index"].is_u64(), "{suffix}");
                        assert!(set["value"].is_u64(), "{suffix}");
                        reject_erased_carriers(&input);
                        reject_drifted_set_view(&input);
                        std::fs::write(
                            std::env::temp_dir()
                                .join(format!("hako-issued-set-view-{suffix}.json")),
                            wire,
                        )
                        .unwrap();
                        Ok(())
                    },
                )
                .unwrap_or_else(|error| panic!("{suffix}: {error}"));
        }
    });
}

/// The dominated `.set` element value is pinned to its carrier: rewiring the
/// element operand to any other value is projection drift, never a silently
/// widened or dropped admitted use.
fn reject_drifted_set_view(input: &super::super::PublishedLifecyclePhysicalAbiInputV1<'_>) {
    let mut views = 0;
    for (fi, function) in input.program().functions().iter().enumerate() {
        for (bi, block) in function.blocks().iter().enumerate() {
            for (ri, row) in block.instructions().iter().enumerate() {
                let MirInstruction::ArrayElementWrite {
                    site_id,
                    dst,
                    kind: crate::mir::ArrayElementWriteKind::Set,
                    producer,
                    receiver,
                    index,
                    ..
                } = row.instruction()
                else {
                    continue;
                };
                let changed = MirInstruction::ArrayElementWrite {
                    site_id: *site_id,
                    dst: *dst,
                    kind: crate::mir::ArrayElementWriteKind::Set,
                    producer: *producer,
                    receiver: *receiver,
                    index: *index,
                    value: ValueId(998),
                };
                let mut program = input.program().clone();
                program.functions[fi].blocks[bi].instructions[ri].instruction = &changed;
                let error =
                    super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program,
                        Some(input),
                    )
                    .unwrap_err();
                assert!(
                    error.contains("borrowed-carrier-projection-drift"),
                    "{error}"
                );
                views += 1;
            }
        }
    }
    assert!(views > 0, "set view element operands present");
}

/// The dominated Add reads the same lent projection: rewiring the view copy
/// that feeds `Add(NormalInteger, NormalInteger)` is projection drift, never
/// a silently widened or dropped admitted use.
fn reject_drifted_add_view(input: &super::super::PublishedLifecyclePhysicalAbiInputV1<'_>) {
    let mut views = 0;
    for (fi, function) in input.program().functions().iter().enumerate() {
        for (bi, block) in function.blocks().iter().enumerate() {
            for (ri, row) in block.instructions().iter().enumerate() {
                let MirInstruction::Copy { dst, .. } = row.instruction() else {
                    continue;
                };
                let operand = *dst;
                let feeds_add = block.instructions().iter().any(|candidate| {
                    matches!(
                        candidate.instruction(),
                        MirInstruction::BinOp { lhs, rhs, .. }
                            if *lhs == operand || *rhs == operand
                    )
                });
                if !feeds_add {
                    continue;
                }
                let mut program = input.program().clone();
                let changed = MirInstruction::Copy {
                    dst: operand,
                    src: ValueId(998),
                };
                program.functions[fi].blocks[bi].instructions[ri].instruction = &changed;
                let error =
                    super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program,
                        Some(input),
                    )
                    .unwrap_err();
                assert!(
                    error.contains("borrowed-carrier-projection-drift"),
                    "{error}"
                );
                views += 1;
            }
        }
    }
    assert!(views > 0, "add view copies present");
}
