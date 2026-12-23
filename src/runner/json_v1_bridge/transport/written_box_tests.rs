//! `z09` (allocate, Birth, release or reclaim) and `ft0s` (explicit `i64`
//! Birth formals) compiled as the CLI does, written through the public
//! route, and decoded again from their saved bytes without source. The
//! decoded functions are compared with the original MIR: declarations,
//! restored entry and exit contracts, carriers, every row, and both Birth
//! edges.
use super::*;
use crate::mir::instruction::InvokeOperation;
use crate::mir::{MirCompiler, MirInstruction as I, NormalCompileRequestV1};

type Functions = BTreeMap<String, MirFunction>;

/// The original functions and the bytes `--emit-mir-json` writes for them.
fn written(path: &str) -> (Functions, String) {
    use crate::runner::modes::common_util::normal_callable::{
        materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1 as Outcome,
    };
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    let request = match materialize_normal_callable_program_v1(text, Default::default()).unwrap() {
        Outcome::SourceBacked(source) =>
            NormalCompileRequestV1::for_mir_mode_callable_source(source, Some(path), Default::default()),
        Outcome::Compatibility(origin) =>
            NormalCompileRequestV1::for_mir_mode_compatibility(origin, Some(path), Default::default()),
    };
    let output = tempfile::NamedTempFile::new().unwrap();
    let originals = match MirCompiler::with_options(true)
        .compile_normal_for_mir_json(request, None, |view, verification| {
            assert!(verification.is_ok(), "{verification:?}");
            crate::runner::mir_json_emit::emit_mir_json_for_published_view(view, output.path())?;
            Ok(view.module().functions.clone())
        })
        .unwrap()
    {
        crate::mir::NormalPublishedCompileOutcome::Consumed(functions) => functions,
        crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(result) => {
            crate::runner::mir_json_emit::emit_mir_json_for_harness(&result.module, output.path()).unwrap();
            result.module.functions.clone()
        }
    };
    (originals.into_iter().collect(), std::fs::read_to_string(output.path()).unwrap())
}

/// The saved bytes, read again by the source-free reader alone.
fn read_again(bytes: &str) -> (Value, Functions) {
    let document = parse_canonical_document_transport_v1(bytes).unwrap();
    let mut functions = Functions::new();
    for function in decode_canonical_document(&document, None, None).unwrap() {
        functions.insert(function.signature.name.clone(), function);
    }
    (document, functions)
}

/// Declarations, entry contracts, carriers and every row agree.
fn round_trips(path: &str) -> (Value, Functions) {
    let (originals, bytes) = written(path);
    let (document, decoded) = read_again(&bytes);
    assert_eq!(document["canonical_transport_v1"]["version"], 3);
    assert_eq!(decoded.keys().collect::<Vec<_>>(), originals.keys().collect::<Vec<_>>());
    for (name, function) in &decoded {
        let original = &originals[name];
        assert_eq!(function.metadata.declared_param_decls, original.metadata.declared_param_decls, "{name}");
        assert_eq!(function.metadata.parameter_entry_contracts, original.metadata.parameter_entry_contracts, "{name}");
        assert_eq!(function.metadata.declared_return_type_name, original.metadata.declared_return_type_name, "{name}");
        assert_eq!(function.metadata.return_exit_contract, original.metadata.return_exit_contract, "{name}");
        let row = document["functions"].as_array().unwrap().iter().find(|row| row["name"] == name.as_str()).unwrap();
        assert_eq!(row["metadata"]["canonical_transport_v1"]["physical_param_carriers"],
            serde_json::json!(original.metadata.physical_param_carrier_transport_tags_v1()), "{name}");
        for (id, block) in &function.blocks {
            assert_eq!(block.instructions, original.blocks[id].instructions, "{name} {id:?}");
            assert_eq!(block.terminator, original.blocks[id].terminator, "{name} {id:?}");
        }
    }
    (document, decoded)
}

fn invoke(function: &MirFunction, block: u32) -> (&InvokeOperation, BasicBlockId, BasicBlockId) {
    match &function.blocks[&BasicBlockId::new(block)].terminator {
        Some(I::Invoke { operation, normal_landing, fault_landing, .. }) => (operation, *normal_landing, *fault_landing),
        other => panic!("bb{block}: {other:?}"),
    }
}

