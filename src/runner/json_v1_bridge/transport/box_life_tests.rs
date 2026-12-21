//! A v3 document that allocates, births and ends a local box (answer §4,
//! `z09`), written by hand. The reader checks the declarations and the
//! closed Home walk proves every path; each refused edit names its step.
use super::box_tests::{function, handle, key, receiver, refused, span};
use super::*;
use crate::mir::instruction::InvokeOperation;
use crate::mir::{MirInstruction as I, MirType};
use serde_json::json;

fn invoke(operation: Value, normal: u32, fault: u32) -> Value {
    json!({"op": "invoke", "operation": operation, "fault_frame": 4, "normal": normal, "fault": fault})
}

fn birth_call(args: Value) -> Value {
    json!({"kind": "birth_call", "target": key("birth_constructor", "P", "birth"), "receiver": 5, "args": args, "effects_bits": 32766})
}

fn release(kind: &str, value: u32) -> Value {
    json!({"kind": kind, "object": 0, "value": value})
}

fn i64_const(dst: u32, value: i64) -> Value {
    json!({"op": "const", "dst": dst, "value": {"type": "i64", "value": value}})
}

fn jump(target: u32) -> Value {
    json!({"op": "jump", "target": target, "edge_args": null})
}

/// `main` of `z09`: allocate P, birth it, release the born alias %6 on
/// Normal, reclaim the unborn %5 when Birth faults.
fn main_blocks() -> Value {
    json!([
        {"id": 0, "instructions": [{"op": "fault_frame_enter", "dst": 4, "mode": "root_owned"},
            invoke(json!({"kind": "new_box", "object": 0}), 8, 4)]},
        {"id": 4, "instructions": [{"op": "return_fault", "fault_frame": 4}]},
        {"id": 5, "instructions": [invoke(release("reclaim_unpublished", 5), 6, 7)]},
        {"id": 6, "instructions": [jump(4)]},
        {"id": 7, "instructions": [jump(4)]},
        {"id": 8, "instructions": [{"op": "invoke_normal_result", "invoke_block": 0, "dst": 5},
            invoke(birth_call(json!([])), 9, 5)]},
        {"id": 9, "instructions": [{"op": "copy", "dst": 6, "src": 5}, i64_const(7, 1),
            {"op": "copy", "dst": 8, "src": 7}, i64_const(9, 1),
            {"op": "binop", "operation": "+", "lhs": 8, "rhs": 9, "dst": 10},
            {"op": "copy", "dst": 11, "src": 10}, i64_const(12, 0),
            invoke(release("home_release", 6), 13, 14)]},
        {"id": 13, "instructions": [{"op": "ret", "value": 12}]},
        {"id": 14, "instructions": [{"op": "return_fault", "fault_frame": 4}]}
    ])
}

/// Rebuild `main` (spans follow its blocks) after an edit of its blocks.
fn main_fn(blocks: Value, next: u32) -> Value {
    let spans: Vec<Value> = blocks.as_array().unwrap().iter().map(|block| {
        let rows = block["instructions"].as_array().unwrap().len();
        json!({"block": block["id"], "instructions": vec![span(); rows - 1], "terminator": span(),
            "return_env": null, "return_env_layout": null})
    }).collect();
    function("main", json!([]), "i64", json!([]), blocks, json!(spans),
        json!({"6": handle("P"), "7": "i64", "8": "i64", "9": "i64", "10": "i64", "11": "i64", "12": "i64"}), next)
}

/// `P.birth/0`: a Birth with nothing to initialize (`fields: []`).
fn p_birth() -> Value {
    function("P.birth/0", json!([handle("P")]), "void", receiver(),
        json!([{"id": 1, "instructions": [{"op": "const", "dst": 1, "value": {"type": "void", "value": 0}}, {"op": "ret", "value": 1}]}]),
        json!([{"block": 1, "instructions": [span()], "terminator": span(), "return_env": null, "return_env_layout": null}]),
        json!({"0": handle("P"), "1": "void"}), 2)
}

fn document_with(blocks: Value, next: u32) -> Value {
    json!({"schema_version": "1.0",
        "canonical_transport_v1": {"version": 3, "module_name": "main",
            "callable_definitions": [{"key": key("birth_constructor", "P", "birth"), "symbol": "P.birth/0"}],
            "object_definitions": [{"object": 0, "name": "P", "destruction": "numeric_no_hook", "fields": []}]},
        "functions": [p_birth(), main_fn(blocks, next)]})
}

