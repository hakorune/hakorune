use super::*;
use crate::mir::compiler::normal_default_pipeline::{MirCompiler, NormalCompileRequestV1};
use crate::mir::compiler::published_backend_view::PublishedLifecyclePhysicalFunctionRoleV1;
use std::collections::HashMap;

pub(super) fn request(source: &str) -> NormalCompileRequestV1 {
    let source = crate::mir::test_support::callable_source(
        source,
        crate::parser::ParserBuildConfig::default(),
    );
    NormalCompileRequestV1::for_mir_mode_callable_source(source, None, HashMap::new())
}

#[test]
fn map_argument_edge_serializes_corroborated_map_pair() {
    // The caller's `%{...}` actual, the callee's `Map` formal, and the
    // borrowed read all agree at the sealed edge — the wire spells
    // `"kind": "map"` on the actual and `"representation": "map"` on the
    // formal, and the caller keeps `map_end` on Normal and Fault.
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let _bare = crate::mir::resolved_semantics::BareFileCallsPermittedForTestV1::permit();
        let mut compiler = MirCompiler::with_options(false);
        compiler
            .compile_normal_with_published(
                request(
                    "static box Helpers { read_k(m: MapBox): i64 { return m.get(\"k\") } }
                     static box Main { main() { return read_k(%{\"k\" => 7}) } }",
                ),
                |view, verification| -> Result<(), String> {
                    assert!(verification.is_ok(), "{verification:?}");
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let json = emit_lifecycle_physical_abi_json(&input)?;
                    let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
                    let functions = decoded["functions"].as_array().unwrap();
                    let caller = crate::mir::test_support::published_function(functions, "main")
                        .expect("caller row");
                    let callee = crate::mir::test_support::published_function(functions, "Helpers.read_k/1")
                        .expect("callee row");
                    assert_eq!(callee["params"][0]["representation"], "map");
                    let instructions: Vec<&serde_json::Value> = caller["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|block| {
                            block["instructions"].as_array().unwrap().iter().chain(
                                std::iter::once(&block["terminator"]["instruction"]),
                            )
                        })
                        .collect();
                    let call = instructions
                        .iter()
                        .find(|row| row["operation"]["kind"] == "ordinary_call")
                        .expect("ordinary call edge");
                    assert_eq!(call["operation"]["call"]["args"][0]["kind"], "map");
                    assert_eq!(call["operation"]["result"], "i64");
                    let ends: Vec<&serde_json::Value> = instructions
                        .iter()
                        .filter(|row| row["operation"]["kind"] == "map_end")
                        .copied()
                        .collect();
                    assert!(
                        ends.len() >= 2,
                        "caller cleans the arg map on Normal and Fault: {ends:?}"
                    );
                    Ok(())
                },
            )
            .unwrap();
    });
}

/// The provider `new Inner()` inside `Holder.birth` publishes the full
/// physical chain: `new_box`, the nested `birth_call`, the checked
/// `object_field_set`, plus `reclaim_unpublished`/`home_release` discharge
/// rows — the birth unit keeps `receiver_object` unset since `me` is
/// identified by its ABI slot.
#[test]
fn user_object_provider_physical_json_publishes_birth_chain() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(
            request(include_str!("../../../../../apps/user-object-field-init-min/main.hako")),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let input = view.issue_lifecycle_physical_abi_input()?;
                let json = emit_lifecycle_physical_abi_json(&input)?;
                let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
                let functions = decoded["functions"].as_array().unwrap();
                let birth = functions
                    .iter()
                    .find(|row| row["role"] == "birth_unit" && row["name"].as_str().unwrap_or_default().contains("Holder"))
                    .expect("Holder birth unit");
                assert!(birth["receiver_object"].is_null(), "birth receiver stays slot-identified");
                let instructions: Vec<&serde_json::Value> = birth["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|block| {
                        block["instructions"].as_array().unwrap().iter().chain(
                            std::iter::once(&block["terminator"]["instruction"]),
                        )
                    })
                    .collect();
                let kinds = |wanted: &str| {
                    instructions
                        .iter()
                        .filter(|row| row["op"] == "invoke" && row["operation"]["kind"] == wanted)
                        .count()
                };
                assert_eq!(kinds("new_box"), 1, "provider NewBox: {json}");
                assert_eq!(kinds("birth_call"), 1, "provider birth_call: {json}");
                assert_eq!(kinds("object_field_set"), 1, "checked object store: {json}");
                assert_eq!(kinds("reclaim_unpublished"), 1, "birth-fault reclaim: {json}");
                assert_eq!(kinds("home_release"), 1, "store-fault discharge: {json}");
                std::fs::write(
                    std::env::temp_dir().join("hako-issued-physical-v2-object-provider.json"),
                    json,
                )
                .unwrap();
                Ok(())
            },
        ).unwrap();
    });
}

