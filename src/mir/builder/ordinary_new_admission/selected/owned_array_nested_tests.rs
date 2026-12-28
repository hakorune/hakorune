//! Arrays inside arrays: on every path of the lowered function, including each
//! allocation and write Fault, every Array gets exactly one End. A share ends
//! by its own release, or moves into a holder slot whose End owns it.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::mir::instruction::{
    CountedBoxInvokeOperation as Counted, InvokeOperation, OwnedArrayInvokeOperation as Array,
};
use crate::mir::{
    BasicBlockId, MirCompileResult, MirCompiler, MirFunction, MirInstruction as I,
    NormalCompileRequestV1, ValueId,
};

fn compile(body: &str) -> Result<MirCompileResult, String> {
    compile_with(false, body)
}

fn compile_with(optimize: bool, body: &str) -> Result<MirCompileResult, String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        &format!("static box Main {{ main() {{ {body} }} }}"),
        Default::default(),
    );
    MirCompiler::with_options(optimize)
        .compile_normal(NormalCompileRequestV1::for_mir_mode_callable_source(
            source, Some("nested.hako"), HashMap::new()))
        .map_err(|issue| format!("{issue:?}"))
}

#[derive(Default)]
struct Seen {
    allocations: usize,
    moves: usize,
}

/// Walk every path from the entry, holding the set of unmoved shares.
fn walk(function: &MirFunction) -> Result<Seen, String> {
    let mut seen = Seen::default();
    let copies: BTreeMap<ValueId, ValueId> = function.blocks.values()
        .flat_map(|block| &block.instructions)
        .filter_map(|row| match row { I::Copy { dst, src } => Some((*dst, *src)), _ => None })
        .collect();
    let root = |mut value: ValueId| { while let Some(next) = copies.get(&value) { value = *next; } value };
    let arrays: BTreeSet<BasicBlockId> = function.blocks.iter().filter_map(|(id, block)| matches!(
        block.terminator, Some(I::Invoke { operation: InvokeOperation::IntrinsicArrayNew { .. }, .. })
    ).then_some(*id)).collect();
    seen.allocations = arrays.len();
    let mut pending = vec![(function.entry_block, BTreeSet::<ValueId>::new())];
    let mut visited = BTreeSet::new();
    while let Some((id, mut live)) = pending.pop() {
        if !visited.insert((id, live.clone())) { continue; }
        let block = &function.blocks[&id];
        for row in &block.instructions {
            if let I::InvokeNormalResult { invoke_block, dst } = row {
                if arrays.contains(invoke_block) { live.insert(*dst); }
            }
        }
        match block.terminator.as_ref().ok_or("no terminator")? {
            I::Invoke { operation, normal_landing, fault_landing, .. } => {
                let (mut normal, mut fault) = (live.clone(), live.clone());
                match operation {
                    InvokeOperation::CountedBox(Counted::Release { value, .. }) => {
                        // A release consumes its share on both edges.
                        let value = root(*value);
                        if !live.contains(&value) { return Err(format!("double End of {value:?}")); }
                        normal.remove(&value);
                        fault.remove(&value);
                    }
                    InvokeOperation::OwnedArray(Array::Append { array, candidate, .. }) => {
                        // Only Normal moves the child into its holder.
                        let (array, child) = (root(*array), root(*candidate));
                        if array == child || !live.contains(&array) || !normal.remove(&child) {
                            return Err(format!("moved a share which is not held: {child:?}"));
                        }
                        seen.moves += 1;
                    }
                    _ => {}
                }
                pending.push((*normal_landing, normal));
                pending.push((*fault_landing, fault));
            }
            I::Jump { target, .. } => pending.push((*target, live)),
            I::Branch { then_bb, else_bb, .. } => {
                pending.push((*then_bb, live.clone()));
                pending.push((*else_bb, live));
            }
            I::Return { .. } | I::ReturnFault { .. } => {
                if !live.is_empty() { return Err(format!("leak at {id:?}: {live:?}")); }
            }
            other => return Err(format!("unexpected terminator {other:?}")),
        }
    }
    Ok(seen)
}

fn main_function(result: &MirCompileResult) -> &MirFunction {
    result.module.functions.values().find(|function| function.signature.name == "main").expect("main")
}

