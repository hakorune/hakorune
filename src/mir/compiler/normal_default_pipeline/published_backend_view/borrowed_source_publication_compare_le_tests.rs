//! Checked LessEqual uses the original comparison and source-owned carriers.
use super::*;
#[test]
fn current_owner_forwarded_i64_emits_one_physical_static_packet() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "static box SizeClassBox { normalize_size(size) { if size <= 0 { return 1 } return size } size_to_bin(size) { local n = me.normalize_size(size) return 0 } } static box Main { main() { local n = SizeClassBox.size_to_bin(7) return n } }";
        MirCompiler::with_options(false).compile_normal_with_published(request(text), |view, verification| -> Result<(), String> {
            require_artifact_verification(verification);
            let input = view.issue_lifecycle_physical_abi_input()?;
            let wire = crate::mir::compiler::normal_default_pipeline::published_backend_view::physical_program_json::emit_lifecycle_physical_abi_json(&input)?;
            let document: serde_json::Value = serde_json::from_str(&wire).map_err(|error| error.to_string())?;
            let functions = document["functions"].as_array().ok_or("physical functions missing")?;
            let normalize = crate::mir::test_support::published_function(functions, "SizeClassBox.normalize_size/1")
                .ok_or("normalize_size physical row missing")?;
            assert_eq!(normalize["params"][0]["representation"], "borrowed_kind_payload_v1");
            let caller = crate::mir::test_support::published_function(functions, "SizeClassBox.size_to_bin/1")
                .ok_or("size_to_bin physical row missing")?;
            let mut instructions = caller["blocks"].as_array().ok_or("caller blocks missing")?
                .iter().filter_map(|block| block["terminator"]["instruction"].as_object());
            assert!(instructions.clone().any(|row| row["op"] == "return_fault"));
            assert!(instructions.clone().any(|row| row["op"] == "return"));
            assert!(instructions.any(|row| row["op"] == "invoke"
                && row["operation"]["kind"] == "ordinary_call"
                && row["operation"]["result"] == "i64"
                && row["operation"]["call"]["args"][0]["kind"] == "tagged"));
            Ok(())
        }).unwrap();
    });
}
#[test]
fn forwarded_formals_do_not_prove_a_static_callee_result_abi() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = r#"
            static box Main {
                pick(a, b) {
                    if a < b { return a }
                    return b
                }
                forward(value) { return Main.pick(value, 0) }
                main() { return Main.forward(1) }
            }
        "#;
        let issue = MirCompiler::with_options(false)
            .compile_normal_with_published(request(text), |_, _| -> Result<(), String> { Ok(()) })
            .err()
            .expect("the callee has no scalar result contract");
        assert!(
            issue
                .to_string()
                .contains("[freeze:contract][ordinary-new/local-commit/root-exit-source-missing]"),
            "{issue}"
        );
    });
}

#[test]
fn borrowed_less_equal_publishes_both_sides_shared_carrier_and_original_alias() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for condition in ["p <= 0", "0 <= p", "p <= p", "alias <= 0", "0 <= alias"] {
            let prefix = if condition.contains("alias") {
                "local first = p local alias = first"
            } else {
                ""
            };
            let text = format!("box Counter {{ birth() {{}} check(p): i64 {{ {prefix} if {condition} {{ return 7 }} return 3 }} }} static box Main {{ main() {{ local c = new Counter() return c.check(15) }} }}");
            MirCompiler::with_options(false).compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                require_artifact_verification(verification);
                let handoff = view.retained_handoff.unwrap();
                let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
                    hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Counter", "check", 1));
                let owner = handoff.callables().unwrap().completed_result(&key).unwrap().owner();
                let function = &view.module().functions["Counter.check/1"];
                let source = handoff.root_source().unwrap();
                let mut count = 0;
                source.with_borrowed_compare_uses_v1(owner, function, |loan, _, original, _, _| {
                    assert_eq!(loan.operator(), crate::mir::CompareOp::Le);
                    assert!(matches!(original.1, MirInstruction::Compare { op: crate::mir::CompareOp::Le, .. }));
                    count += 1;
                    Ok(())
                }, |_, _| Ok(()))?;
                assert_eq!(count, 1);
                view.issue_lifecycle_physical_abi_input()?;
                let mut drifted = function.clone();
                for block in drifted.blocks.values_mut() { for row in &mut block.instructions {
                    if let MirInstruction::Compare { op, .. } = row { *op = crate::mir::CompareOp::Gt; }
                } }
                assert!(source.with_borrowed_compare_uses_v1(owner, &drifted,
                    |_, _, _, _, _| panic!("original Le cannot become Gt"), |_, _| Ok(())).is_err());
                Ok(())
            }).unwrap_or_else(|error| panic!("{condition}: {error}"));
        }
    });
}

