use std::collections::{BTreeMap, BTreeSet};

use super::origin_inference::{build_route_result_box_lookup, user_box_route_receiver_box_name};
use super::target_collection::{method_target_symbol, UserBoxMethodTargetFacts};
use super::{FieldBoxOriginMap, ParamBoxOriginMap, UserBoxMethodRoute, UserBoxMethodRouteSite};
use crate::mir::value_origin::{build_value_def_map, resolve_value_origin, ValueDefMap};
use crate::mir::{Callee, MirFunction, MirInstruction, ValueId};

fn source_method_arg_arity(
    function: &MirFunction,
    def_map: &ValueDefMap,
    receiver: ValueId,
    args: &[ValueId],
) -> usize {
    if args.first().copied() == Some(receiver)
        || args.first().is_some_and(|arg| {
            resolve_value_origin(function, def_map, *arg)
                == resolve_value_origin(function, def_map, receiver)
        })
    {
        args.len().saturating_sub(1)
    } else {
        args.len()
    }
}

pub(super) fn refresh_function_user_box_method_routes_with_context(
    function: &mut MirFunction,
    targets: &BTreeMap<String, UserBoxMethodTargetFacts>,
    typed_plan_type_ids: &BTreeMap<String, u32>,
    param_box_origins: &ParamBoxOriginMap,
    field_box_origins: &FieldBoxOriginMap,
) {
    let mut routes = Vec::new();
    let mut user_box_names = targets
        .values()
        .map(|target| target.box_name.clone())
        .collect::<BTreeSet<_>>();
    user_box_names.extend(typed_plan_type_ids.keys().cloned());
    let def_map = build_value_def_map(function);
    let route_result_lookup = build_route_result_box_lookup(function);
    let block_ids = function.block_ids();

    for block_id in block_ids {
        let Some(block) = function.blocks.get(&block_id) else {
            continue;
        };
        for (instruction_index, instruction) in block.instructions.iter().enumerate() {
            continue;
        }
    }

    function.metadata.user_box_method_routes = routes;
}