/// `new Holder(null)` into an object-field-only birth formal publishes
/// the nullable pair lane: the formal spells `nullable_kind_payload_v1`,
/// the caller's actual carries kind 0 over the `const_null` value, and
/// the provided store emits `object_field_set` with a
/// Fault leaves the provided Home with the caller until Birth Normal.
#[test]
fn nullable_birth_actual_publishes_nullable_pair_lane() {
    use crate::mir::normal_callable_semantic_package::BirthFormalUseCoverageV1;
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for declared in ["Inner?", "Inner"] {
        let source = include_str!("../../../../../apps/nullable-birth-actual-min/main.hako")
            .replace("inner: Inner", &format!("inner: {declared}"));
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(
            request(&source),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let entry = view.issue_lifecycle_compiled_entry_contract()?;
                let birth = entry
                    .births()
                    .iter()
                    .find(|birth| {
                        entry.program().functions()[birth.function_index() as usize]
                            .name()
                            .contains("Holder")
                    })
                    .expect("Holder birth row");
                let object_formals: Vec<_> = birth
                    .formals()
                    .iter()
                    .filter(|formal| {
                        matches!(
                            formal.contract().map(|contract| contract.uses()),
                            Some(BirthFormalUseCoverageV1::ObjectFieldStores { .. })
                        )
                    })
                    .collect();
                assert_eq!(object_formals.len(), 1, "one object-field formal");
                let input = view.issue_lifecycle_physical_abi_input()?;
                let json = emit_lifecycle_physical_abi_json(&input)?;
                let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
                let functions = decoded["functions"].as_array().unwrap();
                let birth = functions
                    .iter()
                    .find(|row| row["role"] == "birth_unit"
                        && row["name"].as_str().unwrap_or_default().contains("Holder"))
                    .expect("Holder birth unit");
                assert_eq!(
                    birth["params"][0]["representation"],
                    "nullable_kind_payload_v1"
                );
                let instructions: Vec<&serde_json::Value> = birth["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|block| {
                        block["instructions"].as_array().unwrap().iter().chain(
                            std::iter::once(&block["terminator"]["instruction"]),
                        )
                    })
                    .collect();
                let kinds = |wanted: &str| {
                    instructions
                        .iter()
                        .filter(|row| row["op"] == "invoke" && row["operation"]["kind"] == wanted)
                        .count()
                };
                assert_eq!(kinds("object_field_set"), 1, "provided store: {json}");
                assert_eq!(
                    kinds("home_release_if_live"), 0,
                    "provided Home remains caller-owned on Fault: {json}"
                );
                assert_eq!(kinds("home_release"), 0, "no plain release: {json}");
                let caller = crate::mir::test_support::published_function(functions, "main")
                    .expect("caller row");
                let caller_instructions: Vec<&serde_json::Value> = caller["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|block| {
                        block["instructions"].as_array().unwrap().iter().chain(
                            std::iter::once(&block["terminator"]["instruction"]),
                        )
                    })
                    .collect();
                let call = caller_instructions
                    .iter()
                    .find(|row| row["operation"]["kind"] == "birth_call")
                    .expect("birth call edge");
                assert_eq!(
                    call["operation"]["call"]["args"][0]["kind"], 0,
                    "the null actual spells the exact zero tag: {json}"
                );
                Ok(())
            },
        ).unwrap();
        }
    });
}

/// A scalar or bound actual into an object-field-only birth formal has
/// no wire lane — the formal contract rejects the pair, never a silent
/// scalar fill; a null actual into a scalar-only formal fails the same
/// capability check from the other side.
#[test]
fn nullable_birth_actual_rejects_lane_mismatched_pairs() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for source in [
            // Scalar actual into an object-field formal.
            "box Node { value: i64\nbirth(v) { me.value = v } }
             box Holder { inner: Node\nbirth(inner) { me.inner = inner } }
             static box Main { main() { local h = new Holder(7) return 0 } }",
            // Bound local actual into an object-field formal.
            "box Node { value: i64\nbirth(v) { me.value = v } }
             box Holder { inner: Node\nbirth(inner) { me.inner = inner } }
             static box Main { main() { local n = 7 local h = new Holder(n) return 0 } }",
            // Null actual into a scalar-only formal.
            "box Page { value: i64\nbirth(value) { me.value = value } }
             static box Main { main() { local p = new Page(null) return 0 } }",
        ] {
            let mut compiler = MirCompiler::with_options(false);
            compiler
                .compile_normal_with_published(request(source), |view, _| {
                    let error = view
                        .issue_lifecycle_physical_abi_input()
                        .expect_err("lane-mismatched actual stays closed");
                    assert!(
                        error.contains("actual-kind-unavailable"),
                        "{source}: {error}"
                    );
                    Ok(())
                })
                .unwrap();
        }
    });
}

