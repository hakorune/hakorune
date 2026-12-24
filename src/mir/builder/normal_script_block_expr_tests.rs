use crate::mir::{MirCompiler, NormalCompileRequestV1};

#[test]
fn empty_block_expr_returns_its_tail_once() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = crate::mir::test_support::callable_source(
        "static box Fixture { empty_block() { return { 7 } } }\n static box Main { main() { return 0 } }",
        crate::parser::ParserBuildConfig::default(),
    );
    let result = MirCompiler::with_options(false).compile_normal(
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, std::collections::HashMap::new()),
    )
    .expect("block expression compiles");
    assert!(result.verification_result.is_ok());
    let function = &result.module.functions["Fixture.empty_block/0"];
    let count = function.blocks.values().flat_map(|block| &block.instructions).filter(|instruction| {
        matches!(instruction, crate::mir::MirInstruction::Const { value: crate::mir::ConstValue::Integer(7), .. })
    })
    .count();
    assert_eq!(count, 1);
}