fn block(blocks: &mut Value, id: u32) -> &mut Value {
    blocks.as_array_mut().unwrap().iter_mut().find(|block| block["id"] == id).unwrap()
}

/// Replace a cleanup Fault exit with the same step on the same Home, both of
/// whose outcomes then return the Fault.
fn again(blocks: &mut Value, exit: u32, step: Value) {
    block(blocks, exit)["instructions"] = json!([invoke(step, 15, 16)]);
    for id in [15, 16] {
        blocks.as_array_mut().unwrap().push(json!({"id": id, "instructions": [{"op": "return_fault", "fault_frame": 4}]}));
    }
}

fn main_of(document: &Value) -> MirFunction {
    let mut main = None;
    for function in decode_canonical_document(document, None, None).unwrap() {
        if function.signature.name == "main" {
            main = Some(function);
        }
    }
    main.unwrap()
}

#[test]
fn v3_local_box_is_allocated_born_and_ended_on_every_path() {
    let document = document_with(main_blocks(), 13);
    validate_canonical_document_transport_v1(&document).unwrap();
    let main = main_of(&document);
    assert_eq!(
        crate::mir::ownership_ssa::verify_closed_homes(&main, None).unwrap(),
        crate::mir::ownership_ssa::PublishedHomeVerdictV1::Verified
    );
    assert!(matches!(main.blocks[&BasicBlockId::new(8)].terminator,
        Some(I::Invoke { operation: InvokeOperation::Birth(ref birth), .. })
            if birth.receiver == ValueId::new(5) && birth.effects.bits() == 32766));
    assert!(decode_string_seed(&document).is_err());
    assert!(matches!(admit_content(&document), Err(reason) if reason.contains("/string-program-root]")));
}

#[test]
fn v3_local_box_refuses_missing_reversed_repeated_and_healed_steps() {
    let cases: Vec<(&str, u32, Box<dyn Fn(&mut Value)>)> = vec![
        // Drop the reclaim of the unborn Home.
        ("closed-ownership", 13, Box::new(|b| {
            block(b, 5)["instructions"] = json!([jump(4)]);
            b.as_array_mut().unwrap().retain(|block| ![6, 7].contains(&block["id"].as_u64().unwrap()));
        })),
        // Swap release and reclaim.
        ("closed-ownership", 13, Box::new(|b| {
            block(b, 5)["instructions"][0]["operation"]["kind"] = json!("home_release");
            block(b, 9)["instructions"][7]["operation"]["kind"] = json!("reclaim_unpublished");
        })),
        // Release %5 as well after its alias %6.
        ("closed-ownership", 13, Box::new(|b| {
            block(b, 13)["instructions"] = json!([invoke(release("home_release", 5), 15, 14)]);
            b.as_array_mut().unwrap().push(json!({"id": 15, "instructions": [{"op": "ret", "value": 12}]}));
        })),
        // Drop the Birth call: the allocation must not start published.
        ("closed-ownership", 13, Box::new(|b| {
            block(b, 8)["instructions"][1] = jump(9);
            b.as_array_mut().unwrap().retain(|block| ![5, 6, 7].contains(&block["id"].as_u64().unwrap()));
        })),
        // A failed reclaim or release cannot consume its Home again.
        ("closed-ownership", 13, Box::new(|b| again(b, 7, release("reclaim_unpublished", 5)))),
        ("closed-ownership", 13, Box::new(|b| again(b, 14, release("home_release", 6)))),
        // A Fault never returns normally.
        ("closed-ownership", 14, Box::new(|b| block(b, 4)["instructions"] = json!([i64_const(13, 0), {"op": "ret", "value": 13}]))),
        // A box outside the declarations, a Birth of another box, a take.
        ("undeclared-object", 13, Box::new(|b| block(b, 0)["instructions"][1]["operation"]["object"] = json!(3))),
        ("birth-receiver", 13, Box::new(|b| block(b, 8)["instructions"][1]["operation"]["receiver"] = json!(4))),
        ("invoke-arity", 13, Box::new(|b| block(b, 8)["instructions"][1]["operation"] = birth_call(json!([5])))),
        // Shared has no v3 operation.
        ("missing-or-unknown-field", 13, Box::new(|b| block(b, 9)["instructions"][7]["operation"] =
            json!({"kind": "shared_new", "payload": 6}))),
        // A release with no allocation: its handle names no Home.
        ("handle-definition", 13, Box::new(|b| {
            block(b, 0)["instructions"][1] = jump(8);
            block(b, 8)["instructions"] = json!([i64_const(5, 0), jump(9)]);
            b.as_array_mut().unwrap().retain(|block| ![4, 5, 6, 7].contains(&block["id"].as_u64().unwrap()));
        })),
    ];
    for (reason, next, edit) in cases {
        let mut blocks = main_blocks();
        edit(&mut blocks);
        let document = document_with(blocks, next);
        let error = refused(&document);
        assert!(error.contains(&format!("/{reason}]")), "{reason}: {error}");
    }
}

