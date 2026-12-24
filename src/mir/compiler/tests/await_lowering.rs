//! Test-only await lowering and checkpoint observations.

use super::*;

#[test]
fn test_lowering_await_expression() {
    // Build AST: await 1  (semantic is nonsensical but should emit Await)
    let ast = main_program("await 1");
    let mut compiler = MirCompiler::new();
    let result = compiler.compile(ast).expect("compile should succeed");
    let dump = MirPrinter::new().print_module(&result.module);
    assert!(
        dump.contains("await"),
        "Expected await in MIR dump. Got:\n{}",
        dump
    );
}