/// An owned `Handle` actual into the same `ObjectFieldStores` formal
/// moves its lease through the nullable pair lane: the caller's actual
/// spells kind 3 over the live handle value, never a borrowed rewrap —
/// the callee's provided store and caller-owned Fault cleanup are
/// unchanged from the null pair.
#[test]
fn nullable_birth_handle_actual_publishes_move_pair() {
    use crate::mir::normal_callable_semantic_package::BirthFormalUseCoverageV1;
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for shape in ["only", "before", "after"] {
        let fixture = include_str!("../../../../../apps/nullable-birth-handle-actual-min/main.hako");
        let source = if shape == "only" { fixture.to_string() } else {
            let body = if shape == "before" { "me.marker = 1 me.inner = inner" }
                else { "me.inner = inner me.marker = 1" };
            format!("box Inner {{ value: i64 = 0 birth() {{ }} }}
                box Holder {{ inner: Inner marker: i64 birth(inner) {{ {body} }} }}
                static box Main {{ main() {{ local inner = new Inner()
                    local holder = new Holder(inner) return 0 }} }}")
        };
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(
            request(&source),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let entry = view.issue_lifecycle_compiled_entry_contract()?;
                let birth = entry
                    .births()
                    .iter()
                    .find(|birth| {
                        entry.program().functions()[birth.function_index() as usize]
                            .name()
                            .contains("Holder")
                    })
                    .expect("Holder birth row");
                let object_formals: Vec<_> = birth
                    .formals()
                    .iter()
                    .filter(|formal| {
                        matches!(
                            formal.contract().map(|contract| contract.uses()),
                            Some(BirthFormalUseCoverageV1::ObjectFieldStores { .. })
                        )
                    })
                    .collect();
                assert_eq!(object_formals.len(), 1, "one object-field formal");
                let input = view.issue_lifecycle_physical_abi_input()?;
                let json = emit_lifecycle_physical_abi_json(&input)?;
                std::fs::write(std::env::temp_dir().join(format!("hako-issued-birth-handle-actual-{shape}.json")), &json).unwrap();
                let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
                let functions = decoded["functions"].as_array().unwrap();
                let caller = crate::mir::test_support::published_function(functions, "main")
                    .expect("caller row");
                let call = caller["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|block| {
                        block["instructions"].as_array().unwrap().iter().chain(
                            std::iter::once(&block["terminator"]["instruction"]),
                        )
                    })
                    .find(|row| row["operation"]["kind"] == "birth_call"
                        && !row["operation"]["call"]["args"]
                            .as_array()
                            .map(|args| args.is_empty())
                            .unwrap_or(true))
                    .expect("Holder birth call edge");
                assert_eq!(
                    call["operation"]["call"]["args"][0]["kind"], 3,
                    "the owned handle actual spells the object tag: {json}"
                );
                Ok(())
            },
        ).unwrap();
        }

    });
}