/// The carrier list the reader checked reaches the closed entry: an i64
/// formal is closed with no list, and its non-empty list is refused, as
/// the entry's condition says, with the same function otherwise.
#[test]
fn v3_local_box_entry_reads_the_checked_carrier_list() {
    let with_formal = |carriers: Value| {
        let mut document = document_with(main_blocks(), 13);
        let main = &mut document["functions"][1];
        main["params"] = json!([0]);
        // Unannotated: no entry contract, so the formal needs no list.
        let declared = json!([{"name": "x", "declared_type_name": null, "implicit_receiver": false}]);
        main["metadata"]["declared_param_decls"] = declared.clone();
        let contract = &mut main["metadata"]["canonical_transport_v1"];
        contract["declared_params"] = declared;
        contract["signature"]["params"] = json!(["i64"]);
        contract["physical_param_carriers"] = carriers;
        main["metadata"]["value_types"]["0"] = json!("i64");
        document
    };
    validate_canonical_document_transport_v1(&with_formal(Value::Null)).unwrap();
    let error = refused(&with_formal(json!(["existing_callable_i64"])));
    assert!(error.contains("/closed-ownership]"), "{error}");
}

/// The closed entry itself refuses what the wire cannot spell yet: a take
/// into Birth, a Shared share, an owned result, an unproven alias, and a
/// Birth and release with no allocation, which the walk would never visit.
#[test]
fn closed_box_entry_refuses_takes_shares_owned_results_and_unproven_aliases() {
    use crate::mir::instruction::{BirthArgumentV1, ObjectEndStepV1, SharedDescriptorV1, SharedInvokeOperation};
    let main = main_of(&document_with(main_blocks(), 13));
    let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let edits: Vec<Box<dyn Fn(&mut MirFunction)>> = vec![
        Box::new(|f| {
            let Some(I::Invoke { operation: InvokeOperation::Birth(birth), .. }) =
                &mut f.blocks.get_mut(&BasicBlockId::new(8)).unwrap().terminator else { unreachable!() };
            birth.arguments = Box::new([BirthArgumentV1::Value(ValueId::new(5))]);
        }),
        Box::new(move |f| {
            let Some(I::Invoke { operation, .. }) = &mut f.blocks.get_mut(&BasicBlockId::new(9)).unwrap().terminator else { unreachable!() };
            *operation = InvokeOperation::Shared(SharedInvokeOperation::New {
                descriptor: SharedDescriptorV1 { payload: object, end: vec![ObjectEndStepV1::ReleaseOuter].into_boxed_slice() },
                payload: ValueId::new(6),
            });
        }),
        Box::new(|f| f.signature.return_type = MirType::Box("P".into())),
        Box::new(|f| f.blocks.get_mut(&BasicBlockId::new(0)).unwrap().terminator =
            Some(I::Jump { target: BasicBlockId::new(8), edge_args: None })),
        // %6 is no copy of %5: nothing proves it names the Home.
        Box::new(|f| f.blocks.get_mut(&BasicBlockId::new(9)).unwrap().instructions[0] =
            I::Const { dst: ValueId::new(6), value: crate::mir::ConstValue::Integer(0) }),
    ];
    for edit in edits {
        let mut function = main.clone();
        edit(&mut function);
        assert!(crate::mir::ownership_ssa::verify_closed_homes(&function, None).is_err());
    }
}
