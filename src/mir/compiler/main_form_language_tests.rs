//! What `main` does with the forms a program can write: typed Array locals,
//! rebinding, block expressions, scope blocks, and the forms it refuses.
//!
//! A `..._is_not_built_yet` test records today's refusal of a language form. It
//! is not the specification: replace it when the form is built.

use crate::mir::instruction::{InvokeOperation, StringInvokeOperand, StringInvokeOperation};
use crate::mir::test_support::callable_source_request;
use crate::mir::{
    ConstValue, MirCompileResult, MirCompiler, MirFunction, MirInstruction, MirModule,
    NormalCompileRequestV1, ValueId,
};
use crate::parser::NyashParser;

fn compile_file(source: &str) -> Result<MirCompileResult, String> {
    MirCompiler::with_options(false)
        .compile_normal(callable_source_request(source, "main-form.hako"))
}

fn compile_main(declarations: &str, body: &str) -> Result<MirCompileResult, String> {
    compile_file(&format!(
        "{declarations}\nstatic box Main {{\n main() {{\n{body}\n return 0\n }}\n }}"
    ))
}

fn module_of(body: &str) -> MirModule {
    let compiled = compile_main("", body).unwrap_or_else(|error| panic!("{body}: {error}"));
    assert!(compiled.verification_result.is_ok(), "{body}");
    compiled.module
}

fn refusal(declarations: &str, body: &str) -> String {
    match compile_main(declarations, body) {
        Ok(_) => panic!("must be refused: {body}"),
        Err(error) => error,
    }
}

fn instructions(function: &MirFunction) -> impl Iterator<Item = &MirInstruction> {
    function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
}

/// The element spec of every typed-Array contract row of `main`, one entry per
/// local slot.
fn typed_local_specs(module: &MirModule) -> Vec<String> {
    let mut slots = std::collections::BTreeMap::new();
    for row in &module.functions["main"].metadata.typed_array_element_contracts {
        assert!(row.runtime_check_required, "{}", row.contract_id);
        assert!(!row.proof_elision_allowed, "{}", row.contract_id);
        slots.insert(
            format!("{:?}", row.source_identity),
            row.element_spec.element.source_name().to_owned(),
        );
    }
    slots.into_values().collect()
}

#[test]
fn each_numeric_array_local_carries_its_element_contract() {
    for spec in ["i8", "i16", "i32", "i64", "u8", "u16", "u32"] {
        let module = module_of(&format!("local a: Array<{spec}> = [10, 20]"));
        assert_eq!(typed_local_specs(&module), [spec], "{spec}");
    }
}

#[test]
fn a_main_without_typed_array_locals_has_no_element_contract() {
    for body in ["local n = 30\nprint(n)", "local x = []", "30"] {
        let module = module_of(body);
        assert!(typed_local_specs(&module).is_empty(), "{body}");
    }
}

#[test]
fn aliases_keep_the_contract_of_each_later_typed_local() {
    let module = module_of(
        "local n = 30\nlocal a: Array<i64> = []\nlocal alias = a\nlocal b: Array<u8> = [10]\n\
         local alias2 = alias\nlocal c: Array<i64> = [20]",
    );
    let mut specs = typed_local_specs(&module);
    specs.sort();
    assert_eq!(specs, ["i64", "i64", "u8"]);
}

/// Nothing proves these elements statically, so the write stays checked.
#[test]
fn an_unproven_element_keeps_the_runtime_checked_contract() {
    for (spec, element) in [
        ("u8", "true"),
        ("u8", "1.5"),
        ("u8", "256"),
        ("i64", "[10]"),
        ("i64", "\"x\""),
        ("i64", "null"),
    ] {
        let module = module_of(&format!("local a: Array<{spec}> = [{element}]"));
        assert_eq!(typed_local_specs(&module), [spec], "{element}");
    }
}

#[test]
fn a_typed_array_local_after_other_homes_keeps_its_contract_or_is_refused() {
    for body in [
        "local s = \"x\"\nlocal a: Array<i64> = []",
        "local x = []\nlocal a: Array<i64> = []",
        "local a: Array<i64> = []\na = []\nlocal b: Array<i64> = []",
        "local n = 1\nn += 1\nlocal b: Array<i64> = []",
        "local a: Array<i64> = [[10]]\nlocal b: Array<i64> = []",
    ] {
        match compile_main("", body) {
            Ok(compiled) => {
                assert!(!typed_local_specs(&compiled.module).is_empty(), "{body}")
            }
            Err(error) => assert!(error.contains("PrefixNotCovered"), "{body}: {error}"),
        }
    }
}

