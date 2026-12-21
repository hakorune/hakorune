//! The local Array seed: every reader stage that must refuse a well-formed
//! but wrong document, before any physical issue.
use super::*;
use crate::mir::instruction::{
    CountedBoxInvokeOperation, CountedBoxTargetV1, FaultFrameMode, InvokeOperation, MapPlacementV1,
};
use crate::mir::{ConstValue, MirInstruction as I, MirModule, MirType};
use serde_json::json;

/// `local a = new ArrayBox() return 0`: one checked New and one Release.
fn local_array_root() -> MirModule {
    let mut module = MirModule::new("array-seed".into());
    let mut main = MirFunction::new(
        FunctionSignature {
            name: "main".into(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    main.next_value_id = 4;
    main.metadata.value_types.insert(ValueId::new(3), MirType::Integer);
    let (frame, array, zero) = (ValueId::new(1), ValueId::new(2), ValueId::new(3));
    let entry = main.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.add_instruction(I::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned });
    entry.set_terminator(I::Invoke {
        operation: InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted },
        fault_frame: frame,
        normal_landing: BasicBlockId::new(2),
        fault_landing: BasicBlockId::new(1),
    });
    let mut body = BasicBlock::new(BasicBlockId::new(2));
    body.add_instruction(I::InvokeNormalResult { invoke_block: BasicBlockId::new(0), dst: array });
    body.add_instruction(I::Const { dst: zero, value: ConstValue::Integer(0) });
    body.set_terminator(I::Invoke {
        operation: InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release {
            object: CountedBoxTargetV1::Array,
            value: array,
            nullable: false,
            end: Box::new([]),
        }),
        fault_frame: frame,
        normal_landing: BasicBlockId::new(6),
        fault_landing: BasicBlockId::new(7),
    });
    main.add_block(body);
    for (id, exit) in [(1, I::ReturnFault { fault_frame: frame }), (6, I::Return { value: Some(zero) }),
        (7, I::ReturnFault { fault_frame: frame })]
    {
        let mut block = BasicBlock::new(BasicBlockId::new(id));
        block.set_terminator(exit);
        main.add_block(block);
    }
    module.add_function(main);
    module
}

fn emit(module: &MirModule) -> Result<String, String> {
    hakorune_runtime::test_support::with_env_vars(
        &[("HAKO_MIR_BUILDER_METHODIZE", None)],
        || crate::runner::mir_json_emit::emit_mir_json_string_for_unpublished_candidate(module),
    )
}

pub(super) fn seed() -> Value {
    parse_wire_json(&emit(&local_array_root()).unwrap()).unwrap()
}

fn with_internal_array_type(ty: MirType) -> MirModule {
    let mut module = local_array_root();
    let main = module.functions.get_mut("main").unwrap();
    main.metadata.value_types.insert(ValueId::new(2), ty);
    module
}

fn block(document: &mut Value, id: u64) -> &mut Value {
    document["functions"][0]["blocks"].as_array_mut().unwrap().iter_mut()
        .find(|row| row["id"] == id).unwrap()
}

fn set_exit(document: &mut Value, id: u64, terminator: Value) {
    *block(document, id)["instructions"].as_array_mut().unwrap().last_mut().unwrap() = terminator;
}

fn refusal(document: &Value) -> String {
    decode_string_seed(document).err().expect("refused")
}

pub(super) fn as_v3(document: &Value) -> Value {
    let mut document = document.clone();
    let transport = &mut document["canonical_transport_v1"];
    transport["version"] = json!(3);
    transport["object_definitions"] = json!([]);
    let metadata = &mut document["functions"][0]["metadata"];
    *metadata = json!({
        "canonical_transport_v1": metadata["canonical_transport_v1"],
        "declared_param_decls": metadata["declared_param_decls"],
        "value_types": metadata["value_types"]
    });
    document
}

fn v3_refusal(document: &Value) -> String {
    validate_canonical_document_transport_v1(&as_v3(document)).unwrap_err()
}