#[test]
fn every_child_array_gets_exactly_one_end_on_every_path() {
    for (body, allocations, children) in [
        ("local a = [[1]]", 2, 1),
        ("local a = [[1], [2]] print(a.length())", 3, 2),
        ("local a = [[]]", 2, 1),
        (r#"local a = [[["x", "y"], [true]], [[1.5], [null]]]"#, 7, 6),
        ("local a = [] a.push([2]) a.push([[3]])", 4, 3),
        ("local a = [[1]] a.push([2]) a.get(0) print(a.length())", 3, 2),
        ("local a = [[1]] local b = [[2]] b.push([[3]]) print(a.length() + b.length())", 6, 4),
        (r#"local m = [1] local a = [["s"]] a.push([]) m.push(2)"#, 4, 2),
    ] {
        let result = compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
        let seen = walk(main_function(&result)).unwrap_or_else(|issue| panic!("{body}: {issue}"));
        assert_eq!(seen.allocations, allocations, "{body}");
        assert!(seen.moves >= children, "{body}: {} moves", seen.moves);
    }
}

#[test]
fn the_walk_sees_a_missing_and_a_repeated_child_end() {
    let result = compile("local a = [[1]]").expect("nested literal");
    let function = main_function(&result);
    let release = *function.blocks.iter().find(|(_, block)| matches!(block.terminator,
        Some(I::Invoke { operation: InvokeOperation::CountedBox(Counted::Release { .. }), .. })
    )).expect("release").0;
    let mut missing = function.clone();
    let Some(I::Invoke { normal_landing, .. }) = missing.blocks[&release].terminator.clone() else { unreachable!() };
    missing.blocks.get_mut(&release).unwrap().terminator =
        Some(I::Jump { target: normal_landing, edge_args: None });
    assert!(walk(&missing).err().is_some_and(|issue| issue.starts_with("leak")));
    let mut repeated = function.clone();
    let mut again = repeated.blocks[&release].terminator.clone().unwrap();
    let Some(I::Invoke { normal_landing, .. }) = repeated.blocks[&release].terminator.clone() else { unreachable!() };
    if let I::Invoke { normal_landing: next, .. } = &mut again { *next = normal_landing; }
    repeated.blocks.get_mut(&normal_landing).unwrap().terminator = Some(again);
    assert!(walk(&repeated).err().is_some_and(|issue| issue.starts_with("double End")));
}

/// The text of every LiteralAppend of a static Text in `main`.
fn appended_static_texts(result: &MirCompileResult) -> Vec<String> {
    use crate::mir::instruction::{ArrayElementWriteValueV1 as Value, StringInvokeOperand as Operand};
    let function = main_function(result);
    let mut blocks: Vec<_> = function.blocks.keys().copied().collect();
    blocks.sort();
    blocks.iter().filter_map(|id| match function.blocks[id].terminator.as_ref() {
        Some(I::Invoke { operation: InvokeOperation::ArrayElementWrite {
            value: Value::Text(Operand::StaticText { utf8 }), ..
        }, .. }) => Some(utf8.to_string()),
        _ => None,
    }).collect()
}

#[test]
fn an_element_whose_only_definition_is_one_string_constant_is_that_text() {
    for (body, texts) in [
        ("local a = \"x\" local q = [a] a = \"y\" print(q.get(0))", vec!["x"]),
        ("local a = \"x\" a = \"y\" local q = [a] print(q.get(0))", vec!["y"]),
        ("local a = \"x\" local b = a local q = [b, a, \"z\"] print(q.get(0))", vec!["x", "x", "z"]),
    ] {
        let result = compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
        assert_eq!(appended_static_texts(&result), texts, "{body}");
    }
    // A stored null or Float is read as it is.
    for body in ["local a = 1.5 local q = [a] print(q.get(0))", "local a = null local q = [1, a] return 0"] {
        compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
    }
    // Two definitions reach the read after the arm, so it is no constant: the
    // element is the Local's Text of that moment.
    let body = "local a = \"x\" local c = 1 if c == 1 { a = \"y\" } local q = [a] print(q.get(0))";
    let result = compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
    assert!(appended_static_texts(&result).is_empty());
}

/// The bits of every Float constant a LiteralAppend of `main` writes.
fn appended_floats(result: &MirCompileResult) -> Vec<u64> {
    use crate::mir::instruction::ArrayElementWriteValueV1 as Value;
    let function = main_function(result);
    let constants: std::collections::BTreeMap<_, _> = function.blocks.values()
        .flat_map(|block| block.instructions.iter())
        .filter_map(|instruction| match instruction {
            I::Const { dst, value: crate::mir::ConstValue::Float(value) } => Some((*dst, value.to_bits())),
            _ => None,
        })
        .collect();
    let mut blocks: Vec<_> = function.blocks.keys().copied().collect();
    blocks.sort();
    blocks.iter().filter_map(|id| match function.blocks[id].terminator.as_ref() {
        Some(I::Invoke { operation: InvokeOperation::ArrayElementWrite {
            value: Value::F64(value), ..
        }, .. }) => constants.get(value).copied(),
        _ => None,
    }).collect()
}

#[test]
fn a_negative_float_literal_element_is_a_float_of_that_value() {
    let result = compile("local q = [-2.25, -0.0] print(q.get(0))").unwrap_or_else(|issue| panic!("{issue}"));
    assert_eq!(appended_floats(&result), [(-2.25f64).to_bits(), (-0.0f64).to_bits()]);
}

#[test]
fn a_computed_element_and_a_stored_null_are_written_as_values() {
    for body in [
        "local a = 7 local q = [a - 1, a / 2, a % 2, a < 2, not (a == 1)] print(q.get(0))",
        "local s = \"x\" local a = 5 local t = \"n\" + a local q = [\"n\" + 5, \"a\" + s, t] print(q.get(0))",
        "local z = null local q = [z] q.push(z) q.set(0, z) q[1] = z print(q.get(0))",
        "local q = [\"n\" + 5 + 1, \"n\" + (\"m\" + 2), (\"n\" + 5) == \"n5\"] print(q.get(0))",
        // What a slot holds is read back as a value of its own kind.
        "local s = \"x\" local q = [\"a\" + s, 1] local t = q.get(0) q.push(t) q.set(1, q.get(0)) print(q.get(2))",
    ] {
        compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
    }
    // Optimization drops the Local's copy of `null` that the evaluation read.
    let body = "local z = null local q = [1] q.push(z) q.set(0, z) q[1] = z print(q.get(0))";
    compile_with(true, body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
}

#[test]
fn array_element_uses_of_a_later_round_are_refused_by_name() {
    for (body, name) in [
        ("local a = [1, [2]]", "mixed-kinds"),
        ("local a = [[1]] a.push(2)", "mixed-kinds"),
        ("local a = [1] a.push([2])", "mixed-kinds"),
        ("local a = [[1]] a.push(a)", "self-append"),
        ("local a = [[1]] local c = a.get(0)", "element-read-unbuilt"),
        ("local a = [[1]] a.get(0).get(0)", "element-read-unbuilt"),
        ("local a = [[1]] a.set(0, [2])", "indexed-write-unbuilt"),
    ] {
        let issue = compile(body).err().unwrap_or_else(|| panic!("accepted: {body}"));
        assert!(issue.contains(&format!("[array-element/{name}]")), "{body}: {issue}");
    }
}

#[test]
fn an_array_index_known_not_to_be_an_integer_is_refused() {
    for body in [
        "local q = [7] q.set(\"0\", 9)",
        "local q = [7] q.set(0.5 + 0.5, 9)",
        "local q = [7] local i = \"0\" q.set(i, 9)",
        "local q = [7] q.insert(true, 9)",
        "local q = [7] q[null] = 9",
        "local q = [7] q[\"0\"] += 3",
        "local q = [7] print(q.get(1.5))",
        "local q = [7] print(q[false])",
        "local q = [7] local i: String = \"0\" q.set(i, 9)",
    ] {
        let issue = compile(body).err().unwrap_or_else(|| panic!("accepted: {body}"));
        assert!(issue.contains("[array-element/index-not-integer]"), "{body}: {issue}");
    }
    // A Dynamic index is checked at run time, not here.
    for body in ["local q = [7] q.set(0, 9)", "local q = [0] q.set(q.get(0), 9)"] {
        compile(body).unwrap_or_else(|issue| panic!("{body}: {issue}"));
    }
}
