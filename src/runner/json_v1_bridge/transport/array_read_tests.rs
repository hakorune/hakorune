//! Array reads in v3: the approved `array_count_read` and the existing
//! `array_element_read`, written by the one encoder and read back exactly;
//! a v3 document is never a seed.
use super::*;
use crate::mir::instruction::{
    ArrayReadOperationV1, CountedBoxInvokeOperation, CountedBoxTargetV1, FaultFrameMode,
    InvokeOperation, MapPlacementV1, StringInvokeOperand, StringInvokeOperation,
};
use crate::mir::{ArrayReadSiteId, MirInstruction as I, MirModule, MirType};
use serde_json::json;

/// A local Array whose count is printed and returned. Every Fault edge after
/// the allocation releases the Array and returns the Fault.
fn counted_root(dst: Option<ValueId>) -> MirModule {
    let mut module = MirModule::new("array-read".into());
    let mut main = MirFunction::new(
        FunctionSignature { name: "main".into(), params: vec![], return_type: MirType::Integer, effects: EffectMask::PURE },
        BasicBlockId::new(0),
    );
    let (frame, array, count) = (ValueId::new(1), ValueId::new(2), ValueId::new(3));
    let block = |id: u32, rows: Vec<I>, terminator: I| {
        let mut block = BasicBlock::new(BasicBlockId::new(id));
        rows.into_iter().for_each(|row| block.add_instruction(row));
        block.set_terminator(terminator);
        block
    };
    let invoke = |operation, normal: u32, fault: u32| I::Invoke {
        operation,
        fault_frame: frame,
        normal_landing: BasicBlockId::new(normal),
        fault_landing: BasicBlockId::new(fault),
    };
    let release = || InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release {
        object: CountedBoxTargetV1::Array, value: array, nullable: false, end: Box::new([]),
    });
    let fault_exit = || I::ReturnFault { fault_frame: frame };
    let join = |id| block(id, vec![], I::Jump { target: BasicBlockId::new(1), edge_args: None });
    main.blocks.clear();
    for body in [
        block(0, vec![I::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned }],
            invoke(InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted }, 2, 1)),
        block(1, vec![], fault_exit()),
        block(2, vec![
            I::InvokeNormalResult { invoke_block: BasicBlockId::new(0), dst: array },
            I::ArrayRead { site_id: ArrayReadSiteId(0), dst, receiver: array, operation: ArrayReadOperationV1::Count },
        ], invoke(InvokeOperation::String(StringInvokeOperation::Print {
            value: StringInvokeOperand::NormalInteger(count),
        }), 3, 4)),
        block(3, vec![], invoke(release(), 7, 8)),
        block(4, vec![], invoke(release(), 5, 6)),
        join(5),
        join(6),
        block(7, vec![], I::Return { value: Some(count) }),
        block(8, vec![], fault_exit()),
    ] {
        main.add_block(body);
    }
    main.metadata.value_types.insert(count, MirType::Integer);
    main.next_value_id = 4;
    module.add_function(main);
    module
}

fn emit(module: &MirModule) -> Result<String, String> {
    hakorune_runtime::test_support::with_env_vars(
        &[("HAKO_MIR_BUILDER_METHODIZE", None)],
        || crate::runner::mir_json_emit::emit_mir_json_string_for_unpublished_candidate(module),
    )
}

fn rows<'a>(document: &'a Value, op: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    document["functions"][0]["blocks"].as_array().unwrap().iter()
        .flat_map(|block| block["instructions"].as_array().unwrap().iter())
        .filter(move |row| row["op"] == op)
}

fn reads(function: &MirFunction) -> Vec<&I> {
    function.blocks.values().flat_map(|block| &block.instructions)
        .filter(|row| matches!(row, I::ArrayRead { .. })).collect()
}

fn document() -> Value {
    parse_wire_json(&emit(&counted_root(Some(ValueId::new(3)))).unwrap()).unwrap()
}