fn assert_refusal_in_both_versions(document: &Value, stage: &str, cause: &str) {
    for issue in [refusal(document), v3_refusal(document)] {
        assert!(issue.contains(stage) && issue.contains(cause), "{issue}");
    }
}

#[test]
fn local_array_seed_round_trips_new_and_release() {
    let document = seed();
    assert_eq!(document["canonical_transport_v1"]["version"], 2);
    assert_eq!(block(&mut document.clone(), 0)["instructions"][1]["operation"],
        json!({"kind":"array_new","placement":"direct_counted"}));
    assert_eq!(block(&mut document.clone(), 2)["instructions"][2]["operation"],
        json!({"kind":"counted_box_release","value":2,"nullable":false,"builtin_target":"array","end":[]}));
    assert!(document["functions"][0]["metadata"]["value_types"].get("2").is_none());
    let root = decode_string_seed(&document).unwrap();
    assert_eq!(root.function().blocks.len(), 5);
    let v3 = as_v3(&document);
    for function in decode_canonical_document(&v3, None, None).unwrap() {
        assert_eq!(function.metadata.value_types.get(&ValueId::new(2)),
            Some(&crate::mir::public_seed_profile::projected_array_type()));
    }
    assert!(matches!(decode_string_seed(&v3), Err(reason) if reason.contains("/seed-version]")));
    // The content rules admit the same root from v3: only the version line refuses it.
    assert_eq!(admit_content(&v3).unwrap().function().blocks.len(), 5);
}

/// One more function at either end is refused for the whole document, before
/// any function is read: never the first or last function alone.
#[test]
fn local_array_seed_refuses_an_extra_function_before_or_after_main() {
    for v3 in [false, true] {
        for at_head in [true, false] {
            let mut document = if v3 { as_v3(&seed()) } else { seed() };
            let mut extra = document["functions"][0].clone();
            extra["name"] = json!("helper");
            extra["metadata"]["canonical_transport_v1"]["signature"]["name"] = json!("helper");
            let functions = document["functions"].as_array_mut().unwrap();
            if at_head { functions.insert(0, extra) } else { functions.push(extra) }
            if v3 {
                assert_eq!(decode_canonical_document(&document, None, None).unwrap().len(), 2);
            } else {
                assert!(refusal(&document).contains("/string-program-root]"));
            }
            let issue = admit_content(&document).err().expect("refused");
            assert!(issue.contains("/string-program-root]"), "{issue}");
        }
    }
}

#[test]
fn local_array_seed_refuses_a_well_formed_leak_before_physical_issue() {
    let mut document = seed();
    // Release's terminator becomes the existing integer return; the now dead
    // blocks and their spans go too, so vocabulary and structure still hold.
    set_exit(&mut document, 2, json!({"op":"ret","value":3}));
    document["functions"][0]["blocks"].as_array_mut().unwrap().retain(|row| row["id"] != 6 && row["id"] != 7);
    document["functions"][0]["metadata"]["canonical_transport_v1"]["block_spans"].as_array_mut().unwrap()
        .retain(|row| row["block"] != 6 && row["block"] != 7);
    assert_refusal_in_both_versions(&document, "closed-ownership", "MissingDispositionAtExit");
}

#[test]
fn local_array_seed_refuses_double_release_and_fault_path_drift() {
    // A second, well-formed Release on the healthy path with its own landings.
    let mut twice = seed();
    let mut release = block(&mut twice, 2)["instructions"][2].clone();
    (release["normal"], release["fault"]) = (json!(8), json!(9));
    set_exit(&mut twice, 6, release);
    twice["functions"][0]["blocks"].as_array_mut().unwrap().extend([
        json!({"id":8,"instructions":[{"op":"ret","value":3}]}),
        json!({"id":9,"instructions":[{"op":"return_fault","fault_frame":1}]}),
    ]);
    let spans = twice["functions"][0]["metadata"]["canonical_transport_v1"]["block_spans"]
        .as_array_mut().unwrap();
    for (from, to) in [(6, 8), (7, 9)] {
        let mut row = spans.iter().find(|row| row["block"] == from).unwrap().clone();
        row["block"] = json!(to);
        spans.push(row);
    }
    assert_refusal_in_both_versions(&twice, "closed-ownership", "InvalidCountedSlot");

    let mut fault_return = seed();
    set_exit(&mut fault_return, 7, json!({"op":"ret","value":3}));
    assert_refusal_in_both_versions(&fault_return, "closed-ownership", "InvalidFaultPath");

    let mut healthy_fault = seed();
    set_exit(&mut healthy_fault, 6, json!({"op":"return_fault","fault_frame":1}));
    assert_refusal_in_both_versions(&healthy_fault, "closed-ownership", "InvalidFaultPath");
}