#[test]
fn unannotated_pair_issues_tagged_input_from_retained_contract() {
    use crate::mir::normal_callable_semantic_package::BirthFormalPhysicalDispositionV1;
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut block_counts = Vec::new();
        for optimize in [false, true] {
            let mut compiler = MirCompiler::with_options(optimize);
            compiler.compile_normal_with_published(
            request(include_str!("../../../../../apps/typed-object-birth-min/main.hako")),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let entry = view.issue_lifecycle_compiled_entry_contract()?;
                let formals = entry.births()[0].formals();
                assert_eq!(formals.len(), 3);
                assert_eq!(formals[0].disposition(), None);
                for formal in &formals[1..] {
                    assert_eq!(formal.disposition(), Some(
                        BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation));
                }
                let input = view.issue_lifecycle_physical_abi_input()?;
                let json = emit_lifecycle_physical_abi_json(&input)?;
                let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
                assert_eq!(decoded["schema"], "hako.published-lifecycle-physical-program.v2");
                assert_eq!(decoded["functions"][1]["params"].as_array().unwrap().len(), 2);
                assert_eq!(decoded["functions"][1]["params"][0]["representation"], "kind_payload_v1");
                let root = input.program().functions().first().unwrap();
                block_counts.push(root.blocks().len());
                if optimize {
                    let release = root.blocks().iter().find(|block| matches!(
                        block.terminator().instruction(), MirInstruction::Invoke {
                            operation: crate::mir::instruction::InvokeOperation::HomeRelease { .. }, .. }
                    )).expect("source Home release");
                    assert!(release.instructions().iter().any(|row| matches!(row.instruction(),
                        MirInstruction::BinOp { op: BinaryOp::Add, .. })), "release must move after Add");
                    let MirInstruction::Invoke { normal_landing, fault_landing, fault_frame, .. }
                        = release.terminator().instruction() else { unreachable!() };
                    let exit = |mut id| {
                        for _ in root.blocks() {
                            let block = root.blocks().iter().find(|block| block.id() == id).unwrap();
                            let terminal = block.terminator().instruction();
                            match terminal {
                                MirInstruction::Jump { target, edge_args: None } => {
                                    assert!(block.instructions().is_empty(), "cleanup forwarding is empty");
                                    id = *target;
                                }
                                _ => return terminal,
                            }
                        }
                        panic!("release continuation contains a cycle");
                    };
                    assert!(matches!(exit(*normal_landing), MirInstruction::Return { .. }));
                    assert!(matches!(exit(*fault_landing), MirInstruction::ReturnFault { fault_frame: actual }
                        if actual == fault_frame));
                }
                // Exact source-issued inputs for both finishing schedules.
                let file = if optimize { "hako-issued-physical-v2-optimized.json" }
                    else { "hako-issued-physical-v2.json" };
                std::fs::write(std::env::temp_dir().join(file), json).unwrap();
                Ok(())
            },
        ).unwrap();
        }
        assert!(block_counts[1] < block_counts[0], "finishing contracts cleanup Jumps");
    });
}

/// The typed carrier survives to the compiled function on the ordinary
/// (non-skeleton) path: a `: MapBox` formal keeps `CheckedMapStorage`
/// beside its `Box("MapBox")` signature spelling, so the wire emit never
/// re-derives `ptr` from the name.
#[test]
fn compiled_map_formal_keeps_checked_map_storage_carrier() {
    use hakorune_mir_ir::PhysicalCallableLaneCarrierV1;
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        let result = compiler
            .compile_normal(request(
                "static box Work { read_k(m: MapBox) { return m.get(\"k\") } }
                 static box Main { main() { local m = %{\"k\" => 7} return m.get(\"k\") } }",
            ))
            .expect("map-formal program compiles");
        let callee = result
            .module
            .functions
            .get("Work.read_k/1")
            .expect("cataloged callee");
        assert_eq!(
            callee.signature.params,
            vec![crate::mir::MirType::Box("MapBox".to_owned())]
        );
        assert_eq!(
            callee.metadata.physical_param_carriers.as_deref(),
            Some(&[PhysicalCallableLaneCarrierV1::CheckedMapStorage][..])
        );
    });
}

#[test]
fn serializer_preserves_signed_compare_predicates() {
    use crate::mir::CompareOp;
    for (op, predicate) in [
        (CompareOp::Eq, "eq"),
        (CompareOp::Ne, "ne"),
        (CompareOp::Lt, "slt"),
        (CompareOp::Le, "sle"),
        (CompareOp::Gt, "sgt"),
        (CompareOp::Ge, "sge"),
    ] {
        let instruction = MirInstruction::Compare {
            dst: ValueId::new(7),
            op,
            lhs: ValueId::new(2),
            rhs: ValueId::new(5),
        };
        let encoded = encode_instruction(
            None,
            &instruction,
            &BTreeMap::new(),
            0,
            None,
            None,
            &BTreeMap::new(),
            None,
            &mut PluginWireDeclarations::default(),
        )
        .expect("physical signed comparison");
        assert_eq!(
            encoded,
            json!({"op": "compare", "dst": 7, "lhs": 2,
            "rhs": 5, "predicate": predicate})
        );
    }
}

#[test]
fn serializer_rejects_nonissued_instruction_vocabulary() {
    // Existing MIR hints retain exact SSA uses, including empty/duplicate
    // operands. Runtime ownership is independently checked by the consumer.
    for values in [vec![], vec![ValueId::new(3), ValueId::new(3), ValueId::new(8)]] {
        let row = MirInstruction::KeepAlive { values: values.clone() };
        assert_eq!(encode_instruction(None, &row, &BTreeMap::new(), 0, None,
            None, &BTreeMap::new(), None, &mut PluginWireDeclarations::default()).unwrap(),
            json!({ "op": "keep_alive", "values": values.iter().map(|value| value.0).collect::<Vec<_>>() }));
    }
    let float = MirInstruction::Const { dst: ValueId::new(0), value: ConstValue::Float(1.0) };
    assert_eq!(encode_instruction(None, &float, &BTreeMap::new(), 0, None,
        None, &BTreeMap::new(), None, &mut PluginWireDeclarations::default()).unwrap(),
        json!({ "op": "const_f64_bits", "dst": 0, "bits": 1.0_f64.to_bits() }));
    let instruction = MirInstruction::Load { dst: ValueId::new(0), ptr: ValueId::new(1) };
    assert!(matches!(
        encode_instruction(
            None,
            &instruction,
            &BTreeMap::new(),
            0,
            None,
            None,
            &BTreeMap::new(),
            None,
            &mut PluginWireDeclarations::default(),
        ),
        Err(error) if error.contains("instruction-unsupported"),
    ));
}

#[test]
fn direct_physical_input_accepts_unit_root() {
    let source = r#"
box Pair { left: i64 right: i64
  birth(left, right) { me.left = left me.right = right }
}
static box Main { main() { local pair = new Pair(10, 20) return } }
"#;
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        let result = compiler.compile_normal_with_published(request(source), |view, _| match view
            .issue_lifecycle_physical_abi_input()
        {
            Ok(input) if input.entry().root_result() == super::super::CompiledEntryRootResultV1::Unit => Ok(()),
            Ok(_) => Err("Unit root lost its result".into()),
            Err(error) => Err(format!("unexpected direct-input rejection: {error}")),
        });
        if let Err(error) = result {
            panic!("{error}");
        }
    });
}

