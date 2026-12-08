//! Typed-object exact-slot route decision planning.

use super::RouteDecision;
use crate::mir::declared_type_storage::storage_for_declared_type;
use crate::mir::function::{ModuleMetadata, TypedObjectFieldStorage};
use crate::mir::value_origin::{build_value_def_map, resolve_value_origin, ValueDefMap};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, MirModule, MirType, ValueId};

pub fn refresh_module_typed_object_exact_slot_route_decisions(module: &mut MirModule) {
    for function in module.functions.values_mut() {
        function
            .metadata
            .route_decisions
            .retain(|decision| decision.source_plan_kind != "TypedObjectExactSlotRoute");
        let decisions = collect_typed_object_exact_slot_route_decisions(function, &module.metadata);
        function.metadata.route_decisions.extend(decisions);
        function.metadata.route_decisions.sort_by_key(|decision| {
            (
                decision.block.as_u32(),
                decision.instruction_index,
                decision.source_plan_kind,
                decision.semantic_op,
                decision.access_kind,
            )
        });
    }
}

fn collect_typed_object_exact_slot_route_decisions(
    function: &MirFunction,
    metadata: &ModuleMetadata,
) -> Vec<RouteDecision> {
    let def_map = build_value_def_map(function);
    let mut decisions = Vec::new();
    for block in function.blocks.values() {
        for (instruction_index, spanned_inst) in block.all_spanned_instructions_enumerated() {
            let decision = match spanned_inst.inst {
                MirInstruction::FieldGet {
                    base,
                    field,
                    declared_type,
                    ..
                } => typed_object_exact_slot_route_decision_for_field(
                    function,
                    &def_map,
                    metadata,
                    block.id,
                    instruction_index,
                    "FieldGet",
                    *base,
                    field.as_str(),
                    declared_type.as_ref(),
                ),
                MirInstruction::FieldSet {
                    base,
                    field,
                    declared_type,
                    ..
                } => typed_object_exact_slot_route_decision_for_field(
                    function,
                    &def_map,
                    metadata,
                    block.id,
                    instruction_index,
                    "FieldSet",
                    *base,
                    field.as_str(),
                    declared_type.as_ref(),
                ),
                _ => None,
            };
            if let Some(decision) = decision {
                decisions.push(decision);
            }
        }
    }
    decisions
}

fn typed_object_exact_slot_route_decision_for_field(
    function: &MirFunction,
    def_map: &ValueDefMap,
    metadata: &ModuleMetadata,
    block: BasicBlockId,
    instruction_index: usize,
    semantic_op: &'static str,
    base: ValueId,
    field_name: &str,
    declared_type: Option<&MirType>,
) -> Option<RouteDecision> {
    let receiver_box_name = typed_object_value_box_name(function, def_map, base)?;
    let plan = metadata
        .typed_object_plans
        .iter()
        .find(|plan| plan.box_name == receiver_box_name)?;
    let field_plan = plan.fields.iter().find(|field| field.name == field_name)?;
    if field_plan.is_weak {
        return None;
    }
    let (selected_route, fallback_route, selected_bridge_symbol, selected_storage) =
        typed_object_exact_slot_route_parts(semantic_op, field_plan.storage)?;
    let selected_slot = field_plan.slot;
    let native_direct_ready = matches!(selected_storage, "i64" | "u64")
        && metadata
            .user_box_field_decls
            .get(&receiver_box_name)
            .is_some_and(|decls| {
                let selected = decls.get(selected_slot as usize);
                selected.is_some_and(|decl| {
                    decl.name == field_name
                        && storage_for_declared_type(metadata, decl.declared_type_name.as_deref())
                            == Some(field_plan.storage)
                }) && decls.iter().all(|decl| {
                    !decl.is_weak
                        && storage_for_declared_type(metadata, decl.declared_type_name.as_deref())
                            .is_some_and(TypedObjectFieldStorage::uses_integer_lane)
                })
            });
    let mut proof_ids = vec![
        "typed_object_plan",
        "field_decl_authority",
        "receiver_exact_type_id",
        "slot_in_bounds",
        "storage_exact_slot",
        "non_weak_field",
        "materialization_boundary_known",
        "exact_slot_bridge_available",
    ];
    if native_direct_ready {
        proof_ids.push("native_direct_declared_fields");
        proof_ids.push("native_direct_matching_slot");
        proof_ids.push("native_direct_materialization_boundary_known");
        proof_ids.push("native_direct_integer_layout");
        proof_ids.push("native_direct_ready");
    }
    if declared_type.is_some() {
        proof_ids.push("declared_type_present");
    }
    Some(RouteDecision {
        site_id: format!("b{}.i{}", block.as_u32(), instruction_index),
        block,
        instruction_index,
        semantic_op,
        access_kind: typed_object_exact_slot_access_kind(semantic_op, selected_storage),
        preferred_route: selected_route,
        selected_route,
        fallback_route,
        fallback_policy: "fail_fast",
        proof_ids,
        miss_reason: None,
        source_plan_kind: "TypedObjectExactSlotRoute",
        selected_i64_const: None,
        selected_bool_const: None,
        selected_lowering_form: Some(if native_direct_ready {
            "native_direct"
        } else {
            "exact_helper_bridge"
        }),
        selected_bridge_symbol: Some(selected_bridge_symbol),
        selected_slot: Some(selected_slot),
        selected_storage: Some(selected_storage),
        receiver_box_name: Some(receiver_box_name),
        field_id: Some(field_name.to_string()),
    })
}

