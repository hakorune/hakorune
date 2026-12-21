//! v3 documents with user boxes, written by hand: the reader alone checks the
//! declaration table, box handle types, text and borrowed field writes.
use super::*;
use serde_json::json;

pub(super) fn span() -> Value {
    json!({"start": 0, "end": 1, "line": 1, "column": 1})
}

pub(super) fn function(name: &str, params: Value, ret: &str, declared: Value, blocks: Value, spans: Value, types: Value, next: u32) -> Value {
    let ret = if ret.starts_with('{') { serde_json::from_str(ret).unwrap() } else { json!(ret) };
    let param_values: Vec<u32> = (0..params.as_array().unwrap().len() as u32).collect();
    json!({"name": name, "params": param_values, "blocks": blocks,
        "metadata": {"declared_param_decls": declared.clone(), "value_types": types,
            "canonical_transport_v1": {"signature": {"name": name, "params": params, "return_type": ret, "effects_bits": 16},
                "entry_block": blocks[0]["id"], "next_value_id": next, "locals": [], "physical_param_carriers": null,
                "source_file": null, "line_number": null, "declared_params": declared, "block_spans": spans}}})
}

pub(super) fn receiver() -> Value {
    json!([{"name": "me", "declared_type_name": null, "implicit_receiver": true}])
}

pub(super) fn handle(name: &str) -> Value {
    json!({"kind": "handle", "box_type": name})
}

/// `birth` writing `field` of `object` on its borrowed receiver (answer §4).
fn birth(owner: &str, object: u32) -> Value {
    function(&format!("{owner}.birth/0"), json!([handle(owner)]), "void", receiver(),
        json!([
            {"id": 6, "instructions": [
                {"op": "fault_frame_enter", "dst": 2, "mode": "borrowed"},
                {"op": "const", "dst": 1, "value": {"type": "i64", "value": 7}},
                {"op": "invoke", "operation": {"kind": "field_set", "mode": "exact_slot",
                    "field": {"object": object, "ordinal": 0}, "base": 0, "value": 1},
                    "fault_frame": 2, "normal": 8, "fault": 7}]},
            {"id": 7, "instructions": [{"op": "return_fault", "fault_frame": 2}]},
            {"id": 8, "instructions": [{"op": "const", "dst": 3, "value": {"type": "void", "value": 0}}, {"op": "ret", "value": 3}]}
        ]),
        json!([
            {"block": 6, "instructions": [span(), span()], "terminator": span(), "return_env": null, "return_env_layout": null},
            {"block": 7, "instructions": [], "terminator": span(), "return_env": null, "return_env_layout": null},
            {"block": 8, "instructions": [span()], "terminator": span(), "return_env": null, "return_env_layout": null}
        ]),
        json!({"0": handle(owner), "1": "i64", "3": "void"}), 4)
}

fn to_string(owner: &str) -> Value {
    function(&format!("{owner}.toString/0"), json!([handle(owner)]), "string", receiver(),
        json!([{"id": 3, "instructions": [
            {"op": "const", "dst": 1, "value": {"type": "string", "value": format!("{owner}(")}},
            {"op": "const", "dst": 2, "value": {"type": "string", "value": ")"}},
            {"op": "binop", "operation": "+", "lhs": 1, "rhs": 2, "dst": 3, "dst_type": "string"},
            {"op": "ret", "value": 3}]}]),
        json!([{"block": 3, "instructions": [span(), span(), span()], "terminator": span(), "return_env": null, "return_env_layout": null}]),
        json!({"0": handle(owner), "1": "string", "2": "string", "3": "string"}), 4)
}

fn main_fn() -> Value {
    function("main", json!([]), "i64", json!([]),
        json!([{"id": 0, "instructions": [{"op": "const", "dst": 0, "value": {"type": "i64", "value": 0}}, {"op": "ret", "value": 0}]}]),
        json!([{"block": 0, "instructions": [span()], "terminator": span(), "return_env": null, "return_env_layout": null}]),
        json!({"0": "i64"}), 1)
}

fn bare_document(function: Value) -> Value {
    json!({
        "schema_version": "1.0",
        "canonical_transport_v1": {
            "version": 3, "module_name": "main",
            "callable_definitions": [], "object_definitions": []
        },
        "functions": [function]
    })
}

