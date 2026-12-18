use super::control_edge_args::VerifiedExactNoneControlEdgeArgsV1;
use super::decls::{
    collect_boxed_sum_abi_plan_values,
    collect_record_layout_plan_values,
    collect_record_state_residence_plan_values, collect_sorted_enum_decl_values,
    collect_sorted_record_decl_values, collect_sorted_user_box_decl_values,
    collect_static_data_plan_values, collect_static_table_contract_spec_values,
    collect_typed_object_plan_values, collect_verified_static_table_contract_values,
    collect_weak_field_contract_spec_values,
};
use super::canonical_transport::ReaderV1;
use super::emitters;
use super::metadata::build_function_metadata_json;
use super::order::ordered_harness_functions;
use crate::runner::mir_json_export_model;
use serde_json::{json, Value};

fn export_surfaces_from_object(value: &Value) -> Vec<mir_json_export_model::MirJsonExportSurface> {
    value
        .as_object()
        .map(|obj| {
            obj.iter()
                .map(|(key, value)| {
                    mir_json_export_model::MirJsonExportSurface::new(key.clone(), value.clone())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A built document and its transport; the writer's notation reads only this.
pub(super) struct MirJsonRootV1 {
    pub(super) value: serde_json::Value,
    pub(super) transport: super::canonical_transport::TransportV1,
}

impl MirJsonRootV1 {
    /// The EXE copy's process result projection, from the entry's declared
    /// return type; added after the document was checked.
    pub(super) fn with_process_result_projection(mut self, module: &crate::mir::MirModule) -> Self {
        let entry = module.functions.get("main").or_else(|| module.functions.get("ny_main"));
        let projection = entry.and_then(|entry| match &entry.signature.return_type {
            crate::mir::MirType::Integer => Some("integer"),
            crate::mir::MirType::Bool => Some("bool"),
            crate::mir::MirType::Float => Some("float"),
            _ => None,
        });
        if let Some(projection) = projection {
            self.value["process_result_projection"] = projection.into();
        }
        self
    }
}

#[cfg(test)]
pub(super) fn build_mir_json_root(
    module: &crate::mir::MirModule,
) -> Result<serde_json::Value, String> {
    build_mir_json_document(module, ReaderV1::Public).map(|root| root.value)
}

/// A finished or harness module's document, for the reader its caller names.
pub(super) fn build_mir_json_document(
    module: &crate::mir::MirModule,
    reader: ReaderV1,
) -> Result<MirJsonRootV1, String> {
    crate::mir::named_array_obligation::reject_unretained_module(module)?;
    build_root_contents(module, None, None, reader).map_err(String::from)
}

/// The legacy EXE copy transcribes the compiler's proven null comparisons.
pub(super) fn build_legacy_exe_root(
    module: &crate::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
) -> Result<MirJsonRootV1, String> {
    crate::mir::named_array_obligation::reject_unretained_module(module)?;
    build_root_contents(module, None, Some(proven), ReaderV1::Internal).map_err(String::from)
}

/// The compatibility executable's copy for a program that could also take
/// the V4 route: written in the generic transport only, never borrowing the
/// seed's or the canonical document's permissions. An instruction the
/// generic transport cannot represent is `Unsupported`.
pub(super) fn build_compat_exe_root(
    module: &crate::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
) -> Result<MirJsonRootV1, super::emitters::MirJsonEmitErrorV1> {
    crate::mir::named_array_obligation::reject_unretained_module(module)?;
    build_root_contents(module, None, Some(proven), ReaderV1::Compat)
}

/// Body projection of a published view: the public document, or the old
/// OBJ input (`Internal`), which never gets v3. It retains the borrowed
/// published authority at its caller; it does not discharge the
/// constructor capability or export an executable.
pub(super) fn build_published_body_root(
    view: &crate::mir::function::PublishedMirBackendView<'_>,
    local_slot_writes: Option<&crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites<'_>>,
    reader: ReaderV1,
) -> Result<MirJsonRootV1, String> {
    view.validated_named_arrays()?;
    build_root_contents(view.module(), local_slot_writes, None, reader).map_err(String::from)
}

fn build_root_contents(
    module: &crate::mir::MirModule,
    local_slot_writes: Option<&crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites<'_>>,
    proven: Option<&crate::mir::finalized_root_handoff::ProvenNullComparisonsV1>,
    reader: ReaderV1,
) -> Result<MirJsonRootV1, super::emitters::MirJsonEmitErrorV1> {
    // The transport is chosen here once, for this reader.
    let transport = super::canonical_transport::select(module, reader);
    let mut plugin_declarations = crate::mir::instruction::plugin_wire::PluginWireDeclarations::default();
    let boxed_sum_abi_plans = crate::mir::boxed_sum_abi_plan::build_boxed_sum_abi_plans(module);
    let mut export_functions = Vec::new();
    for (name, f) in ordered_harness_functions(module) {
        let control_edge_args = VerifiedExactNoneControlEdgeArgsV1::verify(f);
        if transport.canonical() {
            super::canonical_transport::validate_source(f, transport)?;
        }
        crate::mir::type_contracts::parameter_entry::validate_parameter_entry_contracts(f)?;
        crate::mir::type_contracts::return_exit::validate_return_exit_contract(f)?;
        crate::mir::type_contracts::local_slot::validate_local_slot_contracts(f)?;
        crate::mir::type_contracts::typed_array::validate_function(f)?;
        let boxed_sum_site_plans =
            crate::mir::boxed_sum_abi_plan::build_function_boxed_sum_site_plan_map(
                f,
                &boxed_sum_abi_plans,
            );
        let mut export_blocks = Vec::new();
        let ids = f.block_ids();
        for bid in ids {
            if let Some(bb) = f.blocks.get(&bid) {
                let mut insts = Vec::new();
                // Phase 131-13: Emit all instructions in MIR order (SSOT principle)
                // No reordering except PHI consolidation at block start (LLVM constraint)

                // Step 1: Emit all PHI instructions first (LLVM requirement)
                insts.extend(emitters::emit_phi_instructions(f, bb, transport)?);

                // Step 2: Emit all non-PHI instructions in MIR order (no reordering!)
                emitters::emit_non_phi_instructions_with_proven(
                    f,
                    bb,
                    local_slot_writes,
                    proven,
                    transport,
                    &boxed_sum_abi_plans,
                    &boxed_sum_site_plans,
                    &mut insts,
                )?;

                // Phase 131-13: Terminator emitted inline (no delayed copies)
                if let Some(term) = emitters::emit_terminator(
                    &bb.terminator, transport, &mut plugin_declarations,
                )?
                {
                    insts.push(term);
                }
                let export_instructions = insts
                    .into_iter()
                    .map(mir_json_export_model::MirJsonExportInstruction::new)
                    .collect();
                export_blocks.push(mir_json_export_model::MirJsonExportBlock::new(
                    bid.as_u32(),
                    export_instructions,
                ));
            }
        }
        // Export parameter value-ids so a VM can bind arguments
        let params: Vec<_> = f.params.iter().map(|v| v.as_u32()).collect();

        // Phase 131-11-F: Build metadata JSON from MIR metadata (SSOT)
        let mut metadata_json = if transport.boxes() {
            super::metadata::build_v3_function_metadata_json(f)?
        } else {
            build_function_metadata_json(f)?
        };
        if transport.canonical() {
            metadata_json["canonical_transport_v1"] = super::canonical_transport::function(f, transport)?;
            for (id, ty) in &f.metadata.value_types {
                metadata_json["value_types"][id.as_u32().to_string()] =
                    super::canonical_transport::ty(ty, transport)?;
            }
            if transport.seed() {
                // The table built above holds every row; drop the ones the
                // producer projection already fixes. The MIR keeps them.
                let table = metadata_json["value_types"].as_object_mut()
                    .ok_or("[freeze:contract][mir-json/canonical-transport/value-types]")?;
                for value in crate::mir::public_seed_profile::ProjectedResultsV1::of(f).hidden() {
                    table.remove(&value.as_u32().to_string());
                }
            }
        }
        if !transport.canonical() {
            if let Ok(control_edge_args) = control_edge_args {
                metadata_json["control_edge_args_v1"] = control_edge_args.to_json();
            }
        }
        let attrs_json = json!({
            "runes": f
                .metadata
                .runes
                .iter()
                .map(|rune| json!({"name": rune.name, "args": rune.args}))
                .collect::<Vec<_>>()
        });
        export_functions.push(mir_json_export_model::MirJsonExportFunction::new(
            name,
            params,
            export_blocks,
            export_surfaces_from_object(&metadata_json),
            attrs_json,
        ));
    }

    // Phase 155: Extract CFG information for hako_check
    let cfg_info = nyash_rust::mir::cfg_extractor::extract_cfg_info(module);

    // v3 declares its boxes once, in its own table: their older rows
    // (declarations, layouts) are not written again.
    let objects = transport.boxes().then(|| super::object_definitions::collect(module)).transpose()?;
    let undeclared = |rows: Vec<Value>, key: &str| -> Vec<Value> {
        rows.into_iter().filter(|row| row[key].as_str()
            .is_none_or(|name| objects.as_ref().is_none_or(|objects| !objects.names.contains(name)))).collect()
    };
    let mut root_metadata = vec![
        ("cfg", cfg_info),
        (
            "user_box_decls",
            json!(undeclared(collect_sorted_user_box_decl_values(module), "name")),
        ),
        (
            "weak_field_contract_specs",
            json!(collect_weak_field_contract_spec_values(module)),
        ),
        (
            "record_decls",
            json!(collect_sorted_record_decl_values(module)),
        ),
        (
            "typed_object_plans",
            json!(undeclared(collect_typed_object_plan_values(module), "box_name")),
        ),
        ("object_storage_plans", json!([])),
        (
            "record_state_residence_plans",
            json!(collect_record_state_residence_plan_values(module)),
        ),
        (
            "record_layout_plans",
            json!(collect_record_layout_plan_values(module)),
        ),
        (
            "static_table_contract_specs",
            json!(collect_static_table_contract_spec_values(module)),
        ),
        (
            "static_data_plans",
            json!(collect_static_data_plan_values(module)),
        ),
        (
            "verified_static_table_contracts",
            json!(collect_verified_static_table_contract_values(module)),
        ),
        ("enum_decls", json!(collect_sorted_enum_decl_values(module))),
        (
            "boxed_sum_abi_plans",
            json!(collect_boxed_sum_abi_plan_values(module)),
        ),
    ];
    if transport.canonical() {
        root_metadata.push((
            "canonical_transport_v1",
            super::canonical_transport::module(module, transport, objects.as_ref()),
        ));
    }
    let plugin_rows = plugin_declarations.public_rows()?;
    if !plugin_rows.is_empty() {
        root_metadata.push(("plugin_declarations", json!(plugin_rows)));
    }
    use mir_json_export_model::{MirJsonExportRootKind, MirJsonExportSchema};

    let export_document = mir_json_export_model::MirJsonExportDocument::new(
        MirJsonExportSchema::V1,
        MirJsonExportRootKind::SchemaVersioned,
        root_metadata
            .into_iter()
            .map(|(key, value)| mir_json_export_model::MirJsonExportSurface::new(key, value))
            .collect(),
        export_functions,
    );
    let serialized_export_document = mir_json_export_model::serialize_document(&export_document);
    if transport.canonical() {
        crate::runner::json_v1_bridge::validate_canonical_document_from_source(
            &serialized_export_document,
            plugin_declarations.selected_source(),
        )?;
    }

    // NOTE: numeric_core strict validation is applied on the AotPrep output
    // (tools/hakorune_emit_mir.sh) rather than at raw MIR emit time. This keeps
    // pre-AotPrep MIR emission usable even when BoxCall(MatI64, mul_naive) is
    // still present.
    Ok(MirJsonRootV1 { value: serialized_export_document, transport })
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_root_rejects_unretained_named_array_requirement() {
        use crate::mir::{
            ArrayWriteSiteId, BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirModule,
            MirType, ValueId,
        };
        let mut module = MirModule::new("obligation".into());
        let mut function = MirFunction::new(
            FunctionSignature {
                name: "probe".into(),
                params: vec![],
                return_type: MirType::Void,
                effects: EffectMask::PURE,
            },
            BasicBlockId::new(0),
        );
        function.metadata.named_array_write_obligations.push(
            crate::mir::named_array_obligation::NamedArrayWriteMarkerV1 {
                owner: crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation()
                    .unwrap()
                    .issue()
                    .unwrap(),
                allocation:
                    crate::mir::named_array_obligation::NamedArrayAllocationRefV1::LocalValue(
                        ValueId::new(1),
                    ),
                receiver: ValueId::new(1),
                argument: crate::mir::instruction::ArrayElementWriteValueV1::Scalar(ValueId::new(2)),
                write: ArrayWriteSiteId(0),
            },
        );
        module.functions.insert("probe".into(), function);
        assert_eq!(
            super::build_mir_json_root(&module).unwrap_err(),
            "[freeze:contract][named-array/retained-source-required]"
        );
    }
}
