//! Structural Normal/Fault verification, independent of compatibility env flags.
//! Runtime admission remains closed until the common Fault ABI consumer lands.

use super::cfg;
use super::geometry::{FunctionVerificationGeometry, ModuleGeometry};
#[path = "invoke_plugin.rs"]
mod plugin;

use crate::mir::instruction::{InvokeOperation, MapInvokeOperation};

#[path = "invoke_dynamic_materialization.rs"]
mod dynamic_materialization;
pub(in crate::mir) use dynamic_materialization::check_borrowed_call_integer_v1;

#[path = "invoke_borrowed_calls.rs"]
mod borrowed_calls;
pub(in crate::mir) use borrowed_calls::requires_dynamic_field_source_uses;
#[path = "invoke_call_edge.rs"]
mod call_edge;
pub(in crate::mir) use call_edge::requires_borrowed_call_argument_source_uses;
pub(super) use call_edge::{cataloged_call_target, cataloged_i64_call_result};
use call_edge::{cataloged_edge_key, check_call_edge};
#[path = "invoke_map.rs"]
mod map;
#[path = "invoke_null_compare.rs"]
mod null_compare;
#[path = "invoke_object_end.rs"]
mod object_end;
pub(in crate::mir) use object_end::{check as check_object_end, steps as object_end_steps_v1};
#[path = "invoke_owned_array.rs"]
mod owned_array;
pub(super) use owned_array::check_counted_function;
#[path = "invoke_string.rs"]
mod string;
pub(in crate::mir) use string::check_source_uses as check_string_call_source_uses;
use crate::mir::verification_types::VerificationError;
use crate::mir::{BasicBlockId, Callee, MirFunction, MirInstruction};

/// Which admission question a caller asks of the cataloged call-edge
/// domain rule. `Sealed` enforces the Integer-domain corridor ABI —
/// the contract selected consumers transport. `Document` verifies
/// canonical structure only: document publication serializes the
/// same edges without claiming the corridor. `Diagnostic` checks the scalar
/// edge domain and applies original call coverage to Normal/Fault calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CatalogedCallEdgePolicyV1 {
    Sealed,
    Document,
    Diagnostic,
}

