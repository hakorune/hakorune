//! Finalization-owned lifecycle admission before the artifact consumer callback.
//!
//! Consumes existing published identity and handoff only; no source meaning is
//! issued here. The callback borrows the selected profile from finalization.

use super::published_backend_view::{
    is_lifecycle_instruction, PublishedMirBackendView,
    PublishedObjectStorageProfileV1,
};
use crate::mir::normal_callable_semantic_package::BirthAbiHandoffV1;
use crate::mir::{Callee, MirFunction, MirInstruction, MirModule, ValueId};
use hakorune_mir_defs::SameModuleCallableNamespaceV1;
use std::collections::BTreeSet;

/// Gate and contract together, as the selected V4 route admits a view.
#[cfg(test)]
pub(super) fn admit_lifecycle<'module>(
    view: PublishedMirBackendView<'module>,
    profile: &'module PublishedObjectStorageProfileV1,
) -> Result<PublishedMirBackendView<'module>, String> {
    admit_lifecycle_gate(&view)?;
    admit_lifecycle_contract(view, profile).map_err(String::from)
}

/// The selection gate of lifecycle admission: the view must be a lifecycle
/// candidate. The contract itself is admitted once, by the whole-program Fit.
pub(super) fn admit_lifecycle_gate(view: &PublishedMirBackendView<'_>) -> Result<(), String> {
    if view.retained_script_array().is_some() {
        return Err(fault("script-root-not-callable"));
    }
    if !view.is_lifecycle_admission_candidate_v1()
        || view.has_non_lifecycle_unsupported
    {
        return Err(fault("candidate-unavailable"));
    }
    Ok(())
}

/// The lifecycle contract of a whole program, apart from whether selection
/// made it a candidate: retained root result, sealed call membership and the
/// Birth catalog. Selection and the whole-program Fit both read it.
pub(super) fn admit_lifecycle_contract<'module>(
    mut view: PublishedMirBackendView<'module>,
    profile: &'module PublishedObjectStorageProfileV1,
) -> Result<PublishedMirBackendView<'module>, super::whole_program_fit::FitRefusalV1> {
    use super::whole_program_fit::{FitGapV1, FitRefusalV1, FitSiteV1};
    // The retained root is an optional process-entry input, not the membership
    // authority. Ordinary membership comes from sealed call edges across the
    // module; artifact issuance keeps its own entry contract.
    let root_name = view
        .retained_root()
        .map(|root| root.signature.name.as_str());
    let retained_births = view.retained_birth_abi().unwrap_or_default();
    view.retain_program_dispatch_v1()?;
    let mut ordinary_names = ordinary_call_names(view.module())?;
    ordinary_names.extend(view.dynamic_provider_keys_v1().map(|key| key.mir_symbol_projection()));
    ordinary_names.extend(
        view.retained_borrowed_participants_v1()?
            .keys()
            .map(|key| key.mir_symbol_projection()),
    );
    let result_is_retained = matches!(
        view.retained_root_result()?,
        Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { .. }
            | crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::UnitReturn { .. }
            | crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::ObjectReturn { .. })
    );
    if let (Some(root), false) = (root_name, result_is_retained) {
        // A root source whose exits have no V4 result shape never asked for
        // the V4 result contract; a promised root without its source lost it.
        return Err(match view.retained_root_source() {
            Some(_) => FitRefusalV1::Outside {
                gap: FitGapV1 {
                    site: FitSiteV1 { function: root.to_owned(), block: None, instruction_index: None },
                    requirement: "root-result-abi",
                },
                refusal: fault("retained-root-result-missing"),
            },
            None => FitRefusalV1::Broken(fault("retained-root-result-missing")),
        });
    }
    validate_functions(view.module(), root_name, retained_births, &ordinary_names)?;
    view.lifecycle_storage_profile = Some(profile);
    Ok(view)
}

/// Ordinary membership is every sealed `Call` edge target in the module, not
/// just the retained root's direct calls. A `Map`, `Handle` or `NullableHandle` result
/// edge carries the same membership authority as `I64`; artifact issuance
/// keeps deciding which callers actually serialize rows.
fn ordinary_call_names(module: &MirModule) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    for function in module.functions.values() {
        for instruction in function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
        {
            let Some((call, _)) = super::published_backend_view::ordinary_call_site_v1(instruction) else {
                continue;
            };
            let key = super::published_backend_view::ordinary_callable_key(&call.callee)?;
            names.insert(key.mir_symbol_projection());
        }
    }
    Ok(names)
}

// Preserve namespace validation before call validation. Return-only retained
// Birth functions participated in the former appended rows and remain checked.
fn validate_functions(
    module: &MirModule,
    root_name: Option<&str>,
    retained_births: &[BirthAbiHandoffV1],
    ordinary_names: &BTreeSet<String>,
) -> Result<(), String> {
    for (name, function) in &module.functions {
        if root_name != Some(name.as_str()) && has_lifecycle(function) {
            if ordinary_names.contains(name) {
                continue;
            }
            validate_birth_function(module, name, function)?;
        }
    }
    for (name, function) in &module.functions {
        if root_name == Some(name.as_str()) || has_lifecycle(function) {
            continue;
        }
        let retained = module
            .canonical_callable_definitions
            .iter()
            .any(|(key, symbol)| {
                symbol == name && retained_births.iter().any(|birth| birth.target() == key)
            });
        if retained
            && function.blocks.values().any(|block| {
                block
                    .all_instructions()
                    .any(|instruction| matches!(instruction, MirInstruction::Return { .. }))
            })
        {
            validate_birth_function(module, name, function)?;
        }
    }
    for function in module.functions.values() {
        for instruction in function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
        {
            let MirInstruction::Call(call) = instruction else {
                continue;
            };
            let Callee::BirthConstructor { key, receiver } = &call.callee else {
                continue;
            };
            if *receiver == ValueId::INVALID
                || key.namespace() != SameModuleCallableNamespaceV1::BirthConstructor
                || module.canonical_callable_definition_symbol(key).is_none()
            {
                return Err(fault("birth-call-drift"));
            }
        }
    }
    Ok(())
}

fn has_lifecycle(function: &MirFunction) -> bool {
    function
        .blocks
        .values()
        .any(|block| block.all_instructions().any(is_lifecycle_instruction))
}

fn validate_birth_function(
    module: &MirModule,
    name: &str,
    function: &MirFunction,
) -> Result<(), String> {
    let Some((key, _)) = module
        .canonical_callable_definitions
        .iter()
        .find(|(_, symbol)| symbol.as_str() == name)
    else {
        return Err(fault("function-not-cataloged"));
    };
    if key.namespace() != SameModuleCallableNamespaceV1::BirthConstructor
        || function.signature.name != key.mir_symbol_projection()
    {
        return Err(fault("function-not-birth"));
    }
    Ok(())
}

pub(super) fn fault(reason: &str) -> String {
    format!("[freeze:contract][published-lifecycle/admission-{reason}]")
}

#[cfg(test)]
#[path = "lifecycle_admission_tests.rs"]
mod tests;
