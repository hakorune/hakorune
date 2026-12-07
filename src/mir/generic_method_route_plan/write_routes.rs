use crate::mir::core_method_op::{CoreMethodLoweringTier, CoreMethodOp, CoreMethodOpCarrier};
use crate::mir::generic_method_route_facts::{
    classify_key_route, receiver_origin_box_name, GenericMethodReturnShape,
    GenericMethodValueDemand,
};
use crate::mir::value_origin::ValueDefMap;
use crate::mir::{ArrayElementWriteKind, BasicBlockId, Callee, MirFunction, MirInstruction};

use super::{
    generic_array_flow_origin_box_name, method_args_without_redundant_receiver,
    scalar_known_hako_shadow, FieldHandleOriginMap, GenericMethodRoute, GenericMethodRouteDecision,
    GenericMethodRouteEvidence, GenericMethodRouteKind, GenericMethodRouteOperands,
    GenericMethodRouteProof, GenericMethodRouteSite, GenericMethodRouteSurface,
};

pub(super) fn match_generic_push_route(
    function: &MirFunction,
    def_map: &ValueDefMap,
    field_handle_origins: &FieldHandleOriginMap,
    block: BasicBlockId,
    instruction_index: usize,
    inst: &MirInstruction,
) -> Option<GenericMethodRoute> {
    if let MirInstruction::ArrayElementWrite {
        site_id,
        dst,
        kind: ArrayElementWriteKind::LiteralAppend | ArrayElementWriteKind::Push,
        receiver,
        index: None,
        value,
        ..
    } = inst
    {
        let receiver_origin_box = receiver_origin_box_name(function, def_map, *receiver)
            .or_else(|| {
                generic_array_flow_origin_box_name(
                    function,
                    def_map,
                    field_handle_origins,
                    *receiver,
                )
            })
            .unwrap_or_else(|| "ArrayBox".to_string());
        return Some(
            GenericMethodRoute::new(
                GenericMethodRouteSite::new(block, instruction_index),
                GenericMethodRouteSurface::new(receiver_origin_box.clone(), "push", 1),
                GenericMethodRouteEvidence::new(Some(receiver_origin_box), None)
                    .with_value_origin_box(receiver_origin_box_name(function, def_map, *value)),
                GenericMethodRouteOperands::new(*receiver, None, *dst),
                scalar_known_hako_shadow::write_push_hako_route_authority_pilot_decision(),
            )
            .with_array_write_site_id(*site_id),
        );
    }
    None
}

pub(super) fn match_generic_set_route(
    function: &MirFunction,
    def_map: &ValueDefMap,
    field_handle_origins: &FieldHandleOriginMap,
    block: BasicBlockId,
    instruction_index: usize,
    inst: &MirInstruction,
) -> Option<GenericMethodRoute> {
    if let MirInstruction::ArrayElementWrite {
        site_id,
        dst,
        kind: ArrayElementWriteKind::Set,
        receiver,
        index: Some(index),
        value,
        ..
    } = inst
    {
        let receiver_origin_box = receiver_origin_box_name(function, def_map, *receiver)
            .or_else(|| {
                generic_array_flow_origin_box_name(
                    function,
                    def_map,
                    field_handle_origins,
                    *receiver,
                )
            })
            .unwrap_or_else(|| "ArrayBox".to_string());
        return Some(
            GenericMethodRoute::new(
                GenericMethodRouteSite::new(block, instruction_index),
                GenericMethodRouteSurface::new(receiver_origin_box.clone(), "set", 2),
                GenericMethodRouteEvidence::new(
                    Some(receiver_origin_box),
                    Some(classify_key_route(function, def_map, *index)),
                )
                .with_value_origin_box(receiver_origin_box_name(function, def_map, *value)),
                GenericMethodRouteOperands::new(*receiver, Some(*index), *dst),
                GenericMethodRouteDecision::new(
                    GenericMethodRouteKind::ArrayStoreAny,
                    GenericMethodRouteProof::SetSurfacePolicy,
                    Some(CoreMethodOpCarrier::manifest(
                        CoreMethodOp::ArraySet,
                        CoreMethodLoweringTier::ColdFallback,
                    )),
                    None,
                    GenericMethodValueDemand::WriteAny,
                    None,
                ),
            )
            .with_array_write_site_id(*site_id),
        );
    }
    return None;
}

pub(super) fn match_generic_delete_route(
    function: &MirFunction,
    def_map: &ValueDefMap,
    field_handle_origins: &FieldHandleOriginMap,
    block: BasicBlockId,
    instruction_index: usize,
    inst: &MirInstruction,
) -> Option<GenericMethodRoute> {
    return None;
}
