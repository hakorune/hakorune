use super::*;
use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};

#[test]
fn build_mir_json_root_emits_runtime_plan_for_buildbox_emit_program_json_null_opts_callsite() {
    let mut module =
        crate::mir::MirModule::new("json_buildbox_emit_program_json_null_opts_test".to_string());
    let mut caller = make_function("main", true);
    caller
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .unwrap()
        .instructions
        .extend([
            MirInstruction::Const {
                dst: ValueId::new(1),
                value: ConstValue::String("source".to_string()),
            },
            MirInstruction::Const {
                dst: ValueId::new(2),
                value: ConstValue::Void,
            },
            MirInstruction::call(
                Some(ValueId::new(3)),
                Callee::Global(crate::mir::test_global_target(
                    "BuildBox.emit_program_json_v0/2".to_string(),
                )),
                vec![ValueId::new(1), ValueId::new(2)],
                EffectMask::PURE,
            ),
        ]);
    module.add_function(caller);
    refresh_module_global_call_routes(&mut module);

    let root = build_mir_json_root(&module).expect("mir json root");
    let route = &root["functions"][0]["metadata"]["global_call_routes"][0];
    assert_eq!(route["target_exists"], false);
    assert_eq!(
        route["target_symbol"],
        "nyash.stage1.emit_program_json_v0_h"
    );
    assert_eq!(route["tier"], "ColdRuntime");
    assert_eq!(route["emit_kind"], "runtime_call");
    assert_eq!(route["proof"], "typed_global_call_stage1_emit_program_json");
    assert_eq!(route["route_kind"], "stage1.emit_program_json_v0");
    assert_eq!(route["symbol"], "nyash.stage1.emit_program_json_v0_h");
    assert_eq!(route["return_shape"], "string_handle");
    assert_eq!(route["value_demand"], "runtime_i64_or_handle");
    assert_eq!(route["result_origin"], "string");
    assert_eq!(route["definition_owner"], "runtime_helper");
    assert_eq!(
        route["emit_trace_consumer"],
        "mir_call_stage1_emit_program_json_emit"
    );

    let plan = &root["functions"][0]["metadata"]["lowering_plan"][0];
    assert_eq!(plan["source"], "global_call_routes");
    assert_eq!(plan["target_symbol"], "nyash.stage1.emit_program_json_v0_h");
    assert_eq!(plan["tier"], "ColdRuntime");
    assert_eq!(plan["emit_kind"], "runtime_call");
    assert_eq!(plan["proof"], "typed_global_call_stage1_emit_program_json");
    assert_eq!(
        plan["route_proof"],
        "typed_global_call_stage1_emit_program_json"
    );
    assert_eq!(plan["route_kind"], "stage1.emit_program_json_v0");
    assert_eq!(plan["symbol"], "nyash.stage1.emit_program_json_v0_h");
}
