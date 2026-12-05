//! Bidirectional final Call coverage, demanded before ordinary result filtering.
//! Metadata selects inspection; original source and finished packets prove it.
use super::*;
use hakorune_mir_defs::PhysicalCallableLaneCarrierV1 as Carrier;
use crate::mir::MirModule;

#[path = "borrowed_call_uses.rs"]
mod borrowed_uses;
#[cfg(test)]
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) use borrowed_uses::verify_original_formal_return;
#[cfg(test)]
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) use borrowed_uses::projection_fixture;

pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn verify_borrowed_call_incoming<
    'module,
>(
    program: &PublishedLifecyclePhysicalProgramV1<'module>,
    module: &MirModule,
) -> Result<
    (
        BTreeMap<
            (usize, crate::mir::BasicBlockId, usize),
            BorrowedCallIncomingV1<'module>,
        >,
        BTreeMap<u32, ClosedBorrowedEntryV1>,
    ),
    String,
> {
    let take_contracts = match program.handoff().root_source() {
        Some(source) => source.take_call_contracts_v1()?,
        None => BTreeMap::new(),
    };
    let mut callees = BTreeMap::new();
    for function in program.functions() {
        let Some(carriers) = function.param_carriers() else {
            continue;
        };
        if !carriers.contains(&Carrier::BorrowedTaggedValue)
            && !function.role().ordinary_target().is_some_and(|key| take_contracts.contains_key(key)) {
            continue;
        }
        if let PublishedLifecyclePhysicalFunctionRoleV1::BirthUnit { abi } = function.role() {
            let source = program.handoff().root_source().ok_or_else(|| fault("borrowed-incoming/source-missing"))?;
            let callee = module.functions.get(function.name()).ok_or_else(|| fault("birth-caller-draft-missing"))?;
            source.validate_birth_text_entry_v1(abi, callee)?;
            continue;
        }
        let key = function
            .role()
            .ordinary_target()
            .ok_or_else(|| fault("borrowed-incoming/nonordinary-carrier"))?;
        if !matches!(
            key.namespace(),
            hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
                | hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
        ) || (key.namespace()
            == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
            && !matches!(
                function.role(),
                PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryI64 { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryText { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryBool { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryDynamicCarrier { .. }
            ))
            || carriers.len() != function.params().len()
            || callees.insert(key, function).is_some()
        {
            return Err(fault("borrowed-incoming/callee-metadata"));
        }
    }
    let Some(source) = program.handoff().root_source() else {
        return if callees.is_empty() {
            Ok((BTreeMap::new(), BTreeMap::new()))
        } else {
            Err(fault("borrowed-incoming/source-missing"))
        };
    };
    // Source-declared entries are complete-empty by contract, so validate
    // their original physical declaration before walking executable calls.
    // This keeps malformed declaration parameters at the declaration gate
    // instead of reporting a downstream call projection mismatch first.
    let callables = program
        .handoff()
        .callables()
        .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
    let declarations = source.borrowed_declaration_keys_v1(callables)?;
    for key in &declarations {
        let owner = callables
            .owner_for_canonical_key(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
        let symbol = module
            .canonical_callable_definition_symbol(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-target"))?;
        let function = module
            .functions
            .get(symbol)
            .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
        source.borrowed_declaration_for_function_v1(owner, key, function)?;
    }
    let mut physical = BTreeMap::new();
    // Inspect every caller and every Call result, including Birth/Unit/Handle.
    for (caller_index, function) in program.functions().iter().enumerate() {
        for block in function.blocks() {
            for instruction in block
                .instructions()
                .iter()
                .copied()
                .chain(std::iter::once(block.terminator()))
            {
                let MirInstruction::Invoke {
                    operation: InvokeOperation::Call { call, result },
                    ..
                } = instruction.instruction()
                else {
                    continue;
                };
                let callee = match &call.callee {
                    Callee::SameModuleInstance { key, .. } => callees.get(key).copied(),
                    Callee::Global(global) => {
                        let mut matching = Vec::new();
                        for (key, function) in &callees {
                            if key.namespace()
                                == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
                                && &key.canonical_global_target_v1()? == global
                            {
                                let symbol = module
                                    .canonical_callable_definition_symbol(key)
                                    .ok_or_else(|| {
                                        fault("borrowed-incoming/static-definition-missing")
                                    })?;
                                if symbol != function.name() {
                                    return Err(fault("borrowed-incoming/static-definition-drift"));
                                }
                                matching.push(*function);
                            }
                        }
                        if matching.len() > 1 {
                            return Err(fault("borrowed-incoming/static-definition-duplicate"));
                        }
                        matching.pop()
                    }
                    _ => None,
                };
                let Some(callee) = callee else {
                    continue;
                };
                // The callee's published role names the one result contract
                // its call sites may carry — scalar transport or the
                // checked-release object transport. `Map` roles remain
                // unadmitted on the borrowed lane.
                let expected = callee.role().ordinary_result()
                    .filter(|result| *result != InvokeCallResultKind::Map)
                    .ok_or_else(|| fault("borrowed-incoming/result-mismatch"))?;
                if *result != expected {
                    return Err(fault("borrowed-incoming/result-mismatch"));
                }
                if physical
                    .insert(
                        (caller_index, block.id(), instruction.index() as usize),
                        (call, result),
                    )
                    .is_some()
                {
                    return Err(fault("borrowed-incoming/physical-coordinate-duplicate"));
                }
            }
        }
    }
    let mut uses = borrowed_uses::BorrowedCallUses::default();
    let mut witnessed = BTreeMap::new();
    let mut owners = BTreeMap::new();
    let mut incoming = BTreeSet::new();
    let mut original = BTreeSet::new();
    source.visit_finalized_borrowed_call_nodes_v1(
        module,
        |packet, arguments, caller, (block, index), copies| {
            uses.receiver(source, packet, arguments, caller, (block, index), copies)?;
            let row = packet;
            let selected_source = packet.selects_borrowed_source(arguments);
            let callee = callees.get(row.target());
            if !selected_source && callee.is_none() {
                return Ok(());
            }
            let Some(callee) = callee else {
                source
                    .borrowed_finalized_call_actuals_v1(packet)?
                    .ok_or_else(|| fault("borrowed-incoming/actuals-missing"))?;
                return Err(fault("borrowed-incoming/callee-carrier-missing"));
            };
            let first_entry = !owners.contains_key(row.target());
            if let Some(previous) = owners.insert(row.target().clone(), row.callee_owner()) {
                if previous != row.callee_owner() {
                    return Err(fault("borrowed-incoming/callee-owner"));
                }
            }
            let callee_function = module
                .functions
                .get(callee.name())
                .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
            let entry = source.borrowed_ordinary_entry_source_for_function_v1(
                row.callee_owner(),
                callee_function,
            )?;
            let values = source.borrowed_ordinary_entry_values_v1(row.callee_owner())?;
            let object_views = source.borrowed_ordinary_formal_object_views_v1(row.callee_owner(), callee_function)?;
            let offset = usize::from(callee.role().has_receiver());
            let carriers = callee.param_carriers().expect("selected borrowed column");
            let takes = take_contracts.get(row.target());
            let take_slots: BTreeSet<_> = takes.into_iter().flat_map(|rows| rows.keys())
                .map(|ordinal| *ordinal as usize + offset).collect();
            let mut selected_slots: BTreeSet<_> = carriers
                .iter()
                .enumerate()
                .filter_map(|(slot, carrier)| {
                    (*carrier == Carrier::BorrowedTaggedValue).then_some(slot)
                })
                .collect();
            if !selected_slots.is_disjoint(&take_slots) { return Err(fault("borrowed-incoming/entry-coverage")); }
            selected_slots.extend(take_slots.iter().copied());
            let mut proven_slots = BTreeSet::new();
            for (ordinal, binding, value) in values.iter() {
                let slot = *ordinal as usize + offset;
                if callee.params().get(slot) != Some(value)
                    || carriers.get(slot) != Some(&if take_slots.contains(&slot) { Carrier::ExistingCallableI64 } else { Carrier::BorrowedTaggedValue })
                {
                    return Err(fault("borrowed-incoming/entry-correspondence"));
                }
                if let Some(object) = takes.and_then(|rows| rows.get(ordinal)) {
                    if object_views.get(binding) != Some(object) {
                        return Err(fault("borrowed-incoming/entry-correspondence"));
                    }
                }
                proven_slots.insert(slot);
            }
            if selected_slots != proven_slots {
                return Err(fault("borrowed-incoming/entry-coverage"));
            }
            for target in entry.incoming_targets() {
                let target = target?;
                if target.target() != row.target() || target.callee_owner() != row.callee_owner() {
                    return Err(fault("borrowed-incoming/source-target"));
                }
                incoming.insert(target.call_site().clone());
            }
            let actuals = source
                .borrowed_finalized_call_actuals_v1(packet)?
                .ok_or_else(|| fault("borrowed-incoming/actuals-missing"))?;
            // Source use admissions are function obligations; incoming actuals
            // and their entry correspondence remain checked on every call.
            if first_entry {
                uses.entry(source, row.callee_owner(), callee_function)?;
            }
            let caller_owner = row.call_site().owner();
            let caller_entry = if source.has_borrowed_ordinary_entry_v1(caller_owner) {
                source.borrowed_ordinary_entry_source_for_function_v1(caller_owner, caller)?;
                source.borrowed_ordinary_entry_values_v1(caller_owner)?
            } else {
                Box::new([])
            };
            let origins = source.borrowed_call_entry_origins_v1(row.call_site(), actuals, &caller_entry)?;
            uses.call(caller, (block, index), copies, &caller_entry, &origins)?;
            uses.guarded_call(row.call_site(), caller, (block, index), origins)?;
            original.insert(row.call_site().clone());
            let mut callers = program
                .functions()
                .iter()
                .enumerate()
                .filter(|(_, function)| function.name() == caller.signature.name);
            let caller_index = callers
                .next()
                .ok_or_else(|| fault("borrowed-incoming/caller-missing"))?
                .0;
            if callers.next().is_some() {
                return Err(fault("borrowed-incoming/caller-duplicate"));
            }
            let coordinate = (caller_index, block, index);
            let published_call = physical
                .get(&coordinate)
                .ok_or_else(|| fault("borrowed-incoming/coordinate-mismatch"))?;
            corroborate_final_call(published_call.0, *published_call.1, caller, (block, index))?;
            let mut computed_operands = BTreeMap::new();
            for actual in actuals {
                if let Some(operand) = packet.borrowed_computed_argument_operand_v1(actual.ordinal,
                    crate::mir::normal_callable_semantic_package::CallValidationContextV1::Finalized(source))? {
                    if !matches!(operand, crate::mir::instruction::StringInvokeOperand::OwnedString(value)
                        | crate::mir::instruction::StringInvokeOperand::NormalInteger(value)
                        if published_call.0.args.get(actual.ordinal as usize) == Some(&value))
                        || computed_operands.insert(actual.ordinal, operand).is_some() {
                        return Err(fault("borrowed-incoming/text-operand"));
                    }
                }
            }
            uses.computed_call(caller, (block, index), actuals, &computed_operands)?;
            if witnessed.insert(coordinate, BorrowedCallIncomingV1 { actuals, computed_operands }).is_some() {
                return Err(fault("borrowed-incoming/coordinate-mismatch"));
            }
            Ok(())
        },
    )?;
    // A complete-empty declaration has no packet and no physical call coordinate.
    // Resolve its original owner independently; real incoming coverage stays exact.
    let mut source_only = Vec::new();
    for (key, callee) in &callees {
        if owners.contains_key(*key) {
            continue;
        }
        if module.canonical_callable_definition_symbol(key) != Some(callee.name()) {
            return Err(fault("borrowed-incoming/declaration-target"));
        }
        if !declarations.contains(*key) {
            source_only.push(*key);
            continue;
        }
        if !callee.role().has_receiver() {
            return Err(fault("borrowed-incoming/declaration-target"));
        }
        let function = module
            .functions
            .get(callee.name())
            .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
        let owner = callables
            .owner_for_canonical_key(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
        if callee.params() != function.params.as_slice()
            || callee.param_carriers() != function.metadata.physical_param_carriers.as_deref()
        {
            return Err(fault("borrowed-incoming/declaration-projection"));
        }
        uses.entry(source, owner, function)?;
        owners.insert((*key).clone(), owner);
    }
    // Physical calls were censused before this source selection. Dropping an
    // uncalled declaration cannot forgive a missing incoming witness.
    for key in source_only { callees.remove(key); }
    if owners.len() != callees.len()
        || incoming != original
        || witnessed.keys().copied().collect::<BTreeSet<_>>() != physical.keys().copied().collect()
    {
        return Err(fault("borrowed-incoming/coverage-mismatch"));
    }
    source.with_owned_field_write_functions_v1(module, |owner, function|
        uses.local_field_writes_entry(source, owner, function))?;
    let object_views = uses.finish(program, module)?;
    Ok((witnessed, object_views))
}

/// Exact consumer boundary: a coordinate alone cannot prove a published Call.
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn corroborate_final_call(
    published: &crate::mir::definitions::MirCall,
    published_result: InvokeCallResultKind,
    caller: &crate::mir::MirFunction,
    (block, index): (crate::mir::BasicBlockId, usize),
) -> Result<(), String> {
    let actual = caller
        .blocks
        .get(&block)
        .and_then(|block| block.all_instructions().nth(index))
        .ok_or_else(|| fault("borrowed-incoming/actual-coordinate-missing"))?;
    if !matches!(actual, MirInstruction::Invoke {
        operation: InvokeOperation::Call { call, result }, ..
    } if call == published && *result == published_result)
    {
        return Err(fault("borrowed-incoming/actual-call-mismatch"));
    }
    Ok(())
}