fn check_ordinary_integer_call() {
    let target = json!({"namespace": "static_box_method", "owner": "Calc", "name": "bump", "arity": 1});
    let mut document = bare_document(function("main", json!([]), "i64", json!([]),
        json!([{"id": 0, "instructions": [
            {"op": "const", "dst": 0, "value": {"type": "i64", "value": 3}},
            {"op": "canonical_call", "call": {"dst": 1, "target": target, "args": [0],
                "flags": {"tail_call": false, "no_return": false, "can_inline": false, "is_constructor": false},
                "effects_bits": 0}},
            {"op": "ret", "value": 1}
        ]}]),
        json!([{"block": 0, "instructions": [span(), span()], "terminator": span(),
            "return_env": null, "return_env_layout": null}]),
        json!({"1": "i64"}), 2));
    let mut callee = function("Calc.bump/1", json!(["unknown"]), "unknown",
        json!([{"name": "input", "declared_type_name": null, "implicit_receiver": false}]),
        json!([{"id": 0, "instructions": [
            {"op": "const", "dst": 1, "value": {"type": "i64", "value": 1}},
            {"op": "binop", "operation": "+", "lhs": 0, "rhs": 1, "dst": 2},
            {"op": "ret", "value": 2}
        ]}]),
        json!([{"block": 0, "instructions": [span(), span()], "terminator": span(),
            "return_env": null, "return_env_layout": null}]), json!({}), 3);
    callee["metadata"]["canonical_transport_v1"]["physical_param_carriers"] = json!(["existing_callable_i64"]);
    functions(&mut document).push(callee);
    document["canonical_transport_v1"]["callable_definitions"] =
        json!([{"key": target, "symbol": "Calc.bump/1"}]);
    assert_eq!(parse_canonical_document_transport_v1(&document.to_string()).unwrap(), document);
    assert!(matches!(admit_content(&document), Err(reason) if reason.contains("/string-program-root]")));

    let mut non_integer_exit = document.clone();
    functions(&mut non_integer_exit)[1]["blocks"][0]["instructions"][1] =
        json!({"op": "compare", "operation": "==", "lhs": 0, "rhs": 1, "dst": 2});
    assert!(refused(&non_integer_exit).contains("/invoke-result-type]"));

    let mut no_argument_proof = document;
    let caller = &mut functions(&mut no_argument_proof)[0];
    caller["params"] = json!([0]);
    caller["metadata"]["value_types"]["0"] = json!("i64");
    caller["metadata"]["declared_param_decls"] =
        json!([{"name": "input", "declared_type_name": null, "implicit_receiver": false}]);
    let contract = &mut caller["metadata"]["canonical_transport_v1"];
    contract["signature"]["params"] = json!(["unknown"]);
    contract["declared_params"] =
        json!([{"name": "input", "declared_type_name": null, "implicit_receiver": false}]);
    contract["block_spans"][0]["instructions"] = json!([span()]);
    caller["blocks"][0]["instructions"].as_array_mut().unwrap().remove(0);
    assert!(refused(&no_argument_proof).contains("/invoke-result-type]"));
}

fn check_directional_text_add() {
    let document = bare_document(function("main", json!(["unknown"]), "unknown",
        json!([{"name": "input", "declared_type_name": null, "implicit_receiver": false}]),
        json!([{"id": 0, "instructions": [
            {"op": "const", "dst": 1, "value": {"type": "string", "value": ""}},
            {"op": "copy", "dst": 2, "src": 0},
            {"op": "binop", "operation": "+", "lhs": 1, "rhs": 2, "dst": 3},
            {"op": "ret", "value": 3}
        ]}]),
        json!([{"block": 0, "instructions": vec![span(); 3], "terminator": span(),
            "return_env": null, "return_env_layout": null}]),
        json!({}), 4));
    assert_eq!(parse_canonical_document_transport_v1(&document.to_string()).unwrap(), document);
    assert!(matches!(decode_string_seed(&document), Err(reason) if reason.contains("/seed-version]")));
    assert!(matches!(admit_content(&document), Err(reason) if reason.contains("/string-program-profile]")));

    let mut reversed = document.clone();
    let function = &mut functions(&mut reversed)[0];
    function["metadata"]["value_types"]["2"] = json!("string");
    let add = &mut function["blocks"][0]["instructions"][2];
    add["lhs"] = json!(2);
    add["rhs"] = json!(1);
    assert!(refused(&reversed).contains("/text-operation]"));

    let mut subtract = document.clone();
    functions(&mut subtract)[0]["blocks"][0]["instructions"][2]["operation"] = json!("-");
    assert!(refused(&subtract).contains("/text-operation]"));

    let mut wrong_return = document;
    functions(&mut wrong_return)[0]["metadata"]["canonical_transport_v1"]["signature"]["return_type"] =
        json!("i64");
    assert!(refused(&wrong_return).contains("/text-return]"));
}

pub(super) fn key(namespace: &str, owner: &str, name: &str) -> Value {
    json!({"namespace": namespace, "owner": owner, "name": name, "arity": 0})
}

/// The answer's §4 declaration example: P is object 0, B object 1.
fn document() -> Value {
    json!({"schema_version": "1.0",
        "canonical_transport_v1": {"version": 3, "module_name": "main",
            "callable_definitions": [
                {"key": key("birth_constructor", "B", "birth"), "symbol": "B.birth/0"},
                {"key": key("birth_constructor", "P", "birth"), "symbol": "P.birth/0"},
                {"key": key("instance_box_method", "B", "toString"), "symbol": "B.toString/0"}],
            "object_definitions": [
                {"object": 0, "name": "P", "destruction": "numeric_no_hook", "fields": [{"name": "v", "type": "i64", "weak": false}]},
                {"object": 1, "name": "B", "destruction": "numeric_no_hook", "fields": [{"name": "f", "type": "i64", "weak": false}]}]},
        "functions": [with_receiver_lane(birth("B", 1)), birth("P", 0), with_receiver_lane(to_string("B")), main_fn()]})
}