#[test]
fn ordinary_instance_function_publishes_canonical_receiver_object() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(true);
        compiler
            .compile_normal_with_published(
                request(include_str!(
                    "../../../../../apps/typed-object-method-min/main.hako"
                )),
                |view, verification| {
                    assert!(verification.is_ok(), "{verification:?}");
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let ordinary = input
                        .program()
                        .functions()
                        .iter()
                        .find(|function| {
                            matches!(
                                function.role(),
                                PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryI64 { .. }
                            )
                        })
                        .ok_or_else(|| "ordinary method function missing".to_owned())?;
                    let object = ordinary
                        .role()
                        .receiver_object()
                        .ok_or_else(|| "ordinary method receiver object missing".to_owned())?;
                    let prepared_field = ordinary
                        .blocks()
                        .iter()
                        .flat_map(|block| {
                            block
                                .instructions()
                                .iter()
                                .copied()
                                .chain(std::iter::once(block.terminator()))
                        })
                        .find_map(|row| {
                            match row.instruction() {
                                MirInstruction::ObjectFieldGet { field, .. } => Some(*field),
                                _ => None,
                            }
                        })
                        .ok_or_else(|| "ordinary method canonical ObjectFieldGet missing".to_owned())?;
                    let layout_field = input
                        .layouts()
                        .iter()
                        .find(|layout| {
                            layout.object_id() == prepared_field.object().declaration_index()
                        })
                        .and_then(|layout| {
                            layout.fields().iter().find(|field| {
                                field.declaration_ordinal() == prepared_field.declaration_ordinal()
                            })
                        })
                        .ok_or_else(|| "prepared FieldGet layout missing".to_owned())?;
                    let json = emit_lifecycle_physical_abi_json(&input)?;
                    let decoded: Value = serde_json::from_str(&json).unwrap();
                    let row = decoded["functions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|row| row["role"] == "ordinary_i64")
                        .ok_or_else(|| "ordinary method JSON row missing".to_owned())?;
                    assert_eq!(row["receiver_object"], object.declaration_index());
                    assert!(row["receiver"].is_number());
                    let json_field = row["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|block| block["instructions"].as_array().into_iter().flatten())
                        .find(|instruction| instruction["instruction"]["op"] == "object_field_get")
                        .ok_or_else(|| "ordinary method JSON FieldGet missing".to_owned())?;
                    assert_eq!(
                        json_field["instruction"]["object_id"],
                        prepared_field.object().declaration_index()
                    );
                    assert_eq!(
                        json_field["instruction"]["field_ordinal"],
                        prepared_field.declaration_ordinal()
                    );
                    assert_eq!(
                        layout_field.declaration_ordinal(),
                        prepared_field.declaration_ordinal()
                    );
                    Ok::<(), String>(())
                },
            )
            .unwrap();
    });
}