#[test]
fn local_array_seed_refuses_fault_side_result_use() {
    let mut document = seed();
    block(&mut document, 1)["instructions"].as_array_mut().unwrap()
        .insert(0, json!({"op":"copy","dst":4,"src":2}));
    document["functions"][0]["metadata"]["canonical_transport_v1"]["next_value_id"] = json!(5);
    for row in document["functions"][0]["metadata"]["canonical_transport_v1"]["block_spans"]
        .as_array_mut().unwrap()
    {
        if row["block"] == 1 {
            row["instructions"].as_array_mut().unwrap().insert(0, json!({"start":0,"end":0,"line":1,"column":1}));
        }
    }
    for issue in [refusal(&document), v3_refusal(&document)] {
        assert!(issue.contains("structural-verification"), "{issue}");
    }
}

#[test]
fn local_array_seed_refuses_other_targets_shares_end_steps_and_types() {
    let release = |edit: &dyn Fn(&mut Value)| {
        let mut document = seed();
        edit(&mut block(&mut document, 2)["instructions"][2]["operation"]);
        refusal(&document)
    };
    assert!(release(&|op| op["builtin_target"] = json!("map")).contains("counted-target"));
    assert!(release(&|op| op["nullable"] = json!(true)).contains("string-program-profile"));
    assert!(release(&|op| op["end"] = json!([{"kind":"release_outer"}])).contains("counted-end"));
    assert!(release(&|op| op["kind"] = json!("counted_box_retain")).contains("invoke-outside-profile"));
    let mut raw = seed();
    block(&mut raw, 0)["instructions"][1]["operation"] = json!({"kind":"array_new"});
    assert!(refusal(&raw).contains("missing-or-unknown-field"), "{}", refusal(&raw));
    for (fake, v3_reason) in [
        (json!("i64"), "projected-result-type"),
        (json!("unknown"), "projected-result-type"),
        (json!({"kind":"handle","box_type":"ArrayBox"}), "undeclared-object"),
    ] {
        let mut typed = seed();
        typed["functions"][0]["metadata"]["value_types"]["2"] = fake;
        let issue = refusal(&typed);
        assert!(issue.contains("projected-result-type") || issue.contains("type-outside-profile"), "{issue}");
        let issue = v3_refusal(&typed);
        assert!(issue.contains(v3_reason), "{issue}");
    }
}

#[test]
fn local_array_writer_drops_the_matching_internal_row_and_restores_it() {
    let projected = crate::mir::public_seed_profile::projected_array_type();
    let document = parse_wire_json(&emit(&with_internal_array_type(projected.clone())).unwrap()).unwrap();
    assert!(document["functions"][0]["metadata"]["value_types"].get("2").is_none());
    let root = decode_string_seed(&document).unwrap();
    assert_eq!(root.function().metadata.value_types.get(&ValueId::new(2)), Some(&projected));
}

#[test]
fn local_array_writer_refuses_a_contradicting_internal_row() {
    for fake in [MirType::Integer, MirType::Bool, MirType::Unknown, MirType::Box("MapBox".into())] {
        let issue = emit(&with_internal_array_type(fake.clone())).err().expect("refused");
        assert!(issue.contains("projected-result-type"), "{fake:?}: {issue}");
    }
}