/// The builder's carrier list: the implicit receiver rides the existing i64
/// lane like every other formal (`builder_metadata.rs`).
fn with_receiver_lane(mut function: Value) -> Value {
    function["metadata"]["canonical_transport_v1"]["physical_param_carriers"] = json!(["existing_callable_i64"]);
    function
}

fn carriers(document: &mut Value, at: usize) -> &mut Value {
    &mut document["functions"][at]["metadata"]["canonical_transport_v1"]["physical_param_carriers"]
}

pub(super) fn refused(document: &Value) -> String {
    let error = validate_canonical_document_transport_v1(document).unwrap_err();
    assert!(error.starts_with("[freeze:contract][json-v1/canonical-transport/"), "{error}");
    error
}

fn functions(document: &mut Value) -> &mut Vec<Value> {
    document["functions"].as_array_mut().unwrap()
}

#[test]
fn v3_document_reads_declarations_text_and_borrowed_field_writes() {
    let document = document();
    validate_canonical_document_transport_v1(&document).unwrap();
    let mut read = Vec::new();
    read.extend(decode_canonical_document(&document, None, None).unwrap());
    let birth = read.iter().find(|function| function.signature.name == "B.birth/0").unwrap();
    assert_eq!(birth.signature.params, vec![crate::mir::MirType::Box("B".into())]);
    assert!(birth.blocks.values().any(|block| matches!(block.terminator,
        Some(crate::mir::MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::FieldSet { field, .. }, .. })
            if field.object().declaration_index() == 1 && field.declaration_ordinal() == 0)));
    // The executable seed stays v2 alone; user boxes are outside its content.
    assert!(decode_string_seed(&document).is_err());
    assert!(matches!(admit_content(&document), Err(reason) if reason.contains("/string-program-root]")));
    let empty = bare_document(main_fn());
    parse_canonical_document_transport_v1(&empty.to_string()).unwrap();
    assert!(matches!(decode_string_seed(&empty), Err(reason) if reason.contains("/seed-version]")));

    let mut compare = bare_document(function("main", json!(["unknown"]), "i1",
        json!([{"name": "input", "declared_type_name": null, "implicit_receiver": false}]),
        json!([{"id": 0, "instructions": [
            {"op": "copy", "dst": 1, "src": 0},
            {"op": "const", "dst": 2, "value": {"type": "string", "value": "text"}},
            {"op": "compare", "operation": "==", "cmp_kind": "string", "lhs": 1, "rhs": 2, "dst": 3},
            {"op": "ret", "value": 3}
        ]}]),
        json!([{"block": 0, "instructions": vec![span(); 3], "terminator": span(),
            "return_env": null, "return_env_layout": null}]),
        json!({}), 4));
    assert_eq!(parse_canonical_document_transport_v1(&compare.to_string()).unwrap(), compare);
    let mut fake = compare.clone();
    functions(&mut fake)[0]["metadata"]["value_types"]["1"] = json!("string");
    functions(&mut fake)[0]["blocks"][0]["instructions"][1]["value"] =
        json!({"type": "i64", "value": 1});
    assert!(refused(&fake).contains("/compare-kind-outside-profile]"));
    functions(&mut compare)[0]["blocks"][0]["instructions"][2]["operation"] = json!("<");
    assert!(refused(&compare).contains("/compare-kind-outside-profile]"));
    check_ordinary_integer_call();
    check_directional_text_add();
    check_null_void_and_boolean_not();
}

fn check_null_void_and_boolean_not() {
    use crate::mir::{ConstValue, MirInstruction, UnaryOp};
    let document = bare_document(function(
        "main", json!([]), "i1", json!([]),
        json!([{"id": 0, "instructions": [
            {"op": "const", "dst": 0, "value": {"type": "null", "value": null}},
            {"op": "const", "dst": 1, "value": {"type": "void", "value": 0}},
            {"op": "const", "dst": 2, "value": {"type": "i1", "value": true}},
            {"op": "unop", "operation": "not", "src": 2, "dst": 3},
            {"op": "ret", "value": 3}
        ]}]),
        json!([{"block": 0, "instructions": vec![span(); 4], "terminator": span(),
            "return_env": null, "return_env_layout": null}]),
        json!({"0": "void", "1": "void", "2": "i1", "3": "i1"}), 4,
    ));
    for function in decode_canonical_document(&document, None, None).unwrap() {
        let rows = &function.blocks[&function.entry_block].instructions;
        assert!(matches!(rows[0], MirInstruction::Const { value: ConstValue::Null, .. }));
        assert!(matches!(rows[1], MirInstruction::Const { value: ConstValue::Void, .. }));
        assert!(matches!(rows[3], MirInstruction::UnaryOp { op: UnaryOp::Not, .. }));
    }
    assert!(matches!(decode_string_seed(&document), Err(reason) if reason.contains("/seed-version]")));

    for (index, field, changed, reason) in [
        (0, "value", json!({"type": "null", "value": 0}), "constant-outside-profile"),
        (1, "value", json!({"type": "void", "value": null}), "constant-outside-profile"),
        (2, "value", json!({"type": "i64", "value": 1}), "producer-type-drift"),
        (3, "src", json!(0), "instruction-outside-profile"),
        (3, "operation", json!("neg"), "instruction-outside-profile"),
        (3, "operation", json!("bitnot"), "instruction-outside-profile"),
    ] {
        let mut invalid = document.clone();
        invalid["functions"][0]["blocks"][0]["instructions"][index][field] = changed;
        assert!(refused(&invalid).contains(&format!("/{reason}]")));
    }
    let mut integer = document.clone();
    integer["functions"][0]["blocks"][0]["instructions"][2]["value"] =
        json!({"type": "i64", "value": 1});
    integer["functions"][0]["metadata"]["value_types"].as_object_mut().unwrap().remove("2");
    assert!(refused(&integer).contains("/instruction-outside-profile]"));
    for version in [1, 2] {
        let mut old = document.clone();
        let root = old["canonical_transport_v1"].as_object_mut().unwrap();
        root.insert("version".into(), json!(version));
        root.remove("object_definitions");
        assert!(refused(&old).contains("/constant-outside-profile]"));
        old["functions"][0]["blocks"][0]["instructions"][0]["value"] =
            json!({"type": "void", "value": 0});
        assert!(refused(&old).contains("/instruction-outside-profile]"));
    }
}