#[test]
fn borrowed_less_equal_normal_consumers_require_executed_dominating_guard() {
    // A `new` argument owes no guard: its receiving formal keeps the pair.
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for consumer in [
            "me.total = me.total + p",
            "me.sizes.set(0, p)",
            "local h = new Item(p, 3)",
        ] {
            for bypass in [false, true] {
                let guard = if bypass {
                    "if me.limit == 0 { if p <= me.limit { return 0 } }"
                } else {
                    "if p <= me.limit { return 0 }"
                };
                let (child, fields, birth) = if consumer.contains("new Item") {
                    ("box Item { id: i64 serial: i64 birth(id, serial) { me.id = id me.serial = serial } }", "limit: i64", "me.limit = 10")
                } else if consumer.contains(".set") {
                    (
                        "",
                        "limit: usize sizes: ArrayBox = new ArrayBox()",
                        "me.limit = 10",
                    )
                } else {
                    (
                        "",
                        "limit: usize total: usize",
                        "me.limit = 10 me.total = 0",
                    )
                };
                let text = format!("{child} box Store {{ {fields} birth() {{ {birth} }} check(p): i64 {{ {guard} {consumer} return 1 }} }} static box Main {{ main() {{ local s = new Store() return s.check(15) }} }}");
                let result = MirCompiler::with_options(false).compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        if consumer.contains("new Item") {
                            let (_, json) = crate::mir::test_support::lifecycle_json(&input)?;
                            super::new_argument_tests::assert_item_birth_rows(
                                &json, serde_json::json!(1), "kind_payload_v1", consumer);
                        }
                        Ok(())
                    },
                );
                if bypass && !consumer.contains("new Item") {
                    assert!(result.is_err(), "unexecuted guard: {consumer}");
                } else {
                    result.unwrap_or_else(|error| panic!("Normal Le guard: {consumer}: {error}"));
                }
            }
        }
    });
}

#[test]
fn borrowed_checked_integer_return_publishes_original_exit_and_compare() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for optimize in [false, true] {
            for (label, parameters, body, arguments, arity) in [
                ("formal", "p", "if p <= 0 { return 0 } return p", "15", 1),
                (
                    "alias",
                    "p",
                    "local alias = p if alias <= 0 { return 0 } return alias",
                    "15",
                    1,
                ),
                (
                    "sibling-positive",
                    "p, x: i64",
                    "if p <= 0 { return x } return p",
                    "15, 9",
                    2,
                ),
                (
                    "sibling-zero",
                    "p, x: i64",
                    "if p <= 0 { return x } return p",
                    "0, 9",
                    2,
                ),
            ] {
                let text = format!("box Counter {{ birth() {{}} check({parameters}): i64 {{ {body} }} }} static box Main {{ main() {{ local c = new Counter() return c.check({arguments}) }} }}");
                MirCompiler::with_options(optimize).compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let handoff = view.retained_handoff.unwrap();
                    let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
                        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Counter", "check", arity));
                    let owner = handoff.callables().unwrap().completed_result(&key).unwrap().owner();
                    let function = &view.module().functions[&format!("Counter.check/{arity}")];
                    let source = handoff.root_source().unwrap();
                    let mut indexed = std::collections::BTreeMap::new();
                    source.with_borrowed_compare_uses_v1(owner, function, |loan, _, compare, at, _| {
                        for (formal, _) in loan.operand_formals() {
                            indexed.insert((loan.site().clone(), formal), (at, compare.clone()));
                        }
                        Ok(())
                    }, |_, _| Ok(()))?;
                    let guard_at = |source: &crate::mir::normal_callable_semantic_package::CheckedIntegerGuardV1| {
                        let (site, formal) = source.site_and_formal();
                        indexed.get(&(site.clone(), formal)).cloned().ok_or_else(|| "test guard missing".into())
                    };
                    let mut count = 0;
                    source.with_borrowed_ordinary_integer_returns_v1(owner, function, guard_at,
                        |binding, formal, value_site, returned, coordinate, guard, compare| {
                            assert_eq!(binding.owner(), owner);
                            assert_eq!(formal.owner(), owner);
                            assert_eq!(value_site.owner(), owner);
                            assert_eq!(returned.0, coordinate.0);
                            assert_eq!(compare.0, guard.0);
                            assert!(matches!(returned.1, MirInstruction::Return { value: Some(_) }));
                            assert!(matches!(compare.1, MirInstruction::Compare { op: crate::mir::CompareOp::Le, .. }));
                            count += 1;
                            Ok(())
                        })?;
                    assert_eq!(count, 1);
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let wire = crate::mir::compiler::normal_default_pipeline::published_backend_view::physical_program_json::emit_lifecycle_physical_abi_json(&input)?;
                    std::fs::write(std::env::temp_dir().join(format!("hako-issued-borrowed-integer-return-{label}-{optimize}.json")), wire).unwrap();
                    // Exact original Return forbids co-mutating final MIR and publication.
                    for remove in [false, true] {
                        let mut drift = function.clone();
                        for block in drift.blocks.values_mut() {
                            if let Some(MirInstruction::Return { value }) = &mut block.terminator {
                                if remove { block.terminator = None; }
                                else { *value = Some(crate::mir::ValueId(u32::MAX)); }
                            }
                        }
                        assert!(source.with_borrowed_ordinary_integer_returns_v1(owner, &drift, guard_at,
                            |_, _, _, _, _, _, _| panic!("drift cannot borrow the source Return")).is_err());
                    }
                    Ok(())
                }).unwrap_or_else(|error| panic!("{label}/opt{optimize}: {error}"));
            }
        }
    });
}

