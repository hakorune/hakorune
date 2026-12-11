use super::*;
use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::direct_array_access_plan::refresh_function_direct_array_access_plans;
use crate::mir::function::{
    TypedObjectFieldPlan, TypedObjectFieldStorage, TypedObjectPlan, UserBoxFieldDecl,
};
use crate::mir::generic_method_route_facts::GenericMethodKeyRoute;
use crate::mir::{
    BasicBlock, Callee, ConstValue, EffectMask, MirFunction, MirInstruction,
    MirModule, MirType, ValueId,
};

use crate::mir::test_support::ir::method_call;

fn typed_object_route_plan() -> TypedObjectPlan {
    TypedObjectPlan {
        box_name: "Page".to_string(),
        type_id: 294019300,
        layout_kind: "typed_object_v0".to_string(),
        field_count: 3,
        fields: vec![
            TypedObjectFieldPlan {
                name: "capacity".to_string(),
                slot: 0,
                declared_type_name: Some("usize".to_string()),
                storage: TypedObjectFieldStorage::USize,
                is_weak: false,
            },
            TypedObjectFieldPlan {
                name: "used".to_string(),
                slot: 1,
                declared_type_name: Some("i64".to_string()),
                storage: TypedObjectFieldStorage::I64,
                is_weak: false,
            },
            TypedObjectFieldPlan {
                name: "next".to_string(),
                slot: 2,
                declared_type_name: Some("handle".to_string()),
                storage: TypedObjectFieldStorage::Handle,
                is_weak: false,
            },
        ],
    }
}

#[test]
fn route_decision_reports_direct_array_selected_route() {
    let mut function = crate::mir::test_support::function(
        "main".to_string(),
        vec![],
        MirType::Void,
        EffectMask::PURE,
        BasicBlockId::new(0),
    );
    let mut block = BasicBlock::new(BasicBlockId::new(0));
    block.add_instruction(method_call(Some(5), "ArrayBox", "get", 2, vec![1]));
    block.set_terminator(MirInstruction::Return { value: None });
    function.add_block(block);

    function.metadata.generic_method_routes = vec![
        crate::mir::generic_method_route_plan::test_support::array_get(
            "ArrayBox",
            GenericMethodKeyRoute::UnknownAny,
            0,
            0,
            2,
            1,
            5,
        ),
    ];
    refresh_function_direct_array_access_plans(&mut function);
    refresh_function_route_decisions(&mut function);

    assert_eq!(function.metadata.route_decisions.len(), 1);
    let decision = &function.metadata.route_decisions[0];
    assert_eq!(decision.site_id, "b0.i0");
    assert_eq!(decision.semantic_op, "ArrayGet");
    assert_eq!(decision.preferred_route, "direct_array_i64_load");
    assert_eq!(decision.selected_route, "direct_array_i64_load");
    assert_eq!(decision.fallback_route, "generic_array_get_helper");
    assert_eq!(decision.fallback_policy, "opportunistic");
    assert_eq!(decision.miss_reason, None);
    assert_eq!(decision.source_plan_kind, "DirectArrayAccessPlan");
}

