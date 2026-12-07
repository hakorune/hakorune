use std::collections::BTreeMap;

use crate::mir::generic_method_route_facts::{const_string_value, receiver_origin_box_name};
use crate::mir::value_origin::ValueDefMap;
use crate::mir::{BasicBlockId, Callee, MirFunction, MirInstruction, MirType, ValueId};

use super::{
    method_args_without_redundant_receiver, typed_object_value_box_name, FieldHandleOriginMap,
};

pub(super) fn generic_array_flow_origin_box_name(
    function: &MirFunction,
    def_map: &ValueDefMap,
    field_handle_origins: &FieldHandleOriginMap,
    receiver: ValueId,
) -> Option<String> {
    let mut array_values = BTreeMap::<ValueId, &'static str>::new();
    for (index, param) in function.params.iter().enumerate() {
        let Some(ty) = function.signature.params.get(index) else {
            continue;
        };
        if let MirType::Box(box_name) = ty {
            if let Some(origin_box) = collection_origin_box_name(box_name) {
                array_values.insert(*param, origin_box);
            }
        }
    }
    let block_ids = function.block_ids();

    for _ in 0..16 {
        let mut changed = false;
        for block_id in &block_ids {
            let Some(block) = function.blocks.get(block_id) else {
                continue;
            };
            for (instruction_index, inst) in block.instructions.iter().enumerate() {
                match inst {
                    MirInstruction::NewBox {
                        dst,
                        target: crate::mir::ConstructionTarget::Named(box_type),
                        ..
                    } => {
                        let Some(origin_box) = collection_origin_box_name(box_type) else {
                            continue;
                        };
                        if array_values.insert(*dst, origin_box) != Some(origin_box) {
                            changed = true;
                        }
                    }
                    MirInstruction::Copy { dst, src } => {
                        if let Some(origin) = array_values.get(src).copied() {
                            if array_values.insert(*dst, origin) != Some(origin) {
                                changed = true;
                            }
                        }
                    }
                    MirInstruction::FieldGet {
                        dst, base, field, ..
                    } => {
                        let Some(box_name) = typed_object_value_box_name(function, def_map, *base)
                        else {
                            continue;
                        };
                        let Some(origin_box) = field_handle_origins
                            .get(&(box_name, field.clone()))
                            .and_then(|origin| collection_origin_box_name(origin))
                        else {
                            continue;
                        };
                        if array_values.insert(*dst, origin_box) != Some(origin_box) {
                            changed = true;
                        }
                    }
                    MirInstruction::Phi { dst, inputs, .. } if !inputs.is_empty() => {
                        let mut origin = None;
                        let mut all_same = true;
                        for (_, value) in inputs {
                            let Some(input_origin) = array_values.get(value).copied() else {
                                all_same = false;
                                break;
                            };
                            if let Some(existing) = origin {
                                if existing != input_origin {
                                    all_same = false;
                                    break;
                                }
                            } else {
                                origin = Some(input_origin);
                            }
                        }
                        if all_same {
                            if let Some(origin) = origin {
                                if array_values.insert(*dst, origin) != Some(origin) {
                                    changed = true;
                                }
                            }
                        }
                    }

                    _ => {}
                }
            }
        }
        if !changed {
            break;
        }
    }

    array_values.get(&receiver).map(|name| (*name).to_string())
}

fn method_call_collection_return_origin_box_name(
    function: &MirFunction,
    block_id: BasicBlockId,
    instruction_index: usize,
) -> Option<&'static str> {
    let route = function
        .metadata
        .user_box_method_routes
        .iter()
        .find(|route| {
            route.block() == block_id && route.instruction_index() == instruction_index
        })?;
    route_collection_return_origin_box_name(
        route.target_result_box_name(),
        route.target_return_type(),
    )
}

fn global_call_collection_return_origin_box_name(
    function: &MirFunction,
    block_id: BasicBlockId,
    instruction_index: usize,
) -> Option<&'static str> {
    let route = function.metadata.global_call_routes.iter().find(|route| {
        route.block() == block_id && route.instruction_index() == instruction_index
    })?;
    route_collection_return_origin_box_name(
        route.target_result_box_name(),
        route.target_return_type(),
    )
}

fn route_collection_return_origin_box_name(
    result_box_name: Option<&str>,
    return_type: Option<String>,
) -> Option<&'static str> {
    result_box_name
        .and_then(collection_origin_box_name)
        .or_else(|| return_type.as_deref().and_then(collection_origin_box_name))
}

fn collection_origin_box_name(box_name: &str) -> Option<&'static str> {
    match box_name {
        "ArrayBox" => Some("ArrayBox"),
        "DirectArrayI64" => Some("DirectArrayI64"),
        "MapBox" => Some("MapBox"),
        _ => None,
    }
}