#[test]
fn original_static_return_uses_verified_borrowed_arguments() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (method, caller, callee, source_kind) in [
            ("flag(b) { if b { return 4 } return 5 }", "Main.flag(true)", "Main.flag/1", 2),
            ("a(p): i64 { return 0 }", "me.a(1)", "Main.a/1", 1),
        ] {
            let text = format!("static box Main {{ {method} main() {{ return {caller} }} }}");
            MirCompiler::with_options(false).compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                require_artifact_verification(verification);
                let payload = view.issue_lifecycle_physical_abi_input()?;
                let (_, wire) = crate::mir::test_support::lifecycle_json(&payload)?;
                let functions = wire["functions"].as_array().unwrap();
                assert!(functions.iter().any(|function| function["name"] == callee
                    && function["params"][0]["representation"] == "borrowed_kind_payload_v1"));
                let main = crate::mir::test_support::published_function(functions, "main").unwrap();
                let calls: Vec<_> = main["blocks"].as_array().unwrap().iter()
                    .map(|block| &block["terminator"]["instruction"]["operation"])
                    .filter(|operation| operation["kind"] == "ordinary_call")
                    .collect();
                let [call] = calls.as_slice() else {
                    panic!("Return owns exactly one Call");
                };
                assert_eq!(call["call"]["args"][0]["kind"], source_kind);
                Ok(())
            }).unwrap_or_else(|error| panic!("{caller}: {error}"));
        }
    });
}

#[test]
fn borrowed_ordering_without_integer_entry_is_checked_at_the_comparison() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = r#"static box S { k(p) { local r = 0 if p < 3 { r = 1 } return r } }
            static box Main { main() { print(S.k(2)) print(S.k("a")) return 0 } }"#;
        MirCompiler::with_options(false).compile_normal_with_published(request(text), |view, verification| -> Result<(), String> {
            require_artifact_verification(verification);
            let input = view.issue_lifecycle_physical_abi_input()?;
            let wire = crate::mir::compiler::normal_default_pipeline::published_backend_view::physical_program_json::emit_lifecycle_physical_abi_json(&input)?;
            let document: serde_json::Value = serde_json::from_str(&wire).map_err(|error| error.to_string())?;
            let functions = document["functions"].as_array().ok_or("physical functions missing")?;
            let callee = crate::mir::test_support::published_function(functions, "S.k/1").ok_or("callee row missing")?;
            assert!(callee["params"][0].get("integer_view").is_none(), "entry must not demand Integer");
            assert!(callee["blocks"].as_array().ok_or("callee blocks missing")?.iter().any(|block|
                block["terminator"]["instruction"]["operation"]["kind"] == "dynamic_borrowed_integer"));
            Ok(())
        }).unwrap();
    });
}

#[test]
fn instance_forward_of_a_borrowed_pair_owes_no_integer_guard() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = r#"box S { birth() { } w(p) { return me.k(p) } k(p) { if p < 3 { return 1 } return 0 } }
            static box Main { main() { local s = new S() print(s.w(2)) print(s.w("a")) return 0 } }"#;
        MirCompiler::with_options(false).compile_normal_with_published(request(text), |view, verification| -> Result<(), String> {
            require_artifact_verification(verification);
            let input = view.issue_lifecycle_physical_abi_input()?;
            let wire = crate::mir::compiler::normal_default_pipeline::published_backend_view::physical_program_json::emit_lifecycle_physical_abi_json(&input)?;
            let document: serde_json::Value = serde_json::from_str(&wire).map_err(|error| error.to_string())?;
            let functions = document["functions"].as_array().ok_or("physical functions missing")?;
            let sender = crate::mir::test_support::published_function(functions, "S.w/1").ok_or("sender row missing")?;
            assert!(sender["params"].as_array().ok_or("sender params missing")?.iter().all(|param|
                param.get("integer_view").is_none()), "forwarding must not demand Integer");
            assert!(sender["blocks"].as_array().ok_or("sender blocks missing")?.iter().any(|block|
                block["terminator"]["instruction"]["operation"]["call"]["args"][0]["kind"] == "tagged"));
            let callee = crate::mir::test_support::published_function(functions, "S.k/1").ok_or("callee row missing")?;
            assert!(callee["blocks"].as_array().ok_or("callee blocks missing")?.iter().any(|block|
                block["terminator"]["instruction"]["operation"]["kind"] == "dynamic_borrowed_integer"));
            Ok(())
        }).unwrap();
    });
}