#[test]
fn a_missing_or_drifted_element_contract_row_is_refused() {
    let module = module_of("local a: Array<i64> = []");
    crate::mir::semantic_refresh::validate_published_contracts(&module).expect("built module");

    let mut missing = module.clone();
    let main = missing.functions.get_mut("main").expect("main");
    main.metadata.typed_array_element_contracts.clear();
    let error = crate::mir::semantic_refresh::validate_published_contracts(&missing)
        .expect_err("missing row");
    assert!(error.contains("typed_array_contract_stale_carrier"), "{error}");

    let mut drifted = module.clone();
    let main = drifted.functions.get_mut("main").expect("main");
    let other = module_of("local a: Array<u8> = []").functions["main"]
        .metadata
        .typed_array_element_contracts[0]
        .element_spec;
    main.metadata.typed_array_element_contracts[0].element_spec = other;
    let error = crate::mir::semantic_refresh::validate_published_contracts(&drifted)
        .expect_err("drifted row");
    assert!(error.contains("typed_array_contract_stale_carrier"), "{error}");
}

/// The integer a value is, followed back through copies.
fn integer_of(function: &MirFunction, mut value: ValueId) -> Option<i64> {
    loop {
        let defining = instructions(function).find(|row| row.dst_value() == Some(value))?;
        match defining {
            MirInstruction::Copy { src, .. } => value = *src,
            MirInstruction::Const {
                value: ConstValue::Integer(number),
                ..
            } => return Some(*number),
            _ => return None,
        }
    }
}

/// The operator law speaks whether or not a value is used or `main` returns.
#[test]
fn a_float_operand_type_error_is_refused_without_a_use() {
    let compile = |member: &str, body: &str| {
        compile_file(&format!("static box Main {{\n{member}\n main() {{\n{body}\n }}\n }}"))
    };
    for (expression, tag) in [
        ("1.5 - \"a\"", "operator/operand-domain-unsupported"),
        ("1.5 & 1", "operator/operand-domain-unsupported"),
        ("~1.5", "operator/operand-domain-unsupported"),
        ("1.5 < \"a\"", "comparison/operand-domain-unsupported"),
        ("(1.5 * 2) + true", "addition/operand-domain-unsupported"),
    ] {
        let local = format!("local v = {expression}");
        for error in [
            compile("", &local),
            compile(&format!(" uncalled() {{ {local}\n return 0 }}"), "print(1)"),
        ] {
            let error = error.expect_err(expression);
            assert!(error.contains(tag), "{expression}: {error}");
        }
    }
    for expression in ["~1", "1.5 + 1", "1 < 1.5", "1.5 == \"a\""] {
        compile("", &format!("local v = {expression}")).unwrap_or_else(|error| panic!("{expression}: {error}"));
    }
}

#[test]
fn a_rebound_local_reads_its_new_value() {
    let module = module_of("local x = 1\nx = 2\nprint(x)");
    let main = &module.functions["main"];
    let printed: Vec<_> = instructions(main)
        .filter_map(|row| match row {
            MirInstruction::Invoke {
                operation:
                    InvokeOperation::String(StringInvokeOperation::Print {
                        value: StringInvokeOperand::NormalInteger(value),
                    }),
                ..
            } => Some(integer_of(main, *value)),
            _ => None,
        })
        .collect();
    assert_eq!(printed, [Some(2)]);
}

/// Not built yet: grouped assignment is a language form.
#[test]
fn grouped_assignment_is_not_built_yet() {
    let error = refusal("", "local x = 1\n(x = 2)\nprint(x)");
    assert!(error.contains("GroupedAssignmentTarget"), "{error}");
}

#[test]
fn empty_block_expr_returns_its_tail_once() {
    let compiled = compile_file(
        "static box Fixture { empty_block() { return { 7 } } }\n static box Main { main() { return 0 } }",
    )
    .expect("block expression compiles");
    assert!(compiled.verification_result.is_ok());
    let function = &compiled.module.functions["Fixture.empty_block/0"];
    let count = instructions(function)
        .filter(|row| {
            matches!(
                row,
                MirInstruction::Const {
                    value: ConstValue::Integer(7),
                    ..
                }
            )
        })
        .count();
    assert_eq!(count, 1);
}

#[test]
fn an_enum_declaration_stands_beside_main() {
    let compiled = compile_main("enum Choice { No, Yes }", "").expect("enum beside main");
    assert!(compiled.verification_result.is_ok());
}

/// Not built yet: enum construction is a language form.
#[test]
fn enum_construction_is_not_built_yet() {
    let error = refusal("enum Flag { On(i64) }", "Flag::On(7)");
    assert!(error.contains("FromCall"), "{error}");
}

/// Not built yet: `match` over an enum is a language form.
#[test]
fn enum_match_is_not_built_yet() {
    let error = refusal(
        "enum Flag { On(i64)\nOff }",
        "local value = Flag::On(1)\nmatch value { On(value) => value\nOff => null }",
    );
    assert!(error.contains("EnumMatchExpr"), "{error}");
}