#[test]
fn v3_document_refuses_tables_versions_and_references_outside_the_declarations() {
    let mut cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("version", Box::new(|d: &mut Value| d["canonical_transport_v1"]["version"] = json!(4))),
        ("missing-or-unknown-field", Box::new(|d: &mut Value| { d["canonical_transport_v1"].as_object_mut().unwrap().remove("object_definitions"); })),
        ("missing-or-unknown-field", Box::new(|d: &mut Value| d["canonical_transport_v1"]["version"] = json!(1))),
        ("missing-or-unknown-field", Box::new(|d: &mut Value| d["canonical_transport_v1"]["version"] = json!(2))),
        ("object-definitions-placement", Box::new(|d: &mut Value| d["object_definitions"] = d["canonical_transport_v1"]["object_definitions"].clone())),
        ("undeclared-object", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"] = json!([]))),
        ("object-order", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][1]["object"] = json!(0))),
        ("object-name", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][1]["name"] = json!("P"))),
        ("object-destruction", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][0]["destruction"] = json!("hook"))),
        ("field-type-outside-profile", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][0]["fields"][0]["type"] = json!("i1"))),
        ("field-type-outside-profile", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][0]["fields"][0]["weak"] = json!(true))),
        ("field-name", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"][0]["fields"] =
            json!([{"name": "v", "type": "i64", "weak": false}, {"name": "v", "type": "i64", "weak": false}]))),
        // A box no function references.
        ("unreferenced-object", Box::new(|d: &mut Value| d["canonical_transport_v1"]["object_definitions"].as_array_mut().unwrap()
            .push(json!({"object": 9, "name": "Q", "destruction": "numeric_no_hook", "fields": []})))),
        // An undeclared field or box.
        ("undeclared-object", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][2]["operation"]["field"]["object"] = json!(5))),
        ("field-ordinal", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][2]["operation"]["field"]["ordinal"] = json!(1))),
        ("undeclared-object", Box::new(|d: &mut Value| functions(d)[2]["metadata"]["value_types"]["0"] = handle("Q"))),
        // The answer's example: only `object` changed to 0, P's i64 field 0 on B's receiver.
        ("foreign-field", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][2]["operation"]["field"]["object"] = json!(0))),
        ("receiver-type", Box::new(|d: &mut Value| functions(d)[2]["metadata"]["canonical_transport_v1"]["signature"]["params"][0] = handle("P"))),
        // Type mismatches.
        // A drifted table row alone is caught by the producer check first.
        ("producer-type-drift", Box::new(|d: &mut Value| d["functions"][0]["metadata"]["value_types"]["1"] = json!("i1"))),
        ("field-value-type", Box::new(|d: &mut Value| {
            functions(d)[0]["blocks"][0]["instructions"][1]["value"] = json!({"type": "void", "value": 0});
            functions(d)[0]["metadata"]["value_types"]["1"] = json!("void");
        })),
        ("text-return", Box::new(|d: &mut Value| functions(d)[2]["metadata"]["canonical_transport_v1"]["signature"]["return_type"] = json!("i64"))),
        ("text-operation", Box::new(|d: &mut Value| functions(d)[2]["blocks"][0]["instructions"][2]["operation"] = json!("-"))),
        ("constant-outside-profile", Box::new(|d: &mut Value| functions(d)[2]["blocks"][0]["instructions"][0]["value"]["type"] = handle("StringBox"))),
        // The borrowed receiver never escapes and every write returns its Fault.
        ("handle-escape", Box::new(|d: &mut Value| functions(d)[0]["blocks"][2]["instructions"][1]["value"] = json!(0))),
        ("field-frame", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][0]["mode"] = json!("root_owned"))),
        ("field-fault-exit", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][2]["fault"] = json!(8))),
        ("field-set-mode", Box::new(|d: &mut Value| functions(d)[0]["blocks"][0]["instructions"][2]["operation"]["mode"] = json!("dynamic"))),
        // A v3 function's metadata has exactly its three rows: an empty
        // contract list, an exit contract or a placement fact beside them
        // is refused, not skipped.
        ("missing-or-unknown-field", Box::new(|d: &mut Value| functions(d)[0]["metadata"]["parameter_entry_contracts"] = json!([]))),
        ("missing-or-unknown-field", Box::new(|d: &mut Value| functions(d)[0]["metadata"]["return_exit_contract"] = Value::Null)),
        ("missing-or-unknown-field", Box::new(|d: &mut Value| functions(d)[0]["metadata"]["fastmem_regions"] = json!([]))),
        // Only a checked receiver rides the existing i64 lane, never tagged,
        // u64 or another formal; a function that is no instance or Birth
        // definition has no receiver, however it is named or flagged.
        ("carrier-type", Box::new(|d: &mut Value| *carriers(d, 0) = json!(["borrowed_tagged_value"]))),
        ("carrier-type", Box::new(|d: &mut Value| *carriers(d, 0) = json!(["u64_bits_on_i64"]))),
        ("carrier-type", Box::new(|d: &mut Value| {
            let flags = json!([{"name": "me", "declared_type_name": null, "implicit_receiver": false}]);
            functions(d)[0]["metadata"]["declared_param_decls"] = flags.clone();
            functions(d)[0]["metadata"]["canonical_transport_v1"]["declared_params"] = flags;
        })),
        ("carrier-type", Box::new(|d: &mut Value| {
            d["canonical_transport_v1"]["callable_definitions"].as_array_mut().unwrap().pop();
        })),
    ];
    for (reason, corrupt) in cases.drain(..) {
        let mut document = document();
        corrupt(&mut document);
        let error = refused(&document);
        assert!(error.contains(&format!("/{reason}]")), "{reason}: {error}");
    }
}