/// Declaration references survive publication; a backend must never recover
/// a missing field from a diagnostic name or the receiver's physical origin.
pub(super) fn check_module_with_source(
    module: &crate::mir::MirModule,
    edge_policy: CatalogedCallEdgePolicyV1,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    geometries: &ModuleGeometry<'_>,
) -> Result<(), Vec<VerificationError>> {
    let image =
        borrowed_calls::original_call_slots(module, root, geometries).map_err(|reason| {
            vec![error(
                module
                    .functions
                    .values()
                    .next()
                    .map(|f| f.entry_block)
                    .unwrap_or(crate::mir::BasicBlockId(0)),
                &reason,
            )]
        })?;
    let mut loans = image.slots;
    let mut errors = Vec::new();
    if let Err(failures) = string::check_module_with_source(module, root, geometries) {
        errors.extend(failures);
    }
    for original in module.functions.values() {
        let function = &geometries[&(original as *const MirFunction)];
        if let Err(reason) = string::check_source_uses(function, |block, row, ordinal, value| {
            image
                .text
                .get(&(function.signature.name.clone(), block, row, ordinal))
                == Some(&value)
        }) {
            errors.push(error(function.entry_block, reason));
        }

        if let Err(reason) = owned_array::check_source_uses(function, |block, row, ordinal| {
            loans
                .get(&(function.signature.name.clone(), block, row))
                .is_some_and(|slots| slots.contains(&ordinal))
        }) {
            errors.push(error(function.entry_block, reason));
        }
        // Keep module diagnostics in block and instruction order within each function.
        for (id, block) in &function.blocks {
            for (index, instruction) in block.all_instructions().enumerate() {
                if let MirInstruction::ObjectFieldGet { field, .. } = instruction {
                    if !module
                        .canonical_field_definition(*field)
                        .is_some_and(|definition| {
                            if definition.is_weak {
                                return false;
                            }
                            // Array reads require the same source packet and
                            // finished row; a declaration alone grants no read.
                            if module.canonical_array_field(*field)
                                && image.field_reads.contains(&(
                                    function.signature.name.clone(),
                                    (*id, instruction.clone()),
                                ))
                            {
                                return true;
                            }
                            match definition.declared_type_name.as_deref() {
                                Some("i64") => true,
                                // Numeric-integer declared fields share the
                                // i64 physical representation; every
                                // `ObjectFieldGet` reaching this arm is
                                // backed by a staged ledger claim, so the
                                // field-type contract is uniform across
                                // functions — the earlier
                                // `BorrowedTaggedValue` corridor carve-out
                                // is subsumed. A stored-child receiver
                                // read names the field's declared user
                                // class resolved through exact object
                                // membership — the same authority as the
                                // `ObjectFieldSet`/`OwnedObjectFieldRelease`
                                // sides, never a name guess.
                                Some(name) => {
                                    crate::mir::numeric_substrate::is_numeric_integer_type_name(
                                        name,
                                    ) || module.canonical_object_field_child_v1(*field).is_some()
                                }
                                _ => false,
                            }
                        })
                    {
                        errors.push(explain(
                            function,
                            *id,
                            instruction,
                            "object-field-read-definition-invalid",
                        ));
                    }
                }
                let call = match instruction {
                    MirInstruction::Call(call) => Some(call),
                    MirInstruction::Invoke {
                        operation: InvokeOperation::Call { call, .. },
                        ..
                    } => Some(call),
                    _ => None,
                };
                if let MirInstruction::Invoke {
                    operation: InvokeOperation::Call { call, result },
                    ..
                } = instruction
                {
                    call_edge::check_call_result(
                        module,
                        function,
                        *id,
                        call,
                        *result,
                        edge_policy,
                        &mut errors,
                    );
                }
                if let Some(call) = call {
                    let slots = loans.remove(&(function.signature.name.clone(), *id, index));
                    let source_bound = root.is_some()
                        && (edge_policy != CatalogedCallEdgePolicyV1::Diagnostic
                            || matches!(instruction, MirInstruction::Invoke { .. }));
                    check_call_edge(
                        module,
                        function,
                        *id,
                        call,
                        edge_policy,
                        slots.as_ref(),
                        image
                            .takes
                            .get(&(function.signature.name.clone(), *id, index)),
                        source_bound,
                        &image.receiver_callees,
                        &mut errors,
                    );
                }
                if let MirInstruction::Invoke {
                    operation: InvokeOperation::Birth(call),
                    ..
                } = instruction
                {
                    let target = module
                        .canonical_callable_definition_symbol(&call.key)
                        .and_then(|symbol| module.functions.get(symbol));
                    if target.is_none_or(|target| target.params.len() != call.arguments.len() + 1)
                        || (call.arguments.iter().any(|argument| {
                            matches!(argument, crate::mir::instruction::BirthArgumentV1::Text(_))
                        }) && !image.births.contains(&(
                            function.signature.name.clone(),
                            *id,
                            index,
                        )))
                    {
                        errors.push(error(*id, "call-result-contract-not-connected"));
                    }
                }
                if let MirInstruction::Invoke { operation, .. } = instruction {
                    match operation {
                        InvokeOperation::Map(MapInvokeOperation::InstallIndexed { object, .. } | MapInvokeOperation::FieldGetIndexed { object, .. } | MapInvokeOperation::FieldInstallIndexed { object, .. } | MapInvokeOperation::FieldDeleteIndexed { object, .. })
                        | InvokeOperation::NewBox { object }
                        | InvokeOperation::HomeRelease { object, .. }
                        | InvokeOperation::HomeReleaseIfLive { object, .. }
                        | InvokeOperation::ObjectEndIfOwned { object, .. }
                        | InvokeOperation::ReclaimUnpublished { object, .. }
                            if module.canonical_object_definition(*object).is_none() =>
                        {
                            errors.push(error(*id, "object-definition-missing"));
                        }
                        InvokeOperation::Map(MapInvokeOperation::InstallIndexed { object, .. })
                            if !module.canonical_object_definition(*object).is_some_and(|definition|
                                definition.destruction_disposition()
                                    == crate::mir::function::ObjectDestructionDispositionV1::NUMERIC_NO_HOOK) =>
                        {
                            errors.push(error(*id, "home-destruction-unavailable"));
                        }
                        InvokeOperation::Map(MapInvokeOperation::FieldKeys { field, .. })
                        | InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::FieldMaterialize { field, .. })
                            if !dynamic_field(module, *field) || root.is_none()
                                || !image.field_reads.contains(&(function.signature.name.clone(), (*id, instruction.clone()))) =>
                        {
                            if crate::config::env::builder_debug_enabled() {
                                eprintln!("[invoke-verify] field-read dynamic_field={} root={} in_image={}", dynamic_field(module, *field), root.is_some(),
                                    image.field_reads.contains(&(function.signature.name.clone(), (*id, instruction.clone()))));
                            }
                            errors.push(explain(function, *id, instruction, "object-field-read-definition-invalid"));
                        }
                        InvokeOperation::Map(MapInvokeOperation::FieldHas { field, key, .. }
                            | MapInvokeOperation::FieldGetIndexed { field, key, .. })
                            if !key.is_text() || !dynamic_field(module, *field) || root.is_none()
                                || !image.field_reads.contains(&(function.signature.name.clone(), (*id, instruction.clone()))) =>
                        { errors.push(explain(function, *id, instruction, "object-field-read-definition-invalid")); }
                        InvokeOperation::Map(MapInvokeOperation::FieldInstallIndexed { field, key, .. } | MapInvokeOperation::FieldDeleteIndexed { field, key, .. })
                            if !key.is_text() || !dynamic_field(module, *field) || root.is_none()
                                || !image.field_writes.contains(&(function.signature.name.clone(), (*id, instruction.clone()))) =>
                        { errors.push(error(*id, "object-field-write-definition-invalid")); }
                        InvokeOperation::ObjectEndIfOwned { object, end, .. }
                            if !object_end::check(module, *object, end) =>
                        {
                            errors.push(error(*id, "conditional-object-end-invalid"));
                        }
                        // A Home release is admissible for plain objects and
                        // for owned-field objects — the field children are
                        // released by their own operations before this one.
                        InvokeOperation::HomeRelease { object, .. }
                        | InvokeOperation::HomeReleaseIfLive { object, .. }
                            if !module.canonical_object_definition(*object).is_some_and(|definition|
                                (definition.destruction_disposition()).has_no_hook()) =>
                        {
                            errors.push(error(*id, "home-destruction-unavailable"));
                        }
                        // An owned field release names a canonical
                        // declaration — never a name or slot guess. The
                        // field must be a non-weak `ArrayBox` on an object
                        // whose teardown owns it.
                        InvokeOperation::OwnedFieldResidenceRelease { mode, field, .. }
                            if !module.canonical_object_definition(field.object()).is_some_and(|definition|
                                definition.destruction_disposition().has_no_hook() && match mode {
                                    crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence => module.canonical_array_field(*field),
                                    crate::mir::instruction::FieldResidenceEndModeV1::DynamicResidence => dynamic_field(module, *field),
                                }) =>
                        {
                            errors.push(error(*id, "field-residence-release-invalid"));
                        }
                        // An owned object-field release names the field's
                        // declared user class resolved through exact object
                        // membership — never a name guess. The child must
                        // carry a releasable disposition — plain, owned
                        // array, or owned object fields (nesting is a
                        // runtime property of the emitted teardown call
                        // graph, not a verification bound) — and the
                        // parent an owned-object-fields object.
                        InvokeOperation::OwnedObjectFieldRelease { field, child, .. }
                            if !(module.canonical_object_field_child_v1(*field) == Some(*child) && module
                                .canonical_object_definition(*child)
                                .is_some_and(|definition| {
                                    (definition.destruction_disposition()).supports_static_no_hook()
                                })
                                && module
                                    .canonical_object_definition(field.object())
                                    .is_some_and(|definition| {
                                        definition.destruction_disposition().supports_static_object_fields()
                                    })) =>
                        {
                            errors.push(error(*id, "object-field-release-invalid"));
                        }
                        InvokeOperation::ObjectFieldBorrow { field, child, .. }
                            if !(dynamic_field(module, *field) || borrowed_calls::declared_object_field(module, root, *field, *child))
                                || module.canonical_object_definition(*child).is_none()
                                || !image.field_reads.contains(&(function.signature.name.clone(), (*id, instruction.clone()))) =>
                        { errors.push(explain(function, *id, instruction, "object-field-read-definition-invalid")); }
                        InvokeOperation::FieldGet { field, .. }
                            if !module.canonical_field_definition(*field).is_some_and(|definition|
                                !definition.is_weak && (definition.declared_type_name.as_deref().is_some_and(
                                    crate::mir::numeric_substrate::is_numeric_integer_type_name)
                                    || (dynamic_field(module, *field) && image.field_reads.contains(
                                        &(function.signature.name.clone(), (*id, instruction.clone())))))) =>
                        {
                            errors.push(error(*id, "field-read-definition-invalid"));
                        }
                        // A declared Text slot (`String`, `String?`) takes a Text tag only
                        // (plus Null when nullable), whatever the value's inferred type is.
                        InvokeOperation::FieldSet { mode, field, .. }
                            if !text_slot_admits(module, *field, mode.stored_value_tag_v1()) =>
                        {
                            errors.push(error(*id, "field-text-slot-tag"));
                        }
                        InvokeOperation::ObjectFieldSet { field, .. }
                            if module.canonical_text_slot(*field).is_some() =>
                        {
                            errors.push(error(*id, "field-text-slot-tag"));
                        }
                        InvokeOperation::FieldSet { mode, field, .. }
                            if module.canonical_field_definition(*field).is_none()
                                || (*mode == crate::mir::instruction::FieldSetModeV1::ExactSlot
                                    && dynamic_field(module, *field))
                                || (*mode != crate::mir::instruction::FieldSetModeV1::ExactSlot
                                    && !(dynamic_field(module, *field) && image.field_writes.contains(
                                        &(function.signature.name.clone(), (*id, instruction.clone()))))) =>
                        {
                            errors.push(error(*id, "field-definition-missing"));
                        }
                        // An object-field store names the field's declared
                        // user class resolved through exact object
                        // membership — the same authority as the release
                        // side, never a name guess. The child must carry a
                        // releasable disposition — plain, owned array, or
                        // owned object fields (nesting is a runtime
                        // property of the emitted teardown call graph, not
                        // a verification bound) — matching the release
                        // side's bound exactly.
                        InvokeOperation::ObjectFieldSet { field, child, .. }
                            if !(module.canonical_object_field_child_v1(*field) == Some(*child) && module
                                .canonical_object_definition(*child)
                                .is_some_and(|definition| {
                                    (definition.destruction_disposition()).supports_static_no_hook()
                                })
                                && module
                                    .canonical_object_definition(field.object())
                                    .is_some_and(|definition| {
                                        definition.destruction_disposition().supports_static_object_fields()
                                    })) =>
                        {
                            errors.push(error(*id, "object-field-set-invalid"));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if !loans.is_empty() {
        errors.push(error(
            crate::mir::BasicBlockId(0),
            "borrowed-source-residual",
        ));
    }
    if !matches!(edge_policy, CatalogedCallEdgePolicyV1::Document) {
        call_edge::check_called_return_kinds(module, &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub(super) fn check_function_with_geometry(
    function: &FunctionVerificationGeometry<'_>,
) -> Result<(), Vec<VerificationError>> {
    check_function_inner(function, None, None, true)
}

/// Module verification already performs the same String lifetime check with
/// its source view. Keep the standalone function entry strict and source-less.
pub(super) fn check_function_structure_in_module(
    module: &crate::mir::MirModule,
    function: &FunctionVerificationGeometry<'_>,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
) -> Result<(), Vec<VerificationError>> {
    check_function_inner(function, Some(module), root, false)
}

fn check_function_inner(
    function: &FunctionVerificationGeometry<'_>,
    module: Option<&crate::mir::MirModule>,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    check_string: bool,
) -> Result<(), Vec<VerificationError>> {
    check_invoke_structure(function, module, root, check_string)?;
    dynamic_materialization::check_carrier_lifetime(function)
        .map_err(|(block, reason)| vec![error(block, reason)])
}

fn check_invoke_structure(
    function: &FunctionVerificationGeometry<'_>,
    module: Option<&crate::mir::MirModule>,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    check_string: bool,
) -> Result<(), Vec<VerificationError>> {
    let has_control = function.blocks.values().any(|block| {
        block.all_instructions().any(MirInstruction::requires_fault_frame_v1)
    });
    let has_text_reads = function.blocks.values().any(|block| {
        block.all_instructions().any(|row| {
            matches!(
                row,
                MirInstruction::StringLength { .. }
                    | MirInstruction::StringIndexOf { .. } | MirInstruction::StringSearch { .. }
                    | MirInstruction::StringCompare { .. }
            )
        })
    });
    let has_null_reads = function.blocks.values().any(|block| {
        block
            .all_instructions()
            .any(null_compare::is_carrier_observation)
    });
    if !has_control && !has_text_reads && !has_null_reads {
        return Ok(());
    }
    let mut errors = function.definition_errors();
    if let Err(mut found) = cfg::check_control_flow(function) {
        errors.append(&mut found);
    }
    if has_null_reads {
        if let Some((block, reason)) = null_compare::structural_failure(function, &errors) {
            errors.push(error(block, reason));
        }
    }
    // Preserve structural-error ordering while reusing the checked SSA image.
    errors.extend(
        function
            .ssa_errors()
            .iter()
            .filter(|e| !matches!(e, VerificationError::MultipleDefinition { .. }))
            .cloned(),
    );
    if has_null_reads && errors.is_empty() {
        if let Err((block, reason)) = null_compare::check_with_geometry(function) {
            errors.push(error(block, reason));
        }
    }
    if has_control {
        check_frame_entry(function, &mut errors);
    }
    // Compute actual edges, not a potentially stale predecessor cache.
    let predecessors = function.actual_predecessors();
    let projections = function.invoke_projections();
    for (id, block) in &function.blocks {
        for instruction in &block.instructions {
            if matches!(
                instruction,
                MirInstruction::Invoke { .. } | MirInstruction::ReturnFault { .. }
            ) {
                errors.push(error(*id, "control-in-instruction-list"));
            }
        }
        if let Some(MirInstruction::Invoke {
            operation,
            normal_landing,
            fault_landing,
            ..
        }) = &block.terminator
        {
            if normal_landing == fault_landing {
                errors.push(error(*id, "identical-landings"));
            }
            // Entry has an implicit incoming execution edge; CFG predecessors
            // alone cannot prove that its result storage was initialized.
            if *normal_landing == function.entry_block || normal_landing == id {
                errors.push(error(*id, "normal-landing-before-invocation"));
            }
            errors.extend(dynamic_materialization::check(function, *id, operation));
            if let InvokeOperation::Birth(call) = operation {
                if call.key.namespace()
                    != hakorune_mir_defs::SameModuleCallableNamespaceV1::BirthConstructor
                    || call.key.arity() as usize != call.arguments.len()
                    || call.receiver == crate::mir::ValueId::INVALID
                    || call.arguments.iter().any(|argument| {
                        matches!(argument,
                        crate::mir::instruction::BirthArgumentV1::Text(text) if !text.is_text())
                    })
                {
                    errors.push(error(*id, "call-result-contract-not-connected"));
                }
            }
            if let InvokeOperation::Call { call, result } = operation {
                if call.dst.is_some() {
                    errors.push(error(*id, "embedded-call-destination"));
                }
                use crate::mir::instruction::InvokeCallResultKind as ResultKind;
                use hakorune_mir_defs::{
                    CanonicalGlobalTargetV1 as Global,
                    CanonicalSameModuleGlobalTargetV1 as SameModule, SameModuleCallableNamespaceV1,
                };
                let valid = match (&call.callee, result) {
                    (Callee::BirthConstructor { .. }, _) => false,
                    (
                        Callee::SameModuleInstance { key, .. },
                        ResultKind::BorrowedNullableHandle {
                            access: crate::mir::instruction::BorrowedResultAccessV1::ReadOnly,
                            support: crate::mir::instruction::BorrowedResultSupportV1::Receiver,
                        },
                    ) => {
                        key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod
                            && key.arity() as usize == call.args.len()
                    }
                    (
                        Callee::SameModuleInstance { key, .. },
                        ResultKind::BorrowedNullableHandle {
                            access: _,
                            support:
                                crate::mir::instruction::BorrowedResultSupportV1::Formal(formal_ordinal),
                        }
                        | ResultKind::MixedHandle { formal_ordinal },
                    ) => {
                        key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod
                            && key.arity() as usize == call.args.len()
                            && *formal_ordinal < key.arity()
                    }
                    (
                        Callee::Global(
                            target @ Global::SameModule(SameModule::StaticBoxMethod { .. }),
                        ),
                        result,
                    ) => call_edge::static_invoke_result_matches(*result, target.arity(), call.args.len()),
                    (
                        Callee::Global(
                            target @ Global::SameModule(SameModule::FreeFunction { .. }),
                        ),
                        ResultKind::I64 | ResultKind::Map | ResultKind::Handle,
                    ) => target
                        .arity()
                        .is_some_and(|arity| arity as usize == call.args.len()),
                    (
                        Callee::SameModuleInstance { key, .. },
                        ResultKind::BorrowedNullableHandle {
                            access:
                                crate::mir::instruction::BorrowedResultAccessV1::LegacyUnqualified,
                            support:
                                crate::mir::instruction::BorrowedResultSupportV1::ReceiverFieldSlot {
                                    field,
                                    key_ordinal,
                                    object,
                                },
                        },
                    ) => {
                        key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod
                            && key.arity() as usize == call.args.len()
                            && *key_ordinal < key.arity()
                            && module.is_some_and(|module| {
                                module.canonical_field_definition(*field).is_some()
                                    && module.canonical_object_definition(*object).is_some()
                            })
                    }
                    (
                        Callee::SameModuleInstance { key, .. },
                        ResultKind::Unit
                        | ResultKind::I64
                        | ResultKind::Bool
                        | ResultKind::Map
                        | ResultKind::Handle
                        | ResultKind::NullableHandle
                        | ResultKind::OwnedString
                        | ResultKind::NullableText
                        | ResultKind::OwnedDynamicCarrier,
                    ) => {
                        key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod
                            && key.arity() as usize == call.args.len()
                    }
                    _ => false,
                };
                if !valid {
                    errors.push(error(*id, "call-result-contract-not-connected"));
                }
            }
            let value_result = operation.normal_result_kind().is_some();
            let count = projections.get(id).map_or(0, |row| row.0);
            if count != usize::from(value_result) {
                errors.push(error(*id, "normal-result-count"));
            }
            if predecessors.get(normal_landing).map(Vec::as_slice) != Some(&[*id]) {
                errors.push(error(*id, "normal-landing-not-exclusive"));
            }
        }
        for (index, instruction) in block.all_instructions().enumerate() {
            let Some((invoke_block, _)) = instruction.invoke_normal_projection() else {
                continue;
            };
            let valid_origin = function.blocks.get(&invoke_block).is_some_and(|origin| {
                matches!(&origin.terminator, Some(MirInstruction::Invoke { normal_landing, .. })
                    if normal_landing == id)
            });
            if !valid_origin {
                errors.push(error(*id, "foreign-normal-result-origin"));
            }
            if index >= block.instructions.len()
                || block.instructions[..index]
                    .iter()
                    .any(|inst| !matches!(inst, MirInstruction::Phi { .. }))
            {
                errors.push(error(*id, "normal-result-not-first"));
            }
        }
    }
    // Never let verify_allow_no_phi make a Fault-edge result use admissible.
    errors.extend_from_slice(function.dominance_errors());
    if check_string {
        if let Err(reason) = string::check_with_geometry(function) {
            errors.push(error(function.entry_block, reason));
        }
    }
    if let Err((block, reason)) = plugin::check(function, projections) {
        errors.push(error(block, reason));
    }
    // A module verify walks owned Arrays in its counted pass, after structure.
    if module.is_none() {
        if let Err(reason) = owned_array::check_without_source(function) {
            errors.push(error(function.entry_block, reason));
        }
    }
    if let Err(reason) = map::check(function, module) {
        errors.push(error(function.entry_block, reason));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The entry definition is the operand sort. Source MirType metadata cannot
/// promote an integer/handle into a frame, and frame residence cannot escape.
fn check_frame_entry(function: &MirFunction, errors: &mut Vec<VerificationError>) {
    let mut frames = Vec::new();
    for (id, block) in &function.blocks {
        for (index, inst) in block.all_instructions().enumerate() {
            if let MirInstruction::FaultFrameEnter { dst, .. } = inst {
                frames.push(*dst);
                if *id != function.entry_block
                    || index >= block.instructions.len()
                    || block.instructions[..index]
                        .iter()
                        .any(|i| !matches!(i, MirInstruction::Phi { .. }))
                {
                    errors.push(error(*id, "frame-entry-position"));
                }
                if function.params.contains(dst) || function.metadata.value_types.contains_key(dst)
                {
                    errors.push(error(*id, "frame-source-value"));
                }
            }
        }
        if block
            .successors_from_terminator()
            .contains(&function.entry_block)
        {
            errors.push(error(*id, "frame-entry-reentered"));
        }
    }
    if frames.len() != 1 {
        errors.push(error(function.entry_block, "frame-entry-count"));
        return;
    }
    let frame = frames[0];
    for (id, block) in &function.blocks {
        for inst in block.all_instructions() {
            let ordinary_uses = match inst {
                MirInstruction::Invoke {
                    operation,
                    fault_frame,
                    ..
                } => {
                    if *fault_frame != frame {
                        errors.push(error(*id, "foreign-frame-operand"));
                    }
                    operation.used_values()
                }
                MirInstruction::ReturnFault { fault_frame } => {
                    if *fault_frame != frame {
                        errors.push(error(*id, "foreign-frame-operand"));
                    }
                    Vec::new()
                }
                _ => inst.used_values(),
            };
            if ordinary_uses.contains(&frame) {
                errors.push(error(*id, "frame-escaped-as-source-value"));
            }
        }
        if block
            .return_env
            .as_ref()
            .is_some_and(|values| values.contains(&frame))
        {
            errors.push(error(*id, "frame-escaped-as-source-value"));
        }
    }
}

/// Default-off: name the function and instruction behind a field-read refusal.
fn explain(
    function: &MirFunction,
    block: BasicBlockId,
    instruction: &MirInstruction,
    reason: &str,
) -> VerificationError {
    if crate::config::env::builder_debug_enabled() {
        eprintln!(
            "[invoke-verify] {reason} function={} block={block:?} instruction={instruction:?}",
            function.signature.name
        );
    }
    error(block, reason)
}
fn error(block: BasicBlockId, reason: &str) -> VerificationError {
    VerificationError::ControlFlowError {
        block,
        reason: format!("[freeze:contract][mir/invoke/{reason}]"),
    }
}

#[cfg(test)]
#[path = "invoke_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "invoke_array_tests.rs"]
mod array_tests;

#[cfg(test)]
#[path = "invoke_map_tests.rs"]
mod map_tests;

#[cfg(test)]
#[path = "invoke_map_view_tests.rs"]
mod map_view_tests;

#[cfg(test)]
#[path = "invoke_call_tests.rs"]
mod call_tests;

/// The original canonical declaration/layout, never a value's inferred MIR type.
fn dynamic_field(
    module: &crate::mir::MirModule,
    field: hakorune_mir_defs::CanonicalFieldRefV1,
) -> bool {
    module.canonical_dynamic_slot_field(field)
        && module
            .canonical_object_definition(field.object())
            .and_then(|definition| definition.runtime_layout())
            .is_some_and(|layout| {
                layout.as_ref().is_ok_and(|layout| {
                    layout
                        .fields
                        .get(field.declaration_ordinal() as usize)
                        .is_some_and(|slot| {
                            slot.slot == field.declaration_ordinal()
                                && slot.storage
                                    == crate::mir::function::TypedObjectFieldStorage::Dynamic
                        })
                })
            })
}

/// Whether a store of `tag` (None: exact slot or Map) fits the field's declared
/// Text slot. A field that is not a Text slot admits everything here; its own
/// rules decide.
fn text_slot_admits(
    module: &crate::mir::MirModule,
    field: hakorune_mir_defs::CanonicalFieldRefV1,
    tag: Option<crate::mir::instruction::DynamicFieldValueTagV1>,
) -> bool {
    use crate::mir::instruction::DynamicFieldValueTagV1 as Tag;
    match module.canonical_text_slot(field) {
        None => true,
        Some(nullable) => {
            matches!(tag, Some(Tag::Text)) || (nullable && matches!(tag, Some(Tag::Null)))
        }
    }
}

/// Selection belongs to the canonical physical program owner, never opcode guessing.
pub(super) fn reject_canonical_legacy_null_comparisons(
    function: &MirFunction,
) -> Result<(), &'static str> {
    null_compare::reject_legacy(function)
}