#[test]
fn a_qualified_call_on_a_name_without_an_enum_is_a_plain_call() {
    let compiled = compile_main("", "NotAnEnum::build()").expect("unconfirmed qualified call");
    assert!(instructions(&compiled.module.functions["main"])
        .any(|row| matches!(row, MirInstruction::Call(_))));
}

#[test]
fn an_index_write_on_a_local_which_is_not_an_array_or_map_is_refused() {
    for body in [
        "local xs = 1\nxs[0] = 2",
        "local xs = [1]\nxs = 2\nxs[0] = 3",
    ] {
        let error = refusal("", body);
        assert!(
            error.contains("index operator is only supported for Array/Map"),
            "{body}: {error}"
        );
    }
}

/// Not built yet: `match` is a language form.
#[test]
fn match_is_not_built_yet() {
    let error = refusal("", "local x = match 1 { 1 => 2, _ => 3 }\nprint(x)");
    assert!(error.contains("MatchExpr"), "{error}");
}

/// Not built yet: a `match` inside a `match` is a language form.
#[test]
fn nested_match_is_not_built_yet() {
    let error = refusal("", "local x = match match 1 { _ => 2 } { _ => 3 }\nprint(x)");
    assert!(error.contains("MatchExpr"), "{error}");
}

/// Not built yet: `?` is a language form.
#[test]
fn qmark_propagation_is_not_built_yet() {
    let error = refusal("", "(await 42)?");
    assert!(error.contains("QMarkPropagate"), "{error}");
}

/// Not built yet: `?` is a language form; the unknown callee is never reached.
#[test]
fn qmark_on_an_unknown_call_is_not_built_yet() {
    let error = refusal("", "missing()?");
    assert!(error.contains("QMarkPropagate"), "{error}");
}

#[test]
fn a_scope_block_with_control_flow_compiles() {
    let module = module_of("{ if true { } }");
    assert!(instructions(&module.functions["main"])
        .any(|row| matches!(row, MirInstruction::Branch { .. })));
}

/// Not built yet: `nowait` of `me` is a language form.
#[test]
fn nowait_of_me_is_not_built_yet() {
    let error = refusal("", "nowait pending = me");
    assert!(error.contains("ResolverDeferred"), "{error}");
}

#[test]
fn an_enum_declaration_only_file_publishes_no_entry() {
    let compiled =
        compile_file("enum Choice { No, Yes }").expect("a declaration-only enum file is a component");
    assert!(compiled.module.functions.is_empty());
}

/// Compiles a parsed file, which has no parser source to select from.
fn compile_parsed(compiler: &mut MirCompiler, source: &str) -> Result<MirCompileResult, String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let ast = NyashParser::parse_from_string(source).expect("parsed file");
    compiler.compile_normal(
        NormalCompileRequestV1::for_mir_mode(ast, Some("parsed.hako"), Default::default())
            .expect("normal request"),
    )
}

fn refusal_of_parsed(compiler: &mut MirCompiler, source: &str) -> String {
    match compile_parsed(compiler, source) {
        Ok(_) => panic!("must be refused: {source}"),
        Err(error) => error,
    }
}

#[test]
fn a_component_refuses_the_box_shapes_it_cannot_run() {
    for (source, refusal) in [
        (
            "box Page {\n  capacity: usize = 0\n  birth() { return 6 }\n  answer() { return 7 }\n}\nstatic box Helpers { value() { return 8 } }",
            "[freeze:contract][raw-compat/runtime-box-fate-retired/instance]",
        ),
        (
            "box Page<T> { birth() { return 6 } answer() { return 7 } }",
            "[freeze:contract][raw-compat/runtime-box-fate-retired/instance]",
        ),
        (
            "static box Helpers<T> { value() { return 8 } }",
            "[freeze:contract][raw-compat/runtime-box-fate-retired/static]",
        ),
        ("sync box Sync { }", "sync_box_lowering_missing"),
    ] {
        let error = refusal_of_parsed(&mut MirCompiler::with_options(false), source);
        assert!(error.contains(refusal), "{source}: {error}");
    }
}

/// The compiler which refused `source` compiles an ordinary file next.
fn refused_then_reused(source: &str, refusal: &str) {
    let mut compiler = MirCompiler::with_options(false);
    let error = refusal_of_parsed(&mut compiler, source);
    assert!(error.contains(refusal), "{source}: {error}");
    compile_parsed(&mut compiler, "static box Main { main() { return 0 } }")
        .expect("fresh request succeeds");
}

#[test]
fn a_context_scope_is_refused_and_the_compiler_is_reusable() {
    refused_then_reused(
        "static box Main { main() { context ctx = 1 { } } }",
        "context_scope_lowering_missing",
    );
}

#[test]
fn a_task_scope_early_exit_is_refused_and_the_compiler_is_reusable() {
    refused_then_reused(
        "static box Main { main() { co { return 1 } return 0 } }",
        "co/early-exit-unsupported",
    );
}
