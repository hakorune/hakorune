//! MIR-owned value metadata publication for same-module global calls.
//!
//! This module only moves already-proven handle facts across the public global
//! call seam. It does not infer app-specific `JsonLine` / `StringHelpers`
//! semantics or teach the backend new source-level rules.

use crate::mir::route_value_type_publication::{
    propagate_box_value_types, route_return_shape_value_type,
};
use crate::mir::{MirFunction, MirModule, MirType, ValueId};

pub(super) fn publish_global_call_route_result_value_types(module: &mut MirModule) -> bool {
    let mut changed = false;
    for function in module.functions.values_mut() {
        let mut facts = Vec::<(ValueId, MirType)>::new();
        for route in function
            .metadata
            .global_call_routes
            .iter()
            .chain(function.metadata.builtin_global_call_routes.iter())
        {
            let Some(value) = route.result_value() else {
                continue;
            };
            let Some(ty) = route_return_shape_value_type(route.return_shape()) else {
                continue;
            };
            facts.push((value, ty));
        }
        for (value, ty) in facts {
            changed |= publish_value_type(function, value, ty);
        }
    }
    changed
}

pub(super) fn propagate_global_call_box_value_types(module: &mut MirModule) -> bool {
    propagate_box_value_types(module, can_refine_placeholder_to_box_type)
}

fn publish_value_type(function: &mut MirFunction, value: ValueId, ty: MirType) -> bool {
    match function.metadata.value_types.get(&value) {
        Some(existing) if existing == &ty => false,
        Some(existing) if can_refine_placeholder_to_box_type(existing, &ty) => {
            function.metadata.value_types.insert(value, ty);
            true
        }
        Some(MirType::Unknown) | None => {
            function.metadata.value_types.insert(value, ty);
            true
        }
        Some(_) => false,
    }
}

fn can_refine_placeholder_to_box_type(existing: &MirType, ty: &MirType) -> bool {
    let MirType::Box(box_name) = ty else {
        return false;
    };
    match existing {
        MirType::Integer | MirType::Bool => true,
        MirType::String => box_name == "StringBox",
        _ => false,
    }
}