#[test]
fn v1_and_v2_documents_keep_their_vocabulary() {
    // A box handle or a text constant is outside v1, and v1 gets no table.
    let mut v1 = document();
    v1["canonical_transport_v1"]["version"] = json!(1);
    v1["canonical_transport_v1"].as_object_mut().unwrap().remove("object_definitions");
    assert!(refused(&v1).contains("/type-outside-profile]"));

    let text = json!({"kind": "static_text", "utf8": "e\u{301}猫na"});
    let needle = json!({"kind": "static_text", "utf8": "na"});
    let main = function("main", json!([]), "i64", json!([]),
        json!([
            {"id": 0, "instructions": [
                {"op": "fault_frame_enter", "dst": 0, "mode": "root_owned"},
                {"op": "const", "dst": 1, "value": {"type": "i64", "value": 1}},
                {"op": "string_length", "dst": 2, "value": text},
                {"op": "string_index_of", "dst": 3, "value": text, "needle": needle},
                {"op": "string_index_of_from", "dst": 4, "value": text, "needle": needle, "from": 1},
                {"op": "invoke", "operation": {"kind": "string_print", "value": {"kind": "normal_integer", "value": 4}},
                    "fault_frame": 0, "normal": 1, "fault": 2}]},
            {"id": 1, "instructions": [{"op": "ret", "value": 2}]},
            {"id": 2, "instructions": [{"op": "return_fault", "fault_frame": 0}]}
        ]),
        json!([
            {"block": 0, "instructions": vec![span(); 5], "terminator": span(), "return_env": null, "return_env_layout": null},
            {"block": 1, "instructions": [], "terminator": span(), "return_env": null, "return_env_layout": null},
            {"block": 2, "instructions": [], "terminator": span(), "return_env": null, "return_env_layout": null}
        ]),
        json!({}), 5);
    let mut seed = json!({
        "schema_version": "1.0",
        "canonical_transport_v1": {"version": 2, "module_name": "main", "callable_definitions": []},
        "functions": [main]
    });
    assert!(decode_string_seed(&seed).is_ok());
    seed["canonical_transport_v1"]["version"] = json!(1);
    assert!(refused(&seed).contains("/instruction-outside-profile]"));
    seed["canonical_transport_v1"]["version"] = json!(3);
    seed["canonical_transport_v1"]["object_definitions"] = json!([]);
    validate_canonical_document_transport_v1(&seed).unwrap();
    assert!(matches!(decode_string_seed(&seed), Err(reason) if reason.contains("/seed-version]")));
    // The same Text root passes the content rules from v3.
    admit_content(&seed).unwrap();

    let mut bad_index = seed.clone();
    bad_index["functions"][0]["blocks"][0]["instructions"][1]["value"] =
        json!({"type": "i1", "value": true});
    let mut bad_length = seed.clone();
    bad_length["functions"][0]["blocks"][0]["instructions"][2]["value"] =
        json!({"kind": "normal_integer", "value": 1});
    let error = refused(&bad_length);
    assert!(error.contains("string-text-operand-domain"), "{error}");

    let mut bad_operand = seed;
    bad_operand["functions"][0]["blocks"][0]["instructions"][5]["operation"]["value"]["kind"] =
        json!("normal_bool");
    for (document, tag) in [(bad_index, "integer-operand"), (bad_operand, "bool-operand")] {
        let error = validate_canonical_document_transport_v1(&document).unwrap_err();
        assert!(error.contains(&format!("[public-string/{tag}]")), "{error}");
    }
}