#[test]
fn z09_allocates_births_and_ends_its_box_on_both_birth_edges() {
    let (document, decoded) = round_trips("apps/tests/corpus/audit-repair/in/z09.hako");
    let main = &decoded["main"];
    // Recorded order of the four steps, by block.
    let kinds: Vec<_> = main.blocks.values().filter_map(|block| match &block.terminator {
        Some(I::Invoke { operation, .. }) => Some(match operation {
            InvokeOperation::NewBox { .. } => "new_box",
            InvokeOperation::Birth(_) => "birth_call",
            InvokeOperation::HomeRelease { .. } => "home_release",
            InvokeOperation::ReclaimUnpublished { .. } => "reclaim_unpublished",
            _ => "other",
        }),
        _ => None,
    }).collect();
    assert_eq!(kinds, ["new_box", "reclaim_unpublished", "birth_call", "home_release"]);
    // Executed paths: allocation, then Birth; its Normal edge releases the
    // born alias, its Fault edge reclaims the unborn Home.
    let (_, allocated, _) = invoke(main, 0);
    let birth_block = allocated.as_u32();
    let (InvokeOperation::Birth(birth), normal, fault) = invoke(main, birth_block) else { panic!() };
    assert_eq!((birth.key.owner(), birth.key.arity(), birth.arguments.len()), ("P", 0, 0));
    assert!(matches!(invoke(main, normal.as_u32()).0, InvokeOperation::HomeRelease { .. }));
    assert!(matches!(invoke(main, fault.as_u32()).0,
        InvokeOperation::ReclaimUnpublished { value, .. } if *value == birth.receiver));
    // The call's effects and the definition's are kept apart.
    assert_eq!(birth.effects.bits(), 32766);
    assert_eq!(decoded["P.birth/0"].signature.effects.bits(), 16);
    assert_eq!(document["canonical_transport_v1"]["object_definitions"],
        serde_json::json!([{"object": 0, "name": "P", "destruction": "numeric_no_hook", "fields": []}]));
}

#[test]
fn ft0s_restores_the_entry_contracts_of_its_explicit_i64_birth_formals() {
    let (document, decoded) = round_trips("apps/tests/corpus/forms/in/ft0s.hako");
    for name in ["B.birth/1", "P.birth/1"] {
        let rows: Vec<_> = decoded[name].metadata.parameter_entry_contracts.iter()
            .map(|row| (row.formal_parameter_index, row.source_parameter_index, row.declared_type_name.as_str()))
            .collect();
        assert_eq!(rows, [(1, 0, "i64")], "{name}");
    }
    let birth = decoded["main"].blocks.values().find_map(|block| match &block.terminator {
        Some(I::Invoke { operation: InvokeOperation::Birth(birth), .. }) => Some(birth),
        _ => None,
    }).unwrap();
    assert_eq!((birth.key.owner(), birth.key.arity(), birth.arguments.len()), ("B", 1, 1));
    let fields: Vec<_> = document["canonical_transport_v1"]["object_definitions"].as_array().unwrap().iter()
        .map(|row| (row["object"].as_u64().unwrap(), row["name"].as_str().unwrap(), row["fields"].as_array().unwrap().len()))
        .collect();
    assert_eq!(fields, [(0, "P", 1), (1, "B", 1)]);
}

/// The other public documents v3 newly writes (a static call beside a local
/// box whose Birth takes nothing): their saved bytes read again and agree
/// with the original MIR row for row. One box is made and born; it is
/// released on the call's Normal and Fault edges, and reclaimed unborn
/// when Birth faults.
#[test]
fn every_other_new_v3_document_round_trips() {
    for path in [
        "apps/tests/corpus/static-route-survey/in/cn_in_after_u.hako",
        "apps/tests/corpus/static-route-survey/in/cn_in_local_u.hako",
    ] {
        let (_, decoded) = round_trips(path);
        let mut steps = BTreeMap::new();
        for block in decoded["main"].blocks.values() {
            if let Some(I::Invoke { operation, .. }) = &block.terminator {
                let step = match operation {
                    InvokeOperation::NewBox { .. } => "new_box",
                    InvokeOperation::Birth(_) => "birth_call",
                    InvokeOperation::HomeRelease { .. } => "home_release",
                    InvokeOperation::ReclaimUnpublished { .. } => "reclaim_unpublished",
                    _ => continue,
                };
                *steps.entry(step).or_insert(0) += 1;
            }
        }
        assert_eq!(steps, BTreeMap::from([("birth_call", 1), ("home_release", 2), ("new_box", 1),
            ("reclaim_unpublished", 1)]), "{path}");
    }
}

