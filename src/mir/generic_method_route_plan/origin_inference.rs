use std::collections::{BTreeMap, BTreeSet};

use crate::mir::value_origin::{build_value_def_map, resolve_value_origin, ValueDefMap};
use crate::mir::{
    BasicBlockId, Callee, ConstValue, MirFunction, MirInstruction, MirModule, MirType, ValueId,
};

use super::{FieldHandleOriginKey, FieldHandleOriginMap};

pub(super) fn infer_typed_object_field_handle_origins(module: &MirModule) -> FieldHandleOriginMap {
    let typed_object_fields = module
        .metadata
        .typed_object_plans
        .iter()
        .flat_map(|plan| {
            plan.fields.iter().map(move |field| {
                (
                    (plan.box_name.clone(), field.name.clone()),
                    field.storage == crate::mir::function::TypedObjectFieldStorage::Handle,
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    let mut origins = module
        .metadata
        .typed_object_plans
        .iter()
        .flat_map(|plan| {
            plan.fields.iter().filter_map(move |field| {
                if field.storage != crate::mir::function::TypedObjectFieldStorage::Handle {
                    return None;
                }
                let origin =
                    declared_collection_handle_origin(field.declared_type_name.as_deref())?;
                Some((
                    (plan.box_name.clone(), field.name.clone()),
                    origin.to_string(),
                ))
            })
        })
        .collect::<BTreeMap<FieldHandleOriginKey, String>>();
    let mut conflicts = BTreeSet::<FieldHandleOriginKey>::new();

    for function in module.functions.values() {
        let def_map = build_value_def_map(function);
        for block in function.blocks.values() {
            for inst in &block.instructions {
                let MirInstruction::FieldSet {
                    base, field, value, ..
                } = inst
                else {
                    continue;
                };
                let Some(box_name) = typed_object_value_box_name(function, &def_map, *base) else {
                    continue;
                };
                let key = (box_name, field.clone());
                if typed_object_fields.get(&key) != Some(&true) {
                    continue;
                }
                let Some(origin_box) = handle_value_origin_box_name(function, &def_map, *value)
                else {
                    continue;
                };
                if conflicts.contains(&key) {
                    continue;
                }
                match origins.get(&key) {
                    Some(existing) if existing != &origin_box => {
                        origins.remove(&key);
                        conflicts.insert(key);
                    }
                    Some(_) => {}
                    None => {
                        origins.insert(key, origin_box);
                    }
                }
            }
        }
    }

    origins
}

fn declared_collection_handle_origin(type_name: Option<&str>) -> Option<&'static str> {
    match type_name? {
        "ArrayBox" => Some("ArrayBox"),
        "DirectArrayI64" => Some("DirectArrayI64"),
        "MapBox" => Some("MapBox"),
        _ => None,
    }
}

pub(super) fn typed_object_value_box_name(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
) -> Option<String> {
    let origin = resolve_value_origin(function, def_map, value);
    if let Some((block_id, instruction_index)) = def_map.get(&origin).copied() {
        let block = function.blocks.get(&block_id)?;
        match block.instructions.get(instruction_index)? {
            MirInstruction::NewBox {
                target: crate::mir::ConstructionTarget::Named(box_type),
                ..
            } => return Some(box_type.clone()),
            MirInstruction::Phi { type_hint, .. } => {
                if let Some(box_name) = type_hint.as_ref().and_then(box_name_from_mir_type) {
                    return Some(box_name.to_string());
                }
            }
            _ => {}
        }
    }
    if let Some(box_name) = function
        .metadata
        .value_types
        .get(&origin)
        .and_then(box_name_from_mir_type)
    {
        return Some(box_name.to_string());
    }
    function
        .params
        .iter()
        .position(|param| *param == origin)
        .and_then(|index| {
            function
                .signature
                .params
                .get(index)
                .and_then(|ty| match ty {
                    MirType::Box(name) => Some(name.clone()),
                    _ => None,
                })
                .or_else(|| {
                    (index == 0)
                        .then(|| method_receiver_box_name(&function.signature.name))
                        .flatten()
                })
        })
}

fn method_receiver_box_name(symbol: &str) -> Option<String> {
    let (owner_and_method, _arity) = symbol.rsplit_once('/')?;
    let (box_name, _method) = owner_and_method.rsplit_once('.')?;
    Some(box_name.to_string())
}

fn box_name_from_mir_type(ty: &MirType) -> Option<&str> {
    match ty {
        MirType::String => Some("StringBox"),
        MirType::Box(name) => Some(name.as_str()),
        _ => None,
    }
}

fn handle_value_origin_box_name(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
) -> Option<String> {
    handle_value_origin_box_name_inner(function, def_map, value, &mut BTreeSet::new())
}

fn handle_value_origin_box_name_inner(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
    visiting: &mut BTreeSet<ValueId>,
) -> Option<String> {
    let origin = resolve_value_origin(function, def_map, value);
    if !visiting.insert(origin) {
        return None;
    }
    let result = (|| {
        if let Some(box_name) = value_box_name(function, value)
            .or_else(|| value_box_name(function, origin))
            .map(str::to_string)
        {
            return Some(box_name);
        }
        if let Some((block_id, instruction_index)) = def_map.get(&origin).copied() {
            let block = function.blocks.get(&block_id)?;
            match block.instructions.get(instruction_index)? {
                MirInstruction::Const {
                    value: ConstValue::String(_),
                    ..
                } => return Some("StringBox".to_string()),
                MirInstruction::NewBox {
                    target: crate::mir::ConstructionTarget::Named(box_type),
                    ..
                } => return Some(box_type.clone()),
                MirInstruction::Phi { inputs, .. } if !inputs.is_empty() => {
                    let mut input_box = None;
                    for (_, input) in inputs {
                        let next = handle_value_origin_box_name_inner(
                            function, def_map, *input, visiting,
                        )?;
                        input_box = match input_box {
                            None => Some(next),
                            Some(existing) if existing == next => Some(existing),
                            _ => return None,
                        };
                    }
                    return input_box;
                }
                MirInstruction::LegacyCallV0 { dst, callee, .. } => {
                    if *dst == Some(origin) {
                        match callee {
                            Some(Callee::Method { .. }) => {
                                if let Some(box_name) = user_box_method_call_result_origin_box_name(
                                    function,
                                    block_id,
                                    instruction_index,
                                ) {
                                    return Some(box_name);
                                }
                            }
                            Some(Callee::Global(_)) => {
                                if let Some(box_name) = global_call_result_origin_box_name(
                                    function,
                                    block_id,
                                    instruction_index,
                                ) {
                                    return Some(box_name);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        None
    })();
    visiting.remove(&origin);
    result
}

fn user_box_method_call_result_origin_box_name(
    function: &MirFunction,
    block: BasicBlockId,
    instruction_index: usize,
) -> Option<String> {
    let route = function
        .metadata
        .user_box_method_routes
        .iter()
        .find(|route| route.block() == block && route.instruction_index() == instruction_index)?;
    if let Some(box_name) = route.target_result_box_name() {
        return Some(box_name.to_string());
    }
    if route.return_shape() == Some("string_handle") {
        return Some("StringBox".to_string());
    }
    route
        .target_return_type()
        .as_deref()
        .and_then(box_name_from_type_label)
}

fn global_call_result_origin_box_name(
    function: &MirFunction,
    block: BasicBlockId,
    instruction_index: usize,
) -> Option<String> {
    let route =
        function.metadata.global_call_routes.iter().find(|route| {
            route.block() == block && route.instruction_index() == instruction_index
        })?;
    if matches!(
        route.return_shape(),
        Some("string_handle" | "string_handle_or_null")
    ) {
        return Some("StringBox".to_string());
    }
    route
        .target_return_type()
        .as_deref()
        .and_then(box_name_from_type_label)
}

fn box_name_from_type_label(label: &str) -> Option<String> {
    let box_name = match label {
        "StringBox" | "String" | "str" => "StringBox",
        "ArrayBox" => "ArrayBox",
        "MapBox" => "MapBox",
        _ => return None,
    };
    Some(box_name.to_string())
}

fn value_box_name(function: &MirFunction, value: ValueId) -> Option<&str> {
    function
        .metadata
        .value_types
        .get(&value)
        .and_then(box_name_from_mir_type)
        .or_else(|| {
            function
                .params
                .iter()
                .position(|param| *param == value)
                .and_then(|index| function.signature.params.get(index))
                .and_then(box_name_from_mir_type)
        })
}

#[cfg(test)]
mod tests;