/// `B.birth` with explicit formals after its receiver (values `ids`,
/// declared types `declared`, signature types `formals`), writing the last
/// one to `f`.
fn birth_with_formals(ids: &[u32], declared: &[Value], formals: &[&str], lanes: Value) -> Value {
    let mut document = document();
    document["canonical_transport_v1"]["callable_definitions"][0]["key"]["arity"] = json!(ids.len());
    let birth = &mut functions(&mut document)[0];
    birth["params"] = json!(std::iter::once(0).chain(ids.iter().copied()).collect::<Vec<_>>());
    birth["blocks"][0]["instructions"][2]["operation"]["value"] = json!(ids.last().unwrap());
    let rows = std::iter::once(json!({"name": "me", "declared_type_name": null, "implicit_receiver": true}))
        .chain(declared.iter().enumerate().map(|(at, ty)|
            json!({"name": format!("x{at}"), "declared_type_name": ty, "implicit_receiver": false})))
        .collect::<Vec<_>>();
    birth["metadata"]["declared_param_decls"] = json!(rows);
    for id in ids {
        birth["metadata"]["value_types"][id.to_string()] = json!("i64");
    }
    let contract = &mut birth["metadata"]["canonical_transport_v1"];
    contract["declared_params"] = json!(rows);
    contract["signature"]["params"] = json!(std::iter::once(handle("B"))
        .chain(formals.iter().map(|ty| json!(ty))).collect::<Vec<_>>());
    contract["physical_param_carriers"] = lanes;
    contract["next_value_id"] = json!(ids.iter().max().unwrap() + 1);
    document
}

fn birth_writing_a_formal(declared: Value, formal: &str, lanes: Value) -> Value {
    birth_with_formals(&[9], &[declared], &[formal], lanes)
}

#[test]
fn v3_field_value_is_an_integer_only_when_backed() {
    let lanes = || json!(["existing_callable_i64", "existing_callable_i64"]);
    validate_canonical_document_transport_v1(&birth_writing_a_formal(json!("i64"), "i64", lanes())).unwrap();
    // An unannotated i64 formal has no entry contract and may give no list.
    validate_canonical_document_transport_v1(&birth_writing_a_formal(Value::Null, "i64", Value::Null)).unwrap();
    // A tagged formal in place of a plain i64 one, and an unknown formal the
    // value table calls i64: neither is an integer.
    for document in [
        birth_writing_a_formal(Value::Null, "i64", json!(["existing_callable_i64", "borrowed_tagged_value"])),
        birth_writing_a_formal(Value::Null, "unknown", lanes()),
    ] {
        let error = refused(&document);
        assert!(error.contains("/field-value-type]"), "{error}");
    }
}

fn decoded(document: &Value, name: &str) -> crate::mir::MirFunction {
    decode_canonical_document(document, None, None).unwrap().into_iter()
        .find(|function| function.signature.name == name)
        .unwrap()
}

