/*!
 * MIR-owned route plans for generic method policy.
 *
 * This module owns narrow generic method route-policy decisions so `.inc`
 * codegen can consume pre-decided route tags instead of classifying method
 * surfaces from backend-local strings.
 */

#[cfg(test)]
use super::core_method_op::{CoreMethodLoweringTier, CoreMethodOp, CoreMethodOpCarrier};
#[cfg(test)]
use super::generic_method_route_facts::{
    GenericMethodKeyRoute, GenericMethodPublicationPolicy, GenericMethodReturnShape,
    GenericMethodValueDemand,
};
use super::value_origin::{build_value_def_map, resolve_value_origin, ValueDefMap};
#[cfg(test)]
use super::BasicBlockId;
use super::{Callee, MirFunction, MirInstruction, MirModule, ValueId};
use std::collections::BTreeMap;

mod caller_orientation;
mod flow_origin;
mod generated;
mod mapstore_route_policy_validator;
mod model;
mod origin_inference;
mod scalar_known_hako_shadow;
mod scalar_known_typed_direct_closeout_contract;
mod write_routes;

use flow_origin::generic_array_flow_origin_box_name;
pub use model::GenericMethodRoute;
pub(crate) use model::{
    GenericMethodRouteDecision, GenericMethodRouteEvidence, GenericMethodRouteKind,
    GenericMethodRouteOperands, GenericMethodRouteProof, GenericMethodRouteSite,
    GenericMethodRouteSurface,
};
use origin_inference::{infer_typed_object_field_handle_origins, typed_object_value_box_name};
use write_routes::{match_generic_delete_route, match_generic_push_route, match_generic_set_route};

#[cfg(test)]
pub(crate) mod test_support;

type FieldHandleOriginKey = (String, String);
type FieldHandleOriginMap = BTreeMap<FieldHandleOriginKey, String>;
pub fn refresh_module_generic_method_routes(module: &mut MirModule) {
    let field_handle_origins = infer_typed_object_field_handle_origins(module);
    for function in module.functions.values_mut() {
        refresh_function_generic_method_routes_with_context(function, &field_handle_origins);
    }
}

pub fn refresh_function_generic_method_routes(function: &mut MirFunction) {
    refresh_function_generic_method_routes_with_context(function, &FieldHandleOriginMap::new());
}

fn refresh_function_generic_method_routes_with_context(
    function: &mut MirFunction,
    field_handle_origins: &FieldHandleOriginMap,
) {
    let mut routes = Vec::new();
    let def_map = build_value_def_map(function);
    let block_ids = function.block_ids();

    for block_id in block_ids {
        let Some(block) = function.blocks.get(&block_id) else {
            continue;
        };
        for (instruction_index, inst) in block.instructions.iter().enumerate() {
            let route = match inst {
                MirInstruction::ArrayElementWrite { kind, .. } => match kind {
                    super::ArrayElementWriteKind::LiteralAppend
                    | super::ArrayElementWriteKind::Push => match_generic_push_route(
                        function,
                        &def_map,
                        field_handle_origins,
                        block_id,
                        instruction_index,
                        inst,
                    ),
                    super::ArrayElementWriteKind::Set => match_generic_set_route(
                        function,
                        &def_map,
                        field_handle_origins,
                        block_id,
                        instruction_index,
                        inst,
                    ),
                    super::ArrayElementWriteKind::Insert => None,
                },
                MirInstruction::LegacyCallV0 {
                    callee: Some(Callee::Method { method, .. }),
                    ..
                } => match method.as_str() {
                    "push" => match_generic_push_route(
                        function,
                        &def_map,
                        field_handle_origins,
                        block_id,
                        instruction_index,
                        inst,
                    ),
                    "set" => match_generic_set_route(
                        function,
                        &def_map,
                        field_handle_origins,
                        block_id,
                        instruction_index,
                        inst,
                    ),
                    "delete" => match_generic_delete_route(
                        function,
                        &def_map,
                        field_handle_origins,
                        block_id,
                        instruction_index,
                        inst,
                    ),
                    _ => None,
                },
                _ => None,
            };
            if let Some(route) = route {
                routes.push(route);
            }
        }
    }

    routes.sort_by_key(|route| (route.block().as_u32(), route.instruction_index()));
    function.metadata.generic_method_routes = routes;
}

fn method_args_without_redundant_receiver<'a>(
    function: &MirFunction,
    def_map: &ValueDefMap,
    receiver: ValueId,
    args: &'a [ValueId],
    semantic_arity: usize,
) -> Option<&'a [ValueId]> {
    if args.len() == semantic_arity {
        return Some(args);
    }
    if args.len() != semantic_arity + 1 {
        return None;
    }
    let receiver_origin = resolve_value_origin(function, def_map, receiver);
    let arg_receiver_origin = resolve_value_origin(function, def_map, args[0]);
    (receiver_origin == arg_receiver_origin).then_some(&args[1..])
}

#[cfg(test)]
mod tests;
