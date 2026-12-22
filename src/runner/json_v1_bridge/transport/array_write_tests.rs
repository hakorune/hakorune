//! Checked I64 Array element writes in the public document: the approved
//! `array_element_write` spelling, read back exactly in v3 (and in v1, which
//! the old private inputs keep), never a seed.
use super::*;
use crate::mir::instruction::{
    ArrayElementWriteValueV1, CountedBoxInvokeOperation, CountedBoxTargetV1, FaultFrameMode,
    InvokeOperation, MapPlacementV1,
};
use crate::mir::{
    ArrayElementWriteKind as Kind, ArrayWriteProducerKind as Producer, ArrayWriteSiteId, ConstValue,
    MirInstruction as I, MirModule, MirType,
};
use serde_json::json;

/// A local Array, then one write of each surface: every write's Fault edge
/// releases the Array and returns the Fault; the Normal path releases it once.
/// Each landing is its own block, as the Lower emits them.
fn written_root(writes: &[(Kind, Producer, bool)], value: impl Fn(ValueId) -> ArrayElementWriteValueV1) -> MirModule {
    let mut module = MirModule::new("array-write".into());
    let mut main = MirFunction::new(
        FunctionSignature { name: "main".into(), params: vec![], return_type: MirType::Integer, effects: EffectMask::PURE },
        BasicBlockId::new(0),
    );
    let (frame, array) = (ValueId::new(1), ValueId::new(2));
    let mut next_value = 3;
    let mut fresh = |main: &mut MirFunction, block: &mut BasicBlock, integer| {
        let id = ValueId::new(next_value);
        next_value += 1;
        main.metadata.value_types.insert(id, MirType::Integer);
        block.add_instruction(I::Const { dst: id, value: ConstValue::Integer(integer) });
        id
    };
    let entry = main.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.add_instruction(I::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned });
    entry.set_terminator(I::Invoke {
        operation: InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted },
        fault_frame: frame,
        normal_landing: BasicBlockId::new(2),
        fault_landing: BasicBlockId::new(1),
    });
    let release = |normal: u32, fault: u32| I::Invoke {
        operation: InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release {
            object: CountedBoxTargetV1::Array, value: array, nullable: false, end: Box::new([]),
        }),
        fault_frame: frame,
        normal_landing: BasicBlockId::new(normal),
        fault_landing: BasicBlockId::new(fault),
    };
    let fault_exit = BasicBlockId::new(1);
    let mut next_block = 10;
    // A release on a Fault path: both of its landings join the Fault exit.
    let unwind_release = |main: &mut MirFunction, at: u32, next_block: &mut u32| {
        let (normal, fault) = (*next_block, *next_block + 1);
        *next_block += 2;
        let mut unwind = BasicBlock::new(BasicBlockId::new(at));
        unwind.set_terminator(release(normal, fault));
        main.add_block(unwind);
        for landing in [normal, fault] {
            let mut join = BasicBlock::new(BasicBlockId::new(landing));
            join.set_terminator(I::Jump { target: fault_exit, edge_args: None });
            main.add_block(join);
        }
    };
    let mut current = BasicBlock::new(BasicBlockId::new(2));
    current.add_instruction(I::InvokeNormalResult { invoke_block: BasicBlockId::new(0), dst: array });
    for (site, (kind, producer, indexed)) in writes.iter().enumerate() {
        let index = indexed.then(|| fresh(&mut main, &mut current, 0));
        let written = fresh(&mut main, &mut current, site as i64 + 1);
        let (normal, cleanup) = (next_block, next_block + 1);
        next_block += 2;
        current.set_terminator(I::Invoke {
            operation: InvokeOperation::ArrayElementWrite {
                site_id: ArrayWriteSiteId(site as u32), kind: *kind, producer: *producer,
                receiver: array, index, value: value(written),
            },
            fault_frame: frame,
            normal_landing: BasicBlockId::new(normal),
            fault_landing: BasicBlockId::new(cleanup),
        });
        main.add_block(std::mem::replace(&mut current, BasicBlock::new(BasicBlockId::new(normal))));
        unwind_release(&mut main, cleanup, &mut next_block);
    }
    let zero = fresh(&mut main, &mut current, 0);
    let (exit_id, failed) = (next_block, next_block + 1);
    current.set_terminator(release(exit_id, failed));
    main.add_block(current);
    let mut exit = BasicBlock::new(BasicBlockId::new(exit_id));
    exit.set_terminator(I::Return { value: Some(zero) });
    main.add_block(exit);
    let mut failed_exit = BasicBlock::new(BasicBlockId::new(failed));
    failed_exit.set_terminator(I::ReturnFault { fault_frame: frame });
    main.add_block(failed_exit);
    let mut fault = BasicBlock::new(fault_exit);
    fault.set_terminator(I::ReturnFault { fault_frame: frame });
    main.add_block(fault);
    main.next_value_id = next_value;
    module.add_function(main);
    module
}