/// Rebuild the exact numeric entries and keep a borrowed tagged formal
/// separate from the exact entry's source index and value.
#[test]
fn v3_entry_contracts_are_restored_from_declared_i64_formals() {
    let lane = "existing_callable_i64";
    let birth = decoded(&birth_writing_a_formal(json!("i64"), "i64", json!([lane, lane])), "B.birth/0");
    let rows: Vec<_> = birth.metadata.parameter_entry_contracts.iter()
        .map(|row| (row.formal_parameter_index, row.source_parameter_index, row.parameter_value_id.as_u32(),
            row.declared_type_name.as_str(), row.runtime_check_required, row.proof_elision_allowed))
        .collect();
    assert_eq!(rows, [(1, 0, 9, "i64", true, false)]);
    // Shifted ids, and an unannotated explicit formal counted in source order.
    let birth = decoded(&birth_with_formals(&[7, 9], &[Value::Null, json!("i64")], &["i64", "i64"],
        json!([lane, lane, lane])), "B.birth/0");
    let rows: Vec<_> = birth.metadata.parameter_entry_contracts.iter()
        .map(|row| (row.formal_parameter_index, row.source_parameter_index, row.parameter_value_id.as_u32()))
        .collect();
    assert_eq!(rows, [(2, 1, 9)]);
    let mixed = birth_with_formals(&[7, 9], &[Value::Null, json!("usize")], &["unknown", "i64"],
        json!([lane, "borrowed_tagged_value", lane]));
    let birth = decoded(&mixed, "B.birth/0");
    assert_eq!(birth.metadata.parameter_entry_contracts.len(), 1);
    let row = &birth.metadata.parameter_entry_contracts[0];
    assert_eq!((row.formal_parameter_index, row.source_parameter_index, row.parameter_value_id.as_u32()), (2, 1, 9));
    assert_eq!(row.declared_type_name, "usize");
    assert!(row.runtime_check_required);
    assert!(!row.proof_elision_allowed);

    let mut annotated_tagged = mixed;
    let metadata = &mut functions(&mut annotated_tagged)[0]["metadata"];
    metadata["declared_param_decls"][1]["declared_type_name"] = json!("String");
    metadata["canonical_transport_v1"]["declared_params"][1]["declared_type_name"] = json!("String");
    assert!(refused(&annotated_tagged).contains("/entry-contract]"));

    // Both exact entries need their classified signature and existing lane.
    for (reason, declared, formal, lanes) in [
        ("entry-contract", json!("i64"), "i64", Value::Null),
        ("carrier-arity", json!("i64"), "i64", json!([lane])),
        ("entry-contract", json!("i64"), "i64", json!([lane, "borrowed_tagged_value"])),
        ("entry-contract", json!("i64"), "i64", json!([lane, "u64_bits_on_i64"])),
        ("entry-contract", json!("i64"), "unknown", json!([lane, lane])),
        ("entry-contract", json!("i32"), "i64", json!([lane, lane])),
        ("entry-contract", json!("usize"), "i64", json!([lane, "borrowed_tagged_value"])),
        ("entry-contract", json!("usize"), "i64", json!([lane, "u64_bits_on_i64"])),
    ] {
        let error = refused(&birth_writing_a_formal(declared.clone(), formal, lanes.clone()));
        assert!(error.contains(&format!("/{reason}]")), "{declared} {formal} {lanes}: {error}");
    }
    // Both copies of the declarations shortened together still miss a formal.
    let mut short = birth_writing_a_formal(json!("i64"), "i64", json!([lane, lane]));
    let only_receiver = json!([{"name": "me", "declared_type_name": null, "implicit_receiver": true}]);
    functions(&mut short)[0]["metadata"]["declared_param_decls"] = only_receiver.clone();
    functions(&mut short)[0]["metadata"]["canonical_transport_v1"]["declared_params"] = only_receiver;
    let error = refused(&short);
    assert!(error.contains("/declared-parameters]"), "{error}");
}