#[test]
fn bool_actuals_keep_kind_and_do_not_specialize_the_birth_definition() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let original = include_str!("../../../../../apps/typed-object-birth-min/main.hako");
        let mut birth = None;
        for optimize in [false, true] {
            for (ordinal, arguments) in ["true, 20", "10, false"].iter().enumerate() {
                let source =
                    original.replace("new Pair(10, 20)", &format!("new Pair({arguments})"));
                MirCompiler::with_options(optimize)
                    .compile_normal_with_published(request(&source), |view, verification| {
                        assert!(verification.is_ok(), "{verification:?}");
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let text = emit_lifecycle_physical_abi_json(&input)?;
                        let json: Value = serde_json::from_str(&text).unwrap();
                        if let Some(expected) = &birth {
                            assert_eq!(expected, &json["functions"][1]);
                        } else {
                            birth = Some(json["functions"][1].clone());
                        }
                        let instructions: Vec<_> = json["functions"][0]["blocks"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|block| block["instructions"].as_array().unwrap())
                            .map(|row| &row["instruction"])
                            .collect();
                        let constant = instructions
                            .iter()
                            .find(|row| row["op"] == "const_bool")
                            .unwrap();
                        assert_eq!(constant["value"], ordinal == 0);
                        let args = input.entry().birth_calls()[0].actual().arguments();
                        let caller = &input.program().functions()[input
                            .entry()
                            .birth_calls()[0]
                            .caller_function_index()
                            as usize];
                        assert_eq!(
                            super::super::physical_abi::scalar_actual_kind(
                                args[ordinal].source().kind(),
                                args[ordinal].value_only_v1()?,
                                caller.value_types(),
                            )?,
                            2
                        );
                        std::fs::write(
                            std::env::temp_dir().join(if optimize {
                                format!("hako-issued-physical-v2-bool-{ordinal}-optimized.json")
                            } else {
                                format!("hako-issued-physical-v2-bool-{ordinal}.json")
                            }),
                            text,
                        )
                        .unwrap();
                        Ok::<(), String>(())
                    })
                    .unwrap();
            }
        }
    });
}

/// The original `i64` declaration is kept to the physical input: the same lane
/// serves the unannotated and the exact formal, an Integer actual is required,
/// and no exact formal narrows into another residence.
#[test]
fn exact_i64_birth_formals_keep_their_declaration_to_the_physical_input() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let base = include_str!("../../../../../apps/typed-object-birth-min/main.hako");
    let issue = |source: &str| -> Result<(), String> {
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(source), |view, _| {
                    view.issue_lifecycle_physical_abi_input().map(|_| ())
                })
                .map(|_| ())
        })
    };
    for header in ["birth(left: i64, right: i64)", "birth(left: i64, right)", "birth(left, right: i64)"] {
        issue(&base.replace("birth(left, right)", header)).expect(header);
    }
    let exact = base.replace("birth(left, right)", "birth(left: i64, right: i64)");
    let error = issue(&exact.replace("new Pair(10, 20)", "new Pair(true, 20)")).unwrap_err();
    assert!(error.contains("exact-i64-actual-mismatch"), "{error}");
    let usize_field = exact
        .replace("right: i64\n\n  birth", "right: usize\n\n  birth")
        .replace("return pair.left + pair.right", "return pair.left");
    let error = issue(&usize_field).unwrap_err();
    assert!(error.contains("formal-declaration-unavailable"), "{error}");
    // The same shape with an unannotated formal is unchanged.
    issue(&usize_field.replace("birth(left: i64, right: i64)", "birth(left, right)")).expect("unannotated usize lane");
    // An unannotated formal keeps its own runtime tag check for the same actual.
    issue(&base.replace("new Pair(10, 20)", "new Pair(true, 20)")).expect("unannotated lane is unchanged");
}