#[test]
fn route_decision_reports_typed_object_exact_slot_selected_route() {
    let mut function = crate::mir::test_support::function(
        "main".to_string(),
        vec![],
        MirType::Void,
        EffectMask::PURE,
        BasicBlockId::new(0),
    );
    let mut block = BasicBlock::new(BasicBlockId::new(0));
    block.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("Page".to_string()),
        args: vec![],
    });
    block.add_instruction(MirInstruction::FieldGet {
        dst: ValueId::new(2),
        base: ValueId::new(1),
        field: "capacity".to_string(),
        declared_type: Some(MirType::Integer),
    });
    block.add_instruction(MirInstruction::FieldSet {
        base: ValueId::new(1),
        field: "used".to_string(),
        value: ValueId::new(3),
        declared_type: Some(MirType::Integer),
    });
    block.set_terminator(MirInstruction::Return { value: None });
    function.add_block(block);

    let mut module = MirModule::new("typed_object_exact_slot_route_test".to_string());
    module
        .metadata
        .typed_object_plans
        .push(typed_object_route_plan());
    module.add_function(function);

    refresh_module_typed_object_exact_slot_route_decisions(&mut module);

    let function = &module.functions["main"];
    assert_eq!(function.metadata.route_decisions.len(), 2);

    let get_decision = &function.metadata.route_decisions[0];
    assert_eq!(get_decision.site_id, "b0.i1");
    assert_eq!(get_decision.semantic_op, "FieldGet");
    assert_eq!(get_decision.source_plan_kind, "TypedObjectExactSlotRoute");
    assert_eq!(
        get_decision.preferred_route,
        "hako.typed_object.slot_load_u64"
    );
    assert_eq!(
        get_decision.selected_route,
        "hako.typed_object.slot_load_u64"
    );
    assert_eq!(
        get_decision.selected_lowering_form,
        Some("exact_helper_bridge")
    );
    assert_eq!(
        get_decision.selected_bridge_symbol,
        Some("nyash.object.exact_slot_get_u64_hii")
    );
    assert_eq!(get_decision.selected_slot, Some(0));
    assert_eq!(get_decision.selected_storage, Some("u64"));
    assert_eq!(get_decision.field_id.as_deref(), Some("capacity"));
    assert_eq!(get_decision.receiver_box_name.as_deref(), Some("Page"));
    assert_eq!(get_decision.fallback_policy, "fail_fast");

    let set_decision = &function.metadata.route_decisions[1];
    assert_eq!(set_decision.site_id, "b0.i2");
    assert_eq!(set_decision.semantic_op, "FieldSet");
    assert_eq!(set_decision.source_plan_kind, "TypedObjectExactSlotRoute");
    assert_eq!(
        set_decision.preferred_route,
        "hako.typed_object.slot_store_i64"
    );
    assert_eq!(
        set_decision.selected_route,
        "hako.typed_object.slot_store_i64"
    );
    assert_eq!(
        set_decision.selected_lowering_form,
        Some("exact_helper_bridge")
    );
    assert_eq!(
        set_decision.selected_bridge_symbol,
        Some("nyash.object.exact_slot_set_i64_hii")
    );
    assert_eq!(set_decision.selected_slot, Some(1));
    assert_eq!(set_decision.selected_storage, Some("i64"));
    assert_eq!(set_decision.field_id.as_deref(), Some("used"));
    assert_eq!(set_decision.receiver_box_name.as_deref(), Some("Page"));
    assert_eq!(set_decision.fallback_policy, "fail_fast");

    let fields = &mut module.metadata.typed_object_plans[0].fields;
    fields[0].storage = TypedObjectFieldStorage::U16;
    fields[1].storage = TypedObjectFieldStorage::I32;
    refresh_module_typed_object_exact_slot_route_decisions(&mut module);
    let decisions = &module.functions["main"].metadata.route_decisions;
    assert_eq!(decisions.len(), 2);
    assert_eq!(decisions[0].selected_storage, Some("u16"));
    assert_eq!(
        decisions[0].selected_bridge_symbol,
        Some("nyash.object.field_get_u64_hii")
    );
    assert_eq!(decisions[0].selected_slot, Some(0));
    assert_eq!(decisions[1].selected_storage, Some("i32"));
    assert_eq!(
        decisions[1].selected_bridge_symbol,
        Some("nyash.object.field_set_i64_hii")
    );
    assert_eq!(decisions[1].selected_slot, Some(1));
}

#[test]
fn route_decision_reports_typed_object_exact_slot_native_direct_when_integer_layout_is_ready() {
    let mut function = crate::mir::test_support::function(
        "main".to_string(),
        vec![],
        MirType::Void,
        EffectMask::PURE,
        BasicBlockId::new(0),
    );
    let mut block = BasicBlock::new(BasicBlockId::new(0));
    block.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("Page".to_string()),
        args: vec![],
    });
    block.add_instruction(MirInstruction::FieldGet {
        dst: ValueId::new(2),
        base: ValueId::new(1),
        field: "capacity".to_string(),
        declared_type: Some(MirType::Integer),
    });
    block.set_terminator(MirInstruction::Return { value: None });
    function.add_block(block);

    let mut module = MirModule::new("typed_object_exact_slot_native_direct_test".to_string());
    module
        .metadata
        .typed_object_plans
        .push(typed_object_route_plan());
    module.metadata.user_box_field_decls.insert(
        "Page".to_string(),
        [("capacity", "usize"), ("used", "i64")]
            .into_iter()
            .map(|(name, type_name)| UserBoxFieldDecl {
                name: name.to_string(),
                declared_type_name: Some(type_name.to_string()),
                is_weak: false,
            })
            .collect(),
    );
    module.add_function(function);

    refresh_module_typed_object_exact_slot_route_decisions(&mut module);

    let function = &module.functions["main"];
    assert_eq!(function.metadata.route_decisions.len(), 1);

    let decision = &function.metadata.route_decisions[0];
    assert_eq!(decision.site_id, "b0.i1");
    assert_eq!(decision.semantic_op, "FieldGet");
    assert_eq!(decision.source_plan_kind, "TypedObjectExactSlotRoute");
    assert_eq!(decision.preferred_route, "hako.typed_object.slot_load_u64");
    assert_eq!(decision.selected_route, "hako.typed_object.slot_load_u64");
    assert_eq!(decision.selected_lowering_form, Some("native_direct"));
    assert_eq!(
        decision.selected_bridge_symbol,
        Some("nyash.object.exact_slot_get_u64_hii")
    );
    assert_eq!(decision.selected_slot, Some(0));
    assert_eq!(decision.selected_storage, Some("u64"));
    assert_eq!(decision.field_id.as_deref(), Some("capacity"));
    assert_eq!(decision.receiver_box_name.as_deref(), Some("Page"));
    assert_eq!(decision.fallback_policy, "fail_fast");
    assert!(decision
        .proof_ids
        .iter()
        .any(|proof| *proof == "native_direct_ready"));

    module
        .metadata
        .user_box_field_decls
        .get_mut("Page")
        .unwrap()
        .push(UserBoxFieldDecl {
            name: "next".to_string(),
            declared_type_name: Some("Handle".to_string()),
            is_weak: false,
        });
    refresh_module_typed_object_exact_slot_route_decisions(&mut module);
    let decision = &module.functions["main"].metadata.route_decisions[0];
    assert_eq!(decision.selected_lowering_form, Some("exact_helper_bridge"));
}