/// The exit contract of an explicit `i64` return is rebuilt from the saved
/// `declared_return_type_name` by the writer's one rule; every Normal exit
/// must give back a proven i64. Only v3 has the key.
#[test]
fn v3_exit_contract_is_restored_from_the_declared_i64_return() {
    let declared = |value: Value| {
        let mut document = document();
        functions(&mut document)[3]["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = value;
        document
    };
    let main = decoded(&declared(json!("i64")), "main");
    assert_eq!(main.metadata.declared_return_type_name.as_deref(), Some("i64"));
    let contract = main.metadata.return_exit_contract.unwrap();
    assert_eq!((contract.declared_type_name.as_str(), contract.runtime_check_required, contract.proof_elision_allowed),
        ("i64", true, false));
    // No annotation, no key, no contract.
    assert!(decoded(&document(), "main").metadata.return_exit_contract.is_none());
    let mut cases: Vec<(&str, Value)> = vec![
        ("exit-contract", declared(json!("usize"))),
        ("exit-contract", declared(Value::Null)),
        ("exit-contract", declared(json!(""))),
    ];
    let mut mismatched = declared(json!("i64"));
    functions(&mut mismatched)[3]["metadata"]["canonical_transport_v1"]["signature"]["return_type"] = json!("unknown");
    cases.push(("exit-contract", mismatched));
    let mut valueless = declared(json!("i64"));
    functions(&mut valueless)[3]["blocks"][0]["instructions"][1]["value"] = Value::Null;
    cases.push(("exit-value", valueless));
    for (reason, document) in cases {
        let error = refused(&document);
        assert!(error.contains(&format!("/{reason}]")), "{reason}: {error}");
    }
    check_i64_exit_dependencies();
    check_modulo_operands();
    // v1 and v2 keep their closed contract keys.
    let mut v1 = super::tests::emit(&super::tests::fixture());
    v1["functions"][0]["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = json!("i64");
    let mut v2 = super::array_seed_tests::seed();
    v2["functions"][0]["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = json!("i64");
    for document in [v1, v2] {
        assert_eq!(document["canonical_transport_v1"]["version"].as_u64().map(|v| v < 3), Some(true));
        let error = validate_canonical_document_transport_v1(&document).unwrap_err();
        assert!(error.contains("/missing-or-unknown-field]"), "{error}");
    }
}

fn check_modulo_operands() {
    let integer = |dst, value| json!({"op": "const", "dst": dst, "value": {"type": "i64", "value": value}});
    let modulo = json!({"op": "binop", "operation": "%", "dst": 3, "lhs": 0, "rhs": 2});
    let mut root = function("main", json!([]), "i64", json!([]),
        json!([{"id": 0, "instructions": [
            integer(0, -7), integer(1, 3), {"op": "copy", "dst": 2, "src": 1},
            modulo, {"op": "ret", "value": 3}
        ]}]),
        json!([{"block": 0, "instructions": vec![span(); 4], "terminator": span(),
            "return_env": null, "return_env_layout": null}]), json!({}), 4);
    root["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = json!("i64");
    let document = bare_document(root);
    assert_eq!(parse_canonical_document_transport_v1(&document.to_string()).unwrap(), document);
    assert!(matches!(decode_string_seed(&document), Err(error) if error.contains("/seed-version]")));
    assert!(matches!(admit_content(&document), Err(error) if error.contains("/string-program-profile]")));

    for (index, replacement) in [
        (1, integer(1, 0)),
        (1, integer(1, -3)),
        (2, json!({"op": "binop", "operation": "+", "dst": 2, "lhs": 1, "rhs": 1})),
    ] {
        let mut invalid = document.clone();
        // An unused remainder still needs proof.
        invalid["functions"][0]["blocks"][0]["instructions"][4]["value"] = json!(0);
        invalid["functions"][0]["blocks"][0]["instructions"][index] = replacement;
        let error = refused(&invalid);
        assert!(error.contains("/binary-outside-profile]"), "{error}");
    }
    let mut v1 = document;
    let contract = v1["functions"][0]["metadata"]["canonical_transport_v1"].as_object_mut().unwrap();
    contract.remove("declared_return_type_name");
    let module = v1["canonical_transport_v1"].as_object_mut().unwrap();
    module.insert("version".into(), json!(1));
    module.remove("object_definitions");
    assert!(refused(&v1).contains("/binary-outside-profile]"));
}

fn check_i64_exit_dependencies() {
    let int = |dst| json!({"op": "const", "dst": dst, "value": {"type": "i64", "value": 7}});
    let flag = json!({"op": "const", "dst": 1, "value": {"type": "i1", "value": true}});
    let jump = |target| json!({"op": "jump", "target": target, "edge_args": null});
    let branch = |then, otherwise| json!({"op": "branch", "cond": 1, "then": then, "else": otherwise,
        "then_edge_args": null, "else_edge_args": null});
    let phi = |dst, incoming: Value| json!({"op": "phi", "dst": dst, "incoming": incoming, "type_hint": "i64"});
    let ret = |value| json!({"op": "ret", "value": value});
    let blocks = |rows: &[Vec<Value>]| {
        let body = rows.iter().enumerate()
            .map(|(id, instructions)| json!({"id": id, "instructions": instructions}))
            .collect::<Vec<_>>();
        let spans = rows.iter().enumerate().map(|(id, instructions)| json!({"block": id,
            "instructions": vec![span(); instructions.len() - 1], "terminator": span(),
            "return_env": null, "return_env_layout": null})).collect::<Vec<_>>();
        let mut main = function("main", json!([]), "i64", json!([]), json!(body), json!(spans), json!({}), 6);
        main["metadata"]["canonical_transport_v1"]["declared_return_type_name"] = json!("i64");
        let mut document = document();
        functions(&mut document)[3] = main;
        document
    };
    let check = |label, good: &[Vec<Value>], bad: &[Vec<Value>]| {
        assert!(decoded(&blocks(good), "main").metadata.return_exit_contract.is_some(), "{label}");
        let error = refused(&blocks(bad));
        assert!(error.contains("/exit-value]"), "{label}: {error}");
    };
    let diamond = vec![
        vec![int(0), flag.clone(), branch(1, 2)],
        vec![int(2), jump(3)],
        vec![int(3), jump(3)],
        vec![phi(4, json!([[2, 1], [3, 2]])), ret(4)],
    ];
    let mut non_integer_arm = diamond.clone();
    non_integer_arm[3][0]["incoming"][1][0] = json!(1);
    check("diamond", &diamond, &non_integer_arm);

    let mut product = diamond;
    product[3].insert(1, json!({"op": "binop", "operation": "*", "dst": 5, "lhs": 4, "rhs": 0}));
    product[3][2] = ret(5);
    let mut non_integer_product = product.clone();
    non_integer_product[3][1]["rhs"] = json!(1);
    check("multiply after PHI", &product, &non_integer_product);

    let mut recurrence = vec![
        vec![int(0), flag, jump(1)],
        vec![phi(2, json!([[0, 0], [3, 2]])), branch(2, 3)],
        vec![json!({"op": "binop", "operation": "+", "dst": 3, "lhs": 2, "rhs": 0}), jump(1)],
        vec![ret(2)],
    ];
    let mut bad_update = recurrence.clone();
    bad_update[2][0]["rhs"] = json!(1);
    check("loop back edge", &recurrence, &bad_update);
    bad_update[2][0]["lhs"] = json!(3);
    bad_update[2][0]["rhs"] = json!(0);
    check("arithmetic cycle without PHI", &recurrence, &bad_update);

    // First entry to the function does not supply an incoming PHI operand.
    let good = recurrence.clone();
    recurrence[0].insert(0, phi(4, json!([[3, 2]])));
    recurrence[2][1] = jump(0);
    recurrence[1][0]["incoming"] = json!([[4, 0]]);
    check("missing initial value at entry", &good, &recurrence);
}
