use super::*;

pub(super) fn collect_sorted_user_box_decl_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    let mut names = std::collections::BTreeSet::new();
    names.extend(module.metadata.user_box_decls.keys().cloned());
    names.extend(module.metadata.user_box_field_decls.keys().cloned());

    names
        .into_iter()
        .map(|name| {
            let field_decls = module
                .metadata
                .user_box_field_decls
                .get(&name)
                .cloned()
                .unwrap_or_default();
            let fields = module
                .metadata
                .user_box_decls
                .get(&name)
                .cloned()
                .unwrap_or_else(|| field_decls.iter().map(|decl| decl.name.clone()).collect());

            json!({
                "name": name,
                "fields": fields,
                "field_decls": field_decls.into_iter().map(|decl| {
                    let field_name = decl.name;
                    let mut obj = serde_json::Map::new();
                    obj.insert("name".to_string(), json!(field_name.as_str()));
                    obj.insert("declared_type".to_string(), json!(decl.declared_type_name));
                    obj.insert("is_weak".to_string(), json!(decl.is_weak));

                    if let Some((layout_id, field_index, storage)) =
                        field_index_fast_path(module, &name, &field_name)
                    {
                        obj.insert("field_index_fast_path".to_string(), json!(true));
                        obj.insert("layout_id".to_string(), json!(layout_id));
                        obj.insert("field_index".to_string(), json!(field_index));
                        obj.insert("storage".to_string(), json!(storage));
                    } else {
                        obj.insert("field_index_fast_path".to_string(), json!(false));
                    }

                    serde_json::Value::Object(obj)
                }).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(super) fn collect_weak_field_contract_spec_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .weak_field_contract_specs
        .iter()
        .map(|spec| {
            json!({
                "contract_id": spec.contract_id,
                "box_schema_fingerprint": spec.weak_field_id.box_schema_fingerprint,
                "field_index": spec.weak_field_id.field_index,
                "diagnostic_box_name": spec.diagnostic_box_name,
                "diagnostic_field_name": spec.diagnostic_field_name,
            })
        })
        .collect()
}

pub(super) fn collect_sorted_record_decl_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .record_decls
        .iter()
        .map(|(_, decl)| {
            json!({
                "name": decl.name,
                "type_parameters": decl.type_parameters,
                "fields": decl.fields.iter().map(|field| field.name.clone()).collect::<Vec<_>>(),
                "field_decls": decl.fields.iter().enumerate().map(|(index, field)| json!({
                    "name": field.name,
                    "declared_type": field.declared_type_name,
                    "is_weak": field.is_weak,
                    "field_index": index,
                    "has_default": decl.default_field_names.contains(&field.name),
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn field_index_fast_path(
    module: &crate::mir::MirModule,
    box_name: &str,
    field_name: &str,
) -> Option<(u32, u32, &'static str)> {
    let plan = module
        .metadata
        .typed_object_plans
        .iter()
        .find(|plan| plan.box_name == box_name)?;
    let field = plan.fields.iter().find(|field| field.name == field_name)?;
    if field.is_weak {
        return None;
    }
    Some((plan.type_id, field.slot, field.storage.as_str()))
}

pub(super) fn collect_sorted_enum_decl_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .enum_decls
        .iter()
        .map(|(name, decl)| {
            json!({
                "name": name,
                "type_parameters": decl.type_parameters,
                "variants": decl.variants.iter().map(|variant| json!({
                    "name": variant.name,
                    "payload_type": variant.payload_type_name,
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(super) fn collect_boxed_sum_abi_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    let plans = crate::mir::boxed_sum_abi_plan::build_boxed_sum_abi_plans(module);
    plans
        .iter()
        .map(|plan| {
            json!({
                "version": crate::mir::boxed_sum_abi_plan::BOXED_SUM_ABI_VERSION_V2,
                "plan_id": plan.plan_id,
                "shape_key": plan.shape_key,
                "enum_name": plan.enum_name,
                "runtime_type_id": plan.runtime_type_id,
                "runtime_box_name": plan.runtime_box_name,
                "tag_storage": plan.tag_storage,
                "variants": plan.variants.iter().map(|variant| json!({
                    "name": variant.name,
                    "tag": variant.tag,
                    "payload_storage": variant.payload_storage.as_str(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

#[cfg(test)]
mod boxed_sum_abi_tests {
    use super::*;

    #[test]
    fn collect_boxed_sum_abi_plan_values_preserves_unit_enum_runtime_plan() {
        let mut module = crate::mir::MirModule::new("test".to_string());
        module.metadata.enum_decls.insert(
            "ProbeKind".to_string(),
            crate::mir::MirEnumDecl {
                type_parameters: vec![],
                variants: vec![crate::mir::MirEnumVariantDecl {
                    name: "Beta".to_string(),
                    payload_type_name: None,
                }],
            },
        );

        let plans = collect_boxed_sum_abi_plan_values(&module);
        assert_eq!(plans[0]["version"], "boxed_runtime_v2");
        assert_eq!(plans[0]["shape_key"], "ProbeKind|0:none");
        assert_eq!(plans[0]["enum_name"], "ProbeKind");
        assert_eq!(plans[0]["runtime_box_name"], "__NyVariant_ProbeKind");
        assert_eq!(plans[0]["variants"][0]["payload_storage"], "none");
    }

    #[test]
    fn collect_boxed_sum_abi_plan_values_preserves_handle_payload_rows() {
        let mut module = crate::mir::MirModule::new("test".to_string());
        module.metadata.enum_decls.insert(
            "OuterKind".to_string(),
            crate::mir::MirEnumDecl {
                type_parameters: vec![],
                variants: vec![
                    crate::mir::MirEnumVariantDecl {
                        name: "None".to_string(),
                        payload_type_name: None,
                    },
                    crate::mir::MirEnumVariantDecl {
                        name: "Some".to_string(),
                        payload_type_name: Some("InnerKind".to_string()),
                    },
                ],
            },
        );

        let plans = collect_boxed_sum_abi_plan_values(&module);
        assert_eq!(plans[0]["enum_name"], "OuterKind");
        assert_eq!(plans[0]["variants"][0]["payload_storage"], "none");
        assert_eq!(plans[0]["variants"][1]["payload_storage"], "handle");
    }
}

pub(super) fn collect_typed_object_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .typed_object_plans
        .iter()
        .map(|plan| {
            json!({
                "box_name": plan.box_name,
                "type_id": plan.type_id,
                "layout_kind": plan.layout_kind,
                "field_count": plan.field_count,
                "fields": plan.fields.iter().map(|field| json!({
                    "name": field.name,
                    "slot": field.slot,
                    "declared_type": field.declared_type_name,
                    "storage": field.storage.as_str(),
                    "weak": field.is_weak,
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(super) fn collect_direct_state_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .direct_state_plans
        .iter()
        .map(|plan| {
            json!({
                "box_name": plan.box_name,
                "state_repr": plan.state_repr,
                "field_decl_authority": plan.field_decl_authority,
                "selected_field_count": plan.selected_field_count,
                "unsupported_field_count": plan.unsupported_field_count,
                "materialization_boundary_known": plan.materialization_boundary_known,
                "positive_net_expected": plan.positive_net_expected,
                "fields": plan.fields.iter().map(|field| json!({
                    "name": field.name,
                    "slot": field.slot,
                    "declared_type": field.declared_type_name,
                    "storage": field.storage.as_str(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(super) fn collect_record_state_residence_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .record_state_residence_plans
        .iter()
        .map(|plan| {
            json!({
                "owner_box": plan.owner_box,
                "candidate_record": plan.candidate_record,
                "residence": plan.residence,
                "field_decl_authority": plan.field_decl_authority,
                "report_only": plan.report_only,
                "source_migration_allowed": plan.source_migration_allowed,
                "selected_field_count": plan.selected_field_count,
                "rejected_field_count": plan.rejected_field_count,
                "fields": plan.fields.iter().map(|field| json!({
                    "name": field.name,
                    "slot": field.slot,
                    "declared_type": field.declared_type_name,
                    "storage": field.storage.as_str(),
                    "bucket": field.bucket,
                })).collect::<Vec<_>>(),
                "rejected_fields": plan.rejected_fields.iter().map(|field| json!({
                    "name": field.name,
                    "slot": field.slot,
                    "declared_type": field.declared_type_name,
                    "reason": field.reason,
                })).collect::<Vec<_>>(),
                "summary": plan.summary,
            })
        })
        .collect()
}

pub(super) fn collect_record_layout_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .record_layout_plans
        .iter()
        .map(|plan| {
            json!({
                "record_name": plan.record_name,
                "layout_id": plan.layout_id,
                "layout_kind": plan.layout_kind,
                "field_count": plan.field_count,
                "fields": plan.fields.iter().map(|field| json!({
                    "name": field.name,
                    "slot": field.slot,
                    "declared_type": field.declared_type_name,
                    "storage": field.storage.as_str(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub(super) fn collect_static_data_plan_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .static_data_plans
        .iter()
        .map(|plan| {
            json!({
                "source_name": plan.source_name,
                "symbol": plan.symbol,
                "element": plan.element,
                "align": plan.align,
                "linkage": plan.linkage,
                "unnamed_addr": plan.unnamed_addr,
                "values": plan.values,
            })
        })
        .collect()
}

pub(super) fn collect_static_table_contract_spec_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .static_table_contract_specs
        .iter()
        .map(|spec| {
            json!({
                "module_name": spec.table_id.module_name,
                "declaration_name": spec.table_id.declaration_name,
                "diagnostic_name": spec.diagnostic_name,
                "element": spec.element.as_str(),
                "values": spec.values,
            })
        })
        .collect()
}

pub(super) fn collect_verified_static_table_contract_values(
    module: &crate::mir::MirModule,
) -> Vec<serde_json::Value> {
    module
        .metadata
        .verified_static_table_contracts
        .iter()
        .map(|contract| {
            json!({
                "module_name": contract.table_id.module_name,
                "declaration_name": contract.table_id.declaration_name,
                "element": contract.element.as_str(),
                "len": contract.len,
                "plan_symbol": contract.plan_symbol,
                "proof": "source_spec_and_plan_structurally_match",
            })
        })
        .collect()
}