/// A call result whose method body is outside the admitted result forms used to
/// trip a debug-only panic in the return-type strategy. Debug and release now
/// reach the same owning named rejection.
#[test]
fn unresolved_call_result_type_reaches_the_owning_rejection_without_a_panic() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let compile = |body: &str| {
        let source = format!(
            "box Calc {{\n  base: i64\n  birth() {{ me.base = 10 }}\n  add(x: i64): i64 {{ {body} }}\n}}\n\
             static box Main {{\n  main() {{\n    local c = new Calc()\n    local r = c.add(3)\n    return r\n  }}\n}}\n"
        );
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&source), |_, _| Ok::<(), String>(()))
                .map(|_| ())
        })
    };
    // Arithmetic over exact i64 values (literals, formals, declared-i64 `me` fields) is a
    // proved scalar result since `2a4ca90e93` / `724f63882d`: these used to be refused
    // here and now compile. Neither path may panic.
    // A local's class is its initializer's class (S3a), so `local y = x + 1  return y` compiles too.
    for body in ["return me.base + x", "return x + 1", "local y = x + 1\n    return y"] {
        compile(body).unwrap_or_else(|error| panic!("{body}: {error}"));
    }
    // An unproved result still reaches its owning rejection, never a panic.
    for body in ["return x / 2"] {
        let error = compile(body).unwrap_err();
        assert!(error.contains("artifact-source-unavailable"), "{body}: {error}");
    }
}

/// `birth(take x: T)` is accepted only for a non-null object formal fed by `move`; every
/// other form reaches a named refusal, and nothing silently falls back to a borrow.
#[test]
fn birth_take_formal_and_actual_forms_reach_named_outcomes() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let compile_stored = |formal: &str, store: &str, field: &str, actual: &str, second: &str, tail: &str| {
        let source = format!(
            "box Leaf {{\n  value: i64\n  birth(value) {{ me.value = value }}\n}}\n\
             box Node {{\n  {field}\n  v: i64\n  birth({formal}, v: i64) {{ me.next = {store}  me.v = v }}\n}}\n\
             static box Main {{\n  main() {{\n    local leaf = new Leaf(1)\n    local n = new Node({actual}, {second})\n    {tail}\n  }}\n}}\n"
        );
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&source), |view, _| {
                    view.issue_lifecycle_physical_abi_input().map(|_| ())
                })
                .map(|_| ())
        })
    };
    // A `take` formal is stored only by `move`; every other formal is stored by its bare name.
    let compile_with_second = |formal: &str, field: &str, actual: &str, second: &str, tail: &str| {
        let store = if formal.starts_with("take ") { "move next" } else { "next" };
        compile_stored(formal, store, field, actual, second, tail)
    };
    let compile = |formal: &str, field: &str, actual: &str, tail: &str| compile_with_second(formal, field, actual, "5", tail);
    compile("take next: Leaf", "next: Leaf", "move leaf", "return n.v")
        .unwrap_or_else(|error| panic!("take with move: {error}"));
    let cases = [
        ("take next: Leaf", "next: Leaf", "leaf", "return n.v", "TakeActualRequiresMove"),
        ("take next: i64", "next: i64", "3", "return n.v", "TakeFormalDeclarationUnavailable"),
        ("take next: Leaf?", "next: Leaf?", "move leaf", "return n.v", "TakeFormalDeclarationUnavailable"),
        ("take next: Leaf", "next: Leaf", "move leaf", "return leaf.value", "UseAfterMove"),
    ];
    for (formal, field, actual, tail, tag) in cases {
        let error = compile(formal, field, actual, tail).expect_err(&format!("{formal} / {actual} / {tail}"));
        assert!(error.contains(tag), "{formal} / {actual} / {tail}: {error}");
    }
    // The unmarked formal keeps its meaning: the same actual `leaf` that a `take` formal
    // refuses (`TakeActualRequiresMove`) is accepted for a plain formal.
    compile_stored("next", "next", "next: Leaf", "leaf", "5", "return n.v")
        .unwrap_or_else(|error| panic!("plain formal with a plain actual: {error}"));
    // Ownership spelling: `me.f = x` for a `take` formal and `move x` for a plain formal are
    // named refusals, not a silent borrow and not a raw `move` lowering failure.
    for (formal, store, issue) in [
        ("take next: Leaf", "next", "TakeStoreRequiresMove"),
        ("next", "move next", "MoveRequiresTakeFormal"),
    ] {
        let error = compile_stored(formal, store, "next: Leaf", "move leaf", "5", "return n.v").unwrap_err();
        assert!(error.contains("BirthStoreOwnershipMismatch") && error.contains(issue), "{formal} / {store}: {error}");
    }
    // A `take` formal the birth never hands to a field has nowhere to go: a named refusal,
    // not a late physical-parse failure.
    let error = compile_stored("take next: Leaf", "null", "next: Leaf?", "move leaf", "5", "return n.v").unwrap_err();
    assert!(error.contains("TakeFormalNotStored"), "{error}");
    // Arguments evaluate in source order: a read after `move` inside the same `new` is a
    // use after move, a read before it is not, and a plain handle argument transfers too.
    compile_with_second("take next: Leaf", "next: Leaf", "move leaf", "leaf.value", "return n.v")
        .expect_err("read after move in the same argument list");
    let error = compile_with_second("take next: Leaf", "next: Leaf", "move leaf", "leaf.value", "return n.v").unwrap_err();
    assert!(error.contains("UseAfterMove"), "{error}");
    let error = compile_with_second("next", "next: Leaf", "leaf", "leaf.value", "return n.v").unwrap_err();
    assert!(error.contains("UseAfterMove"), "plain handle argument: {error}");
}

