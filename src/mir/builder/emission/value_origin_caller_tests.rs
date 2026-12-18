//! Origin callers: emission records them once, in `FunctionValueOriginFactsV1`;
//! the mid-emission diagnostic reads them there, and the one finalization
//! merge commits them into the function metadata.

use crate::mir::builder::emit_debug_policy::BuilderEmitDebugPolicySnapshotV1;
use crate::mir::builder::MirBuilder;
use crate::mir::{ConstValue, MirInstruction, MirType};
use crate::ast::LiteralValue;

fn record_callers(builder: &mut MirBuilder) {
    builder.comp_ctx.emit_debug_policy = hakorune_runtime::test_support::with_env_vars(
        &[("HAKO_JOINIR_DEBUG", Some("1"))],
        BuilderEmitDebugPolicySnapshotV1::from_environment,
    );
}

#[test]
fn emission_records_the_caller_once_and_finalization_commits_it() {
    let mut builder = MirBuilder::new();
    hakorune_runtime::test_support::with_env_vars(
        &crate::test_support::METHODIZE_SELECTOR_UNSET,
        || builder.prepare_module_for_test(),
    )
    .expect("module shell");
    record_callers(&mut builder);
    let result = builder
        .build_literal(LiteralValue::Integer(3))
        .expect("Integer literal");
    let recorded = builder
        .value_origin_caller(result)
        .map(str::to_owned)
        .expect("emission records the caller");
    assert!(
        builder
            .function_state
            .current_function
            .as_ref()
            .expect("entry function")
            .metadata
            .value_origin_callers
            .is_empty(),
        "emission writes the caller only to the origin facts"
    );

    let module = builder
        .finalize_module_for_test(result)
        .expect("finalized literal module");
    let function = module.functions.get("main").expect("entry function");
    assert_eq!(
        function.metadata.value_origin_callers.get(&result),
        Some(&recorded),
        "finalization commits the recorded caller once"
    );
}

#[test]
fn mid_emission_diagnostic_reads_the_recorded_caller() {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("origin_probe/0".to_string());
    record_callers(&mut builder);
    let value = builder.alloc_typed(MirType::Integer);
    builder
        .emit_instruction(MirInstruction::Const { dst: value, value: ConstValue::Integer(7) })
        .expect("Const");
    builder
        .emit_instruction(MirInstruction::Return { value: Some(value) })
        .expect("Return");
    let recorded = builder
        .value_origin_caller(value)
        .map(str::to_owned)
        .expect("emission records the caller");
    // Drop the definition, so the typed and used value has none.
    let block = builder.function_state.current_block.expect("block");
    let body = builder
        .function_state
        .current_function
        .as_mut()
        .and_then(|function| function.blocks.get_mut(&block))
        .expect("body");
    let index = body
        .instructions
        .iter()
        .position(|row| matches!(row, MirInstruction::Const { dst, .. } if *dst == value))
        .expect("Const row");
    body.instructions.remove(index);
    if index < body.instruction_spans.len() {
        body.instruction_spans.remove(index);
    }

    let error = hakorune_runtime::test_support::with_env_vars(
        &[("HAKO_JOINIR_STRICT", Some("1")), ("HAKO_JOINIR_PLANNER_REQUIRED", Some("1"))],
        || super::value_lifecycle::verify_typed_values_are_defined(&mut builder, "origin_probe"),
    )
    .expect_err("typed value without a definition");
    assert!(error.contains("[freeze:contract][value_lifecycle/typed_without_def]"), "{error}");
    assert!(error.contains(&format!("value_caller={recorded} ")), "{error}");
}