const SURFACES: [(Kind, Producer, bool); 5] = [
    (Kind::LiteralAppend, Producer::Literal, false),
    (Kind::Push, Producer::MethodCall, false),
    (Kind::Set, Producer::MethodCall, true),
    (Kind::Insert, Producer::MethodCall, true),
    (Kind::Set, Producer::IndexAssignment, true),
];

fn emit(module: &MirModule) -> Result<String, String> {
    hakorune_runtime::test_support::with_env_vars(
        &[("HAKO_MIR_BUILDER_METHODIZE", None)],
        || crate::runner::mir_json_emit::emit_mir_json_string_for_unpublished_candidate(module),
    )
}

fn writes(function: &MirFunction) -> Vec<InvokeOperation> {
    let mut blocks: Vec<_> = function.blocks.values().collect();
    blocks.sort_by_key(|block| block.id);
    blocks.into_iter().filter_map(|block| match &block.terminator {
        Some(I::Invoke { operation: operation @ InvokeOperation::ArrayElementWrite { .. }, .. }) => Some(operation.clone()),
        _ => None,
    }).collect()
}

#[test]
fn canonical_document_round_trips_each_checked_write_surface() {
    let module = written_root(&SURFACES, ArrayElementWriteValueV1::Scalar);
    let document = parse_wire_json(&emit(&module).unwrap()).unwrap();
    assert_eq!(document["canonical_transport_v1"]["version"], 3, "a public document with an Array is v3");
    let rows: Vec<_> = document["functions"][0]["blocks"].as_array().unwrap().iter()
        .flat_map(|block| block["instructions"].as_array().unwrap().iter())
        .filter(|row| row["operation"]["kind"] == "array_element_write").cloned().collect();
    assert_eq!(rows.len(), SURFACES.len());
    assert_eq!(rows[2]["operation"], json!({"kind": "array_element_write", "write_kind": "set",
        "producer": "method_call", "site_id": 2, "receiver": 2, "index": 5, "value": 6}));
    assert_eq!(rows[4]["operation"]["producer"], "index_assignment");
    assert!(rows.iter().all(|row| row["op"] == "invoke" && row["fault_frame"] == 1));
    let read = decode_canonical_document(&document, None, None).unwrap().last().map(writes).unwrap();
    assert_eq!(read, writes(&module.functions["main"]));
    // A write is outside the seed content, and the seed grammar has no write row.
    assert!(matches!(decode_string_seed(&document), Err(reason) if reason.contains("/string-program-profile]")));
    let mut seed = document.clone();
    seed["canonical_transport_v1"]["version"] = json!(2);
    seed["canonical_transport_v1"].as_object_mut().unwrap().remove("object_definitions");
    assert!(decode_canonical_document(&seed, None, None).is_err());
}

#[test]
fn canonical_document_round_trips_a_static_text_literal_element() {
    let module = written_root(&SURFACES[..1], |_| ArrayElementWriteValueV1::Text(
        crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "p".into() }));
    let document = parse_wire_json(&emit(&module).unwrap()).unwrap();
    let read = decode_canonical_document(&document, None, None).unwrap().last().map(writes).unwrap();
    assert_eq!(read, writes(&module.functions["main"]));
}

#[test]
fn canonical_document_refuses_writes_outside_the_checked_i64_spelling() {
    let text = written_root(&SURFACES[1..2], |_| ArrayElementWriteValueV1::Text(
        crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() }));
    assert!(emit(&text).unwrap_err().contains("/instruction-outside-profile]"));
    let document = parse_wire_json(&emit(&written_root(&SURFACES, ArrayElementWriteValueV1::Scalar)).unwrap()).unwrap();
    let tamper = |edit: &dyn Fn(&mut Value)| {
        let mut document = document.clone();
        let row = document["functions"][0]["blocks"].as_array_mut().unwrap().iter_mut()
            .flat_map(|block| block["instructions"].as_array_mut().unwrap().iter_mut())
            .find(|row| row["operation"]["write_kind"] == "push").unwrap();
        edit(&mut row["operation"]);
        validate_canonical_document_transport_v1(&document).unwrap_err()
    };
    assert!(tamper(&|row| row["write_kind"] = json!("set")).contains("/array-write-shape]"));
    assert!(tamper(&|row| row["write_kind"] = json!("append")).contains("/array-write-kind]"));
    assert!(tamper(&|row| row["producer"] = json!("legacy")).contains("/array-write-producer]"));
    assert!(tamper(&|row| row["representation"] = json!("i64")).contains("/missing-or-unknown-field]"));
}