#[test]
fn v3_document_round_trips_a_count_read_and_its_print() {
    let module = counted_root(Some(ValueId::new(3)));
    let document = document();
    assert_eq!(document["canonical_transport_v1"]["version"], 3, "a public document with an Array is v3");
    assert_eq!(document["canonical_transport_v1"]["object_definitions"], json!([]));
    assert_eq!(rows(&document, "array_count_read").collect::<Vec<_>>(),
        [&json!({"op": "array_count_read", "site_id": 0, "dst": 3, "receiver": 2})]);
    let print = rows(&document, "invoke").find(|row| row["operation"]["kind"] == "string_print").unwrap();
    assert_eq!(print["operation"]["value"], json!({"kind": "normal_integer", "value": 3}));
    assert_eq!(document["functions"][0]["metadata"]["value_types"], json!({"3": "i64"}));
    let decoded = decode_canonical_document(&document, None, None).unwrap();
    assert_eq!(reads(&decoded[0]), reads(&module.functions["main"]));
    assert_eq!(decoded[0].metadata.value_types.get(&ValueId::new(3)), Some(&MirType::Integer));
    // Still no seed: the version line refuses it, and its content is outside.
    assert!(matches!(decode_string_seed(&document), Err(reason) if reason.contains("/seed-version]")));
    assert!(admit_content(&document).is_err());
}

#[test]
fn one_encoder_spells_both_reads_and_the_v3_grammar_reads_them_back() {
    let (receiver, index, dst) = (ValueId::new(2), ValueId::new(6), ValueId::new(7));
    let element = crate::mir::public_seed_profile::encode_array_read(
        ArrayReadSiteId(1), Some(dst), receiver, ArrayReadOperationV1::Element { index });
    assert_eq!(element, json!({"op": "array_element_read", "site_id": 1, "dst": 7, "receiver": 2, "index": 6}));
    let profile = ProfileV1 {
        version: VersionV1::Boxes,
        objects: Some(objects::ObjectTable::read(&json!({"object_definitions": []})).unwrap()),
    };
    let read = |row: &Value| instruction::parse(row, &BTreeMap::new(), &profile, None);
    assert_eq!(read(&element).unwrap(), I::ArrayRead {
        site_id: ArrayReadSiteId(1), dst: Some(dst), receiver, operation: ArrayReadOperationV1::Element { index },
    });
    let count = crate::mir::public_seed_profile::encode_array_read(
        ArrayReadSiteId(0), Some(dst), receiver, ArrayReadOperationV1::Count);
    assert_eq!(read(&count).unwrap(), I::ArrayRead {
        site_id: ArrayReadSiteId(0), dst: Some(dst), receiver, operation: ArrayReadOperationV1::Count,
    });
    // A read always gives a value, and each read has exactly its fields.
    let refused = |edit: &dyn Fn(&mut Value), row: &Value| {
        let mut row = row.clone();
        edit(&mut row);
        read(&row).unwrap_err()
    };
    assert!(refused(&|row| row["dst"] = Value::Null, &count).contains("/id-range]"));
    assert!(refused(&|row| row["index"] = json!(6), &count).contains("/missing-or-unknown-field]"));
    assert!(refused(&|row| { row.as_object_mut().unwrap().remove("index"); }, &element)
        .contains("/missing-or-unknown-field]"));
    // v1 and the seed have no read row.
    for version in [VersionV1::Canonical, VersionV1::Seed] {
        let older = ProfileV1 { version, objects: None };
        assert!(instruction::parse(&count, &BTreeMap::new(), &older, None).unwrap_err()
            .contains("/instruction-outside-profile]"));
    }
}

#[test]
fn v3_array_reads_refuse_a_missing_value_and_a_drifted_type() {
    assert!(emit(&counted_root(None)).unwrap_err().contains("/instruction-outside-profile]"));
    let mut drifted = document();
    drifted["functions"][0]["metadata"]["value_types"]["3"] = json!("i1");
    assert!(validate_canonical_document_transport_v1(&drifted).unwrap_err().contains("/producer-type-drift]"));
}