/// Documents with a declared `i64` return, newly written in v3: each one's
/// saved bytes read again rebuild every entry and exit contract of the
/// original MIR. The key is kept only where the source annotates the
/// return, so a saved document that loses or gains it no longer matches.
#[test]
fn declared_i64_returns_round_trip_with_their_exit_contracts() {
    let base = "apps/tests/corpus/";
    for path in ["audit-triage/in/r6.hako", "audit-triage/in/r7.hako", "mir-s2/in/h4.hako",
        "static-route-survey/in/cn_ii_after_d.hako", "static-route-survey/in/cn_ii_local_d.hako",
        "static-route-survey/in/cn_in_after_d.hako", "static-route-survey/in/cn_in_local_d.hako"]
    {
        let (_, decoded) = round_trips(&format!("{base}{path}"));
        assert!(decoded.values().any(|function| function.metadata.return_exit_contract.is_some()), "{path}");
    }
    let key = |document: &Value, name: &str| document["functions"].as_array().unwrap().iter()
        .find(|row| row["name"] == name).unwrap()["metadata"]["canonical_transport_v1"]["declared_return_type_name"].clone();
    let (_, annotated) = written(&format!("{base}static-route-survey/in/cn_in_after_d.hako"));
    let (original, bare) = written(&format!("{base}static-route-survey/in/cn_in_after_u.hako"));
    let annotated = parse_canonical_document_transport_v1(&annotated).unwrap();
    assert_eq!(key(&annotated, "Main.f/0"), "i64");
    let mut bare: Value = serde_json::from_str(&bare).unwrap();
    assert!(key(&bare, "Main.f/0").is_null());
    // Gaining the key on the unannotated `Main.f/0` reads, but no longer
    // matches its original MIR; losing it on the annotated one likewise.
    let row = bare["functions"].as_array_mut().unwrap().iter_mut().find(|row| row["name"] == "Main.f/0").unwrap();
    row["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = serde_json::json!("i64");
    let (_, gained) = read_again(&serde_json::to_string(&bare).unwrap());
    assert_ne!(gained["Main.f/0"].metadata.return_exit_contract, original["Main.f/0"].metadata.return_exit_contract);
    let (original, bytes) = written(&format!("{base}static-route-survey/in/cn_in_after_d.hako"));
    let mut lost: Value = serde_json::from_str(&bytes).unwrap();
    let row = lost["functions"].as_array_mut().unwrap().iter_mut().find(|row| row["name"] == "Main.f/0").unwrap();
    row["metadata"]["canonical_transport_v1"].as_object_mut().unwrap().remove("declared_return_type_name");
    let (_, lost) = read_again(&serde_json::to_string(&lost).unwrap());
    assert_ne!(lost["Main.f/0"].metadata.return_exit_contract, original["Main.f/0"].metadata.return_exit_contract);
}

/// Printing Scripts are written in v3 (`string_print`, `string_add`,
/// `string_end`, computed Integer operands). The saved bytes read again,
/// agree with the original rows, and write again as the same bytes.
#[test]
fn printing_scripts_write_read_and_write_the_same_bytes() {
    for path in ["examples/jit_arith.hako", "tests/mir_snapshots/basic_arithmetic.hako",
        "tests/mir_snapshots/string_concat.hako"]
    {
        let (_, bytes) = written(path);
        let (document, decoded) = round_trips(path);
        let mut module = crate::mir::MirModule::new(
            document["canonical_transport_v1"]["module_name"].as_str().unwrap().to_owned());
        let first: Value = serde_json::from_str(&bytes).unwrap();
        for mut function in decoded.into_values() {
            // The reader keeps no source path; take the written one back.
            let row = first["functions"].as_array().unwrap().iter()
                .find(|row| row["name"] == function.signature.name.as_str()).unwrap();
            function.metadata.source_file = row["metadata"]["canonical_transport_v1"]["source_file"]
                .as_str().map(str::to_owned);
            module.add_function(function);
        }
        let output = tempfile::NamedTempFile::new().unwrap();
        crate::runner::mir_json_emit::emit_mir_json_for_harness(&module, output.path()).unwrap();
        let again: Value = serde_json::from_str(&std::fs::read_to_string(output.path()).unwrap()).unwrap();
        assert_eq!(again["functions"], first["functions"], "{path}");
        assert_eq!(again["canonical_transport_v1"], first["canonical_transport_v1"], "{path}");
    }
}

/// An Integer print operand needs a producer: rows that only feed each
/// other are not one.
#[test]
fn a_cycle_of_arithmetic_is_no_integer_operand() {
    let (_, bytes) = written("tests/mir_snapshots/basic_arithmetic.hako");
    let mut document: Value = serde_json::from_str(&bytes).unwrap();
    let mut changed = 0;
    for function in document["functions"].as_array_mut().unwrap() {
        for block in function["blocks"].as_array_mut().unwrap() {
            for row in block["instructions"].as_array_mut().unwrap() {
                if row["op"] == "binop" {
                    row["lhs"] = row["dst"].clone();
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 0);
    assert!(parse_canonical_document_transport_v1(&document.to_string()).is_err());
}
