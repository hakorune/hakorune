//! A module that writes user box fields is written as canonical v3 through
//! the public route, and its written bytes are read again by the source-free
//! reader: the report capsules of `hako_alloc` (two boxes, 25 and 29 i64
//! fields, seven functions, 54 exact-slot writes, Text, receiver carriers).
use crate::mir::{MirCompiler, NormalCompileRequestV1};
use serde_json::Value;

const SOURCE: &str = "lang/src/hako_alloc/memory/segment_allocation_modeled_ledger_report_box.hako";

/// The bytes the CLI's `--emit-mir-json` writes for the source: the same
/// materialization (macros on, which generate `equals` and `toString`) and
/// the same public route.
fn written_bytes() -> String {
    written_bytes_of(
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SOURCE)).unwrap(),
    )
}

fn written_bytes_of(text: String) -> String {
    use crate::runner::modes::common_util::normal_callable::{
        materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1 as Outcome,
    };
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let request = match materialize_normal_callable_program_v1(text, Default::default()).unwrap() {
        Outcome::SourceBacked(source) =>
            NormalCompileRequestV1::for_mir_mode_callable_source(source, Some(SOURCE), Default::default()),
        Outcome::Compatibility(origin) =>
            NormalCompileRequestV1::for_mir_mode_compatibility(origin, Some(SOURCE), Default::default()),
    };
    let output = tempfile::NamedTempFile::new().unwrap();
    match MirCompiler::with_options(true)
        .compile_normal_for_mir_json(request, None, |view, verification| {
            assert!(verification.is_ok(), "{verification:?}");
            crate::runner::mir_json_emit::emit_mir_json_for_published_view(view, output.path())
        })
        .unwrap()
    {
        crate::mir::NormalPublishedCompileOutcome::Consumed(()) => {}
        crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(result) => {
            crate::runner::mir_json_emit::emit_mir_json_for_harness(&result.module, output.path()).unwrap()
        }
    }
    std::fs::read_to_string(output.path()).unwrap()
}

#[test]
fn box_field_writes_are_written_as_v3_and_read_again_from_their_bytes() {
    check_written_string_length();
    check_written_null_void_and_not();
    let document = crate::runner::json_v1_bridge::parse_canonical_document_transport_v1(&written_bytes()).unwrap();
    let module = &document["canonical_transport_v1"];
    assert_eq!(module["version"], 3);
    let tables: Vec<_> = module["object_definitions"].as_array().unwrap().iter()
        .map(|row| (row["object"].as_u64().unwrap(), row["fields"].as_array().unwrap().len())).collect();
    assert_eq!(tables, [(0, 25), (1, 29)]);
    // The older tables do not repeat the two declared boxes.
    assert_eq!(document["user_box_decls"], serde_json::json!([]));
    assert_eq!(document["typed_object_plans"], serde_json::json!([]));
    let functions = document["functions"].as_array().unwrap();
    // The source is a component: its six box functions and no entry.
    assert_eq!(functions.len(), 6);
    let rows = || functions.iter().flat_map(|function| function["blocks"].as_array().unwrap())
        .flat_map(|block| block["instructions"].as_array().unwrap());
    assert_eq!(rows().filter(|row| row["operation"]["kind"] == "field_set").count(), 54);
    assert_eq!(rows().filter(|row| row["op"] == "const" && row["value"]["type"] == "string").count(), 4);
    for function in functions {
        let metadata = function["metadata"].as_object().unwrap();
        let mut keys: Vec<_> = metadata.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["canonical_transport_v1", "declared_param_decls", "value_types"]);
        let contract = &metadata["canonical_transport_v1"];
        let lanes = &contract["physical_param_carriers"];
        let name = function["name"].as_str().unwrap();
        // The builder's list, written whole: the receiver on the existing
        // i64 lane, and `equals`'s other formal as issued.
        match contract["signature"]["params"].as_array().unwrap().len() {
            0 => assert!(lanes.is_null() || lanes == &serde_json::json!([]), "{name}: {lanes}"),
            count => {
                assert_eq!(lanes.as_array().map(Vec::len), Some(count), "{name}: {lanes}");
                assert_eq!(lanes[0], "existing_callable_i64", "{name}");
            }
        }
        if name.ends_with(".toString/0") {
            assert_eq!(contract["signature"]["return_type"], "string");
        }
        let _: &Value = &metadata["value_types"];
    }
}