fn typed_object_exact_slot_route_parts(
    semantic_op: &str,
    storage: TypedObjectFieldStorage,
) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match (semantic_op, storage) {
        ("FieldGet", TypedObjectFieldStorage::I64 | TypedObjectFieldStorage::ISize) => Some((
            "hako.typed_object.slot_load_i64",
            "nyash.object.field_get_i64_hii",
            "nyash.object.exact_slot_get_i64_hii",
            "i64",
        )),
        ("FieldSet", TypedObjectFieldStorage::I64 | TypedObjectFieldStorage::ISize) => Some((
            "hako.typed_object.slot_store_i64",
            "nyash.object.field_set_i64_hii",
            "nyash.object.exact_slot_set_i64_hii",
            "i64",
        )),
        ("FieldGet", TypedObjectFieldStorage::U64 | TypedObjectFieldStorage::USize) => Some((
            "hako.typed_object.slot_load_u64",
            "nyash.object.field_get_u64_hii",
            "nyash.object.exact_slot_get_u64_hii",
            "u64",
        )),
        ("FieldSet", TypedObjectFieldStorage::U64 | TypedObjectFieldStorage::USize) => Some((
            "hako.typed_object.slot_store_u64",
            "nyash.object.field_set_u64_hiu",
            "nyash.object.exact_slot_set_u64_hiu",
            "u64",
        )),
        ("FieldGet", TypedObjectFieldStorage::Handle) => Some((
            "hako.typed_object.slot_load_handle",
            "nyash.object.field_get_hii",
            "nyash.object.exact_slot_get_handle_hii",
            "handle",
        )),
        ("FieldSet", TypedObjectFieldStorage::Handle) => Some((
            "hako.typed_object.slot_store_handle",
            "nyash.object.field_set_hii",
            "nyash.object.exact_slot_set_handle_hii",
            "handle",
        )),
        (
            "FieldGet",
            storage @ (TypedObjectFieldStorage::I8
            | TypedObjectFieldStorage::I16
            | TypedObjectFieldStorage::I32),
        ) => Some((
            "hako.typed_object.slot_load_i64",
            "nyash.object.field_get_i64_hii",
            "nyash.object.field_get_i64_hii",
            storage.as_str(),
        )),
        (
            "FieldSet",
            storage @ (TypedObjectFieldStorage::I8
            | TypedObjectFieldStorage::I16
            | TypedObjectFieldStorage::I32),
        ) => Some((
            "hako.typed_object.slot_store_i64",
            "nyash.object.field_set_i64_hii",
            "nyash.object.field_set_i64_hii",
            storage.as_str(),
        )),
        (
            "FieldGet",
            storage @ (TypedObjectFieldStorage::U8
            | TypedObjectFieldStorage::U16
            | TypedObjectFieldStorage::U32),
        ) => Some((
            "hako.typed_object.slot_load_u64",
            "nyash.object.field_get_u64_hii",
            "nyash.object.field_get_u64_hii",
            storage.as_str(),
        )),
        (
            "FieldSet",
            storage @ (TypedObjectFieldStorage::U8
            | TypedObjectFieldStorage::U16
            | TypedObjectFieldStorage::U32),
        ) => Some((
            "hako.typed_object.slot_store_u64",
            "nyash.object.field_set_u64_hiu",
            "nyash.object.field_set_u64_hiu",
            storage.as_str(),
        )),
        _ => None,
    }
}

fn typed_object_exact_slot_access_kind(semantic_op: &str, selected_storage: &str) -> &'static str {
    match (semantic_op, selected_storage) {
        ("FieldGet", "i64" | "i8" | "i16" | "i32") => "typed_object_exact_slot_get_i64",
        ("FieldSet", "i64" | "i8" | "i16" | "i32") => "typed_object_exact_slot_set_i64",
        ("FieldGet", "u64" | "u8" | "u16" | "u32") => "typed_object_exact_slot_get_u64",
        ("FieldSet", "u64" | "u8" | "u16" | "u32") => "typed_object_exact_slot_set_u64",
        ("FieldGet", "handle") => "typed_object_exact_slot_get_handle",
        ("FieldSet", "handle") => "typed_object_exact_slot_set_handle",
        _ => "typed_object_exact_slot",
    }
}

fn typed_object_value_box_name(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
) -> Option<String> {
    let origin = resolve_value_origin(function, def_map, value);
    function
        .metadata
        .value_types
        .get(&origin)
        .and_then(box_name_from_mir_type)
        .map(str::to_string)
        .or_else(|| {
            def_map
                .get(&origin)
                .and_then(|(block_id, instruction_index)| {
                    let block = function.blocks.get(block_id)?;
                    match block.instructions.get(*instruction_index)? {
                        MirInstruction::NewBox {
                            target: crate::mir::ConstructionTarget::Named(box_type),
                            ..
                        } => Some(box_type.clone()),
                        MirInstruction::Phi { type_hint, .. } => type_hint
                            .as_ref()
                            .and_then(box_name_from_mir_type)
                            .map(str::to_string),
                        _ => None,
                    }
                })
        })
}

fn box_name_from_mir_type(ty: &MirType) -> Option<&str> {
    match ty {
        MirType::Box(name) => Some(name.as_str()),
        _ => None,
    }
}