#[test]
fn diagnostic_finishing_accepts_the_same_optimized_pair_cleanup() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = include_str!("../../../../../apps/typed-object-birth-min/main.hako");
        let result = MirCompiler::with_options(true)
            .compile_normal(request(source))
            .unwrap();
        assert!(result.module.functions.values().any(|function| {
            function.blocks.values().any(|block| {
                matches!(
                    block.terminator,
                    Some(MirInstruction::Invoke {
                        operation: crate::mir::instruction::InvokeOperation::HomeRelease { .. },
                        ..
                    })
                ) && block.instructions.iter().any(|instruction| {
                    matches!(
                        instruction,
                        MirInstruction::BinOp {
                            op: BinaryOp::Add,
                            ..
                        }
                    )
                })
            })
        }));
    });
}

#[test]
fn const_f64_bits_row_preserves_signed_zero_and_nan_payload_bits() {
    // Encoder-only evidence: this does not admit NaN or unary minus in source.
    for bits in [
        0u64,
        0x8000_0000_0000_0000,
        0x7ff8_0000_0000_0042,
        0xfff8_0000_0000_0123,
        0x7ff0_0000_0000_0001,
    ] {
        let row = const_f64_bits_row(&ValueId::new(3), f64::from_bits(bits));
        let decoded: Value = serde_json::from_str(&serde_json::to_string(&row).unwrap()).unwrap();
        assert_eq!(decoded["op"], "const_f64_bits");
        assert_eq!(decoded["dst"].as_u64(), Some(3));
        assert_eq!(decoded["bits"].as_u64(), Some(bits));
    }
}

include!("physical_program_json_composite_tests.rs");

include!("physical_program_json_owned_fields_tests.rs");

#[path = "physical_program_json_owned_object_layout_tests.rs"]
mod owned_object_layout_tests;

#[test]
fn integer_negation_wire_rejects_swapped_operands() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(
            request("static box Main {
              f(n: i64): i64 { return -n }
              main() { print(me.f(4)); return 0 }
            }"),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let input = view.issue_lifecycle_physical_abi_input()?;
                let function = &view.module().functions["Main.f/1"];
                let (dst, operand) = function.blocks.values().flat_map(crate::mir::BasicBlock::all_instructions)
                    .find_map(|row| match row {
                        MirInstruction::UnaryOp { dst, op: crate::mir::UnaryOp::Neg, operand } => Some((*dst, *operand)),
                        _ => None,
                    }).expect("original MIR Neg");
                let wire: Value = serde_json::from_str(&emit_lifecycle_physical_abi_json(&input)?).unwrap();
                let functions = wire["functions"].as_array().unwrap();
                let callee = crate::mir::test_support::published_function(functions, "Main.f/1").unwrap();
                let rows = callee["blocks"].as_array().unwrap().iter()
                    .find_map(|block| {
                        let rows = block["instructions"].as_array()?;
                        rows.iter().any(|row| row["instruction"]["op"] == "sub").then_some(rows)
                    }).expect("expanded Neg rows");
                let position = rows.iter().position(|row| row["instruction"]["op"] == "sub").unwrap();
                let zero = &rows[position - 1];
                let row = &rows[position]["instruction"];
                let constant = ValueId(zero["instruction"]["dst"].as_u64().unwrap().try_into().unwrap());
                assert!(verify_integer_negation(zero, row, constant, dst, operand).is_ok());
                let mut reversed = row.clone();
                reversed["lhs"] = row["rhs"].clone();
                reversed["rhs"] = row["lhs"].clone();
                assert!(verify_integer_negation(zero, &reversed, constant, dst, operand).is_err());
                Ok(())
            },
        ).unwrap();
    });
}