fn check_written_null_void_and_not() {
    use crate::mir::{ConstValue, MirInstruction, UnaryOp, ValueId};
    use crate::runner::mir_json_emit::{canonical_transport::TransportV1, emitters};
    use serde_json::json;

    let mut function = super::make_function("v3_scalar_rows", false);
    let block = function.entry_block;
    let body = function.get_block_mut(block).unwrap();
    for (dst, value) in [(1, ConstValue::Null), (2, ConstValue::Void), (3, ConstValue::Bool(true))] {
        body.add_instruction(MirInstruction::Const { dst: ValueId(dst), value });
    }
    body.add_instruction(MirInstruction::UnaryOp {
        dst: ValueId(4), op: UnaryOp::Not, operand: ValueId(3),
    });
    let emit = |transport| {
        let mut rows = Vec::new();
        emitters::emit_non_phi_instructions(
            &function, &function.blocks[&block], None, transport, &[], &Default::default(), &mut rows,
        )?;
        Ok::<_, String>(rows)
    };
    let rows = emit(TransportV1::BOXES).unwrap();
    let legacy = emit(TransportV1::GENERIC).unwrap();
    assert_eq!(rows[0]["value"], json!({"type": "null", "value": null}));
    assert_eq!(rows[1]["value"], json!({"type": "void", "value": 0}));
    assert_eq!(rows[2]["value"], json!({"type": "i1", "value": true}));
    assert_eq!(rows[3], json!({"op": "unop", "operation": "not", "src": 3, "dst": 4}));
    assert_eq!(legacy[0]["value"], rows[1]["value"]);
    assert!(emit(TransportV1::CANONICAL).unwrap_err().contains("/instruction-outside-profile]"));
}

fn check_written_string_length() {
    use crate::mir::instruction::StringInvokeOperand;
    use crate::mir::{MirInstruction, ValueId};
    use crate::runner::mir_json_emit::{canonical_transport::TransportV1, emitters};

    let mut function = super::make_function("text_length", false);
    let block = function.entry_block;
    let utf8 = "e\u{301}猫";
    function.get_block_mut(block).unwrap().add_instruction(MirInstruction::StringLength {
        dst: ValueId(1),
        value: StringInvokeOperand::StaticText { utf8: utf8.into() },
    });
    let emit = |transport| {
        let mut rows = Vec::new();
        emitters::emit_non_phi_instructions(
            &function, &function.blocks[&block], None, transport, &[], &Default::default(), &mut rows,
        )?;
        Ok::<_, String>(rows)
    };
    assert_eq!(
        emit(TransportV1::BOXES).unwrap(),
        [serde_json::json!({"op": "string_length", "dst": 1, "value": {"kind": "static_text", "utf8": utf8}})],
    );
    assert!(emit(TransportV1::CANONICAL).unwrap_err().contains("/instruction-outside-profile]"));
}

fn rows(document: &Value) -> impl Iterator<Item = &Value> {
    document["functions"].as_array().unwrap().iter()
        .flat_map(|function| function["blocks"].as_array().unwrap())
        .flat_map(|block| block["instructions"].as_array().unwrap())
}

