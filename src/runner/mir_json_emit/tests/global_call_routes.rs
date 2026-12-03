use super::super::build_mir_json_root;
use super::make_function;
use crate::mir::global_call_route_plan::test_support::{target_facts, Target};
use crate::mir::global_call_route_plan::{
    refresh_function_global_call_routes, refresh_module_global_call_routes, GlobalCallRoute,
    GlobalCallRouteSite, GlobalCallTargetFacts,
};
use crate::mir::{
    BasicBlock, BasicBlockId, BinaryOp, Callee, CompareOp, ConstValue, EffectMask,
    FunctionSignature, MirFunction, MirInstruction, MirModule, MirType, ValueId,
};

mod blockers;
mod core;
mod generic_i64;
mod mir_schema_map_constructor;
mod parser_program_json;
mod pattern_util_local_value_probe;
mod static_string_array;
mod tail;
mod void_logging;
mod void_sentinel;

fn module_with_global_call_fixture(
    module_name: &str,
    symbol: &str,
    arity: usize,
    return_type: MirType,
    target: Target<'_>,
) -> MirModule {
    let mut caller = make_function("main", true);
    caller
        .metadata
        .global_call_routes
        .push(GlobalCallRoute::new(
            GlobalCallRouteSite::new(BasicBlockId::new(0), 0),
            symbol,
            arity,
            Some(ValueId::new(7)),
            target_facts(symbol, arity, return_type, target),
        ));
    let mut module = MirModule::new(module_name.to_string());
    module.add_function(caller);
    module
}
