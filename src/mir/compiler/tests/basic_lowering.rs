//! Test-only basic and legacy lowering.

use super::*;

#[test]
fn test_mir_dump() {
    let mut compiler = MirCompiler::new();

    let ast = main_program("print(42)");

    let result = compiler.compile(ast).unwrap();
    let mir_dump = crate::mir::printer::MirPrinter::new().print_module(&result.module);

    assert!(!mir_dump.is_empty(), "MIR dump should not be empty");
    assert!(
        mir_dump.contains("define"),
        "MIR dump should contain function definition"
    );
}

fn assert_print_lowers_typeop(body: &str, expectation: &str) {
    let ast = main_program(body);

    let mut compiler = MirCompiler::new();
    let result = compiler.compile(ast).expect("compile should succeed");

    // Ensure TypeOp exists in the resulting MIR
    let has_typeop = result.module.functions.values().any(|f| {
        f.blocks.values().any(|b| {
            b.all_spanned_instructions()
                .any(|sp| matches!(sp.inst, MirInstruction::TypeOp { .. }))
        })
    });
    assert!(has_typeop, "{expectation}");
}

#[test]
fn test_lowering_is_type_function_call_in_print() {
    assert_print_lowers_typeop(
        r#"print(isType(42, "Integer"))"#,
        "Expected TypeOp lowering for print(isType(...))",
    );
}

#[test]
fn test_lowering_is_method_call_in_print() {
    assert_print_lowers_typeop(
        r#"print(42.is("Integer"))"#,
        "Expected TypeOp lowering for print(obj.is(...))",
    );
}

fn mixed_static_call_arguments() -> impl Iterator<Item = String> {
    [("7", "7 + 1"), ("7 + 1", "7")].into_iter().map(|(first, second)| {
        format!(
            "static box Layout {{ pick(p) {{ return 0 }} }} \
             static box Main {{ main() {{ local a = Layout.pick({first}) \
             local b = Layout.pick({second}) return 0 }} }}"
        )
    })
}

#[test]
fn compile_static_call_cohort_with_literal_and_computed_arguments() {
    for source in mixed_static_call_arguments() {
        verify_callable_source(&source, "mixed-static-input-cohort.hako");
    }
}

#[test]
#[ignore = "requires C FFI, LLVM and the runtime archives in target/release"]
fn mixed_static_call_arguments_exe_exit_zero() {
    let directory = tempfile::tempdir().expect("EXE test directory");
    for (index, source) in mixed_static_call_arguments().enumerate() {
        let path = directory.path().join(format!("mixed-static-input-{index}"));
        let output = run_callable_source_exe(
            &source,
            "mixed-static-input-cohort.hako",
            &path,
            NATIVE_RUNTIME_FIXTURE_DIR,
        );
        assert_eq!(output.status.code(), Some(0), "{source}: {output:?}");
    }
}