/// v3 carries `string_compare` and a Bool call result as document rows. The
/// executable entry takes neither, and no other result spelling is read.
#[test]
fn string_compare_and_a_bool_call_result_are_document_transport_only() {
    use crate::runner::json_v1_bridge::{decode_string_seed, parse_canonical_document_transport_v1 as read};
    let compare = written_bytes_of(
        r#"static box Main { main() { if "a" == "b" { print(1) } return 0 } }"#.to_owned(),
    );
    let document = read(&compare).unwrap();
    assert!(rows(&document).any(|row| row["op"] == "string_compare" && row["comparison"] == "eq"));
    let refusal = decode_string_seed(&document).err().unwrap();
    assert!(refusal.contains("string-program-profile"), "{refusal}");

    let call = written_bytes_of(
        "static box Main { f() { print(3)\n return true }\n main() { local v = Main.f()\n \
         if v { print(1) }\n return 0 } }"
            .to_owned(),
    );
    let mut document = read(&call).unwrap();
    assert!(rows(&document).any(|row| row["operation"]["result"] == "bool"));
    let refusal = decode_string_seed(&document).err().unwrap();
    assert!(refusal.contains("string-program-root"), "{refusal}");
    for function in document["functions"].as_array_mut().unwrap() {
        for block in function["blocks"].as_array_mut().unwrap() {
            for row in block["instructions"].as_array_mut().unwrap() {
                if row["operation"]["result"] == "bool" {
                    row["operation"]["result"] = "u8".into();
                }
            }
        }
    }
    let refusal = read(&document.to_string()).unwrap_err();
    assert!(refusal.contains("invoke-outside-profile"), "{refusal}");
}

#[test]
fn computed_text_residence_round_trips_and_rejects_bad_lifetimes() {
    use crate::runner::json_v1_bridge::{
        decode_string_seed, parse_canonical_document_transport_v1 as read,
    };

    let bytes = written_bytes_of(r#"
        static box Main {
          main() {
            local first = "a" + "b"
            local second = "c" + "d"
            print(first + "!")
            print(second)
            return 0
          }
        }
    "#.to_owned());
    let document = read(&bytes).unwrap();
    assert!(decode_string_seed(&document).is_ok());
    let function = &document["functions"][0];
    let (block_index, install_index) = function["blocks"].as_array().unwrap().iter()
        .enumerate()
        .find_map(|(index, block)| {
            block["instructions"].as_array().unwrap().iter()
                .position(|row| row["op"] == "string_residence_install")
                .map(|row| (index, row))
        })
        .expect("a computed Text local has an installation row");
    let block_id = &function["blocks"][block_index]["id"];
    let check_refusal = |changed: &Value, reason: &str| {
        let refusal = read(&changed.to_string()).unwrap_err();
        assert!(refusal.contains(reason), "{refusal}");
        let refusal = decode_string_seed(changed).err().expect("invalid Text lifetime");
        assert!(refusal.contains(reason), "{refusal}");
    };

    // Preserve span alignment so these mutations reach ownership verification.
    for (duplicate, reason) in [
        (false, "string-end-order-or-not-live"),
        (true, "string-residence-install-not-newest-temporary"),
    ] {
        let mut changed = document.clone();
        let function = &mut changed["functions"][0];
        let rows = function["blocks"][block_index]["instructions"].as_array_mut().unwrap();
        if duplicate {
            rows.insert(install_index, rows[install_index].clone());
        } else {
            rows.remove(install_index);
        }
        let spans = function["metadata"]["canonical_transport_v1"]["block_spans"]
            .as_array_mut().unwrap().iter_mut().find(|row| row["block"] == *block_id).unwrap();
        let spans = spans["instructions"].as_array_mut().unwrap();
        if duplicate {
            spans.insert(install_index, spans[install_index].clone());
        } else {
            spans.remove(install_index);
        }
        check_refusal(&changed, reason);
    }

    // The first print's temporary Ends before the second print.
    let mut late = document.clone();
    let mut prints = late["functions"][0]["blocks"].as_array_mut().unwrap().iter_mut()
        .flat_map(|block| block["instructions"].as_array_mut().unwrap())
        .filter(|row| row["operation"]["kind"] == "string_print");
    let first = prints.next().unwrap()["operation"]["value"].clone();
    prints.next().unwrap()["operation"]["value"] = first;
    check_refusal(&late, "string-borrow-not-live");
}
