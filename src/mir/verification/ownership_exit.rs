//! Proven exit violations of ordinary object Homes in a finished module.
//!
//! The one Home walk (`verify_published_object_homes_v1`) runs for each
//! function whose real owner the finished ledger lends. The finished Birth
//! take table rides on the same row: a function receives it only when every
//! Birth it invokes has a row there, so a Birth moves its object actuals on
//! its Normal edge alone. Ordinary call takes stay empty, and the module is
//! lent only after its own source-bound String check passed. A held Home is
//! a violation only when it and its one Copy are used solely to publish it
//! (its own Birth receiver) or to end it. Any other use, any other walk
//! result and every function without a lent owner stays as the existing
//! unconfirmed report.

use super::ownership_coverage::ExitOwnershipRowsV1;
use crate::mir::instruction::InvokeOperation;
use crate::mir::ownership_ssa::{contains_counted_box_v1, verify_published_object_homes_v1, OwnershipSsaErrorV1};
use crate::mir::verification_types::VerificationError;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, MirModule, ValueId};
use std::collections::BTreeMap;

pub(in crate::mir) fn proven_object_exit_violations(
    module: &MirModule,
    rows: &ExitOwnershipRowsV1,
    string_verified: bool,
) -> Result<(), Vec<VerificationError>> {
    let mut errors = Vec::new();
    let (no_births, no_calls) = (BTreeMap::new(), BTreeMap::new());
    for (symbol, row) in rows {
        let Some(function) = module.functions.get(symbol) else { continue };
        // Counted functions are proved by the final counted pass.
        if contains_counted_box_v1(function) {
            continue;
        }
        let births = row.birth_takes.as_ref().filter(|table| {
            function.blocks.values().filter_map(|block| match &block.terminator {
                Some(MirInstruction::Invoke { operation: InvokeOperation::Birth(call), .. }) => Some(&call.key),
                _ => None,
            }).all(|key| table.contains_key(key))
        });
        let walked = verify_published_object_homes_v1(
            function, row.owner, births.unwrap_or(&no_births), &no_calls, string_verified.then_some(module));
        if crate::config::env::builder_debug_enabled() {
            // Default-off reach record: the same walk with VR-2a's empty
            // tables, and each Birth's taken ordinals against its actuals.
            let before = verify_published_object_homes_v1(function, row.owner, &no_births, &no_calls, None);
            let actuals: Vec<String> = function.blocks.values().filter_map(|block| match &block.terminator {
                Some(MirInstruction::Invoke { operation: InvokeOperation::Birth(call), .. }) => Some(format!("{}:{:?}<-{:?}",
                    call.key.owner(), row.birth_takes.as_ref().and_then(|table| table.get(&call.key)),
                    call.arguments.iter().map(|argument| argument.value()).collect::<Vec<_>>())),
                _ => None,
            }).collect();
            eprintln!("[ownership-exit] function={symbol} birth_takes={} module={} before={before:?} walk={walked:?} births={actuals:?}",
                match (&row.birth_takes, births) {
                    (None, _) => "not-collected",
                    (Some(_), None) => "uncovered-birth",
                    (Some(_), Some(_)) => "issued",
                },
                if string_verified { "lent" } else { "none" });
        }
        let Err(OwnershipSsaErrorV1::MissingDispositionAtExit { block, values }) = walked else { continue };
        let fault = match function.blocks.get(&block).and_then(|exit| exit.terminator.as_ref()) {
            Some(MirInstruction::Return { .. }) => false,
            Some(MirInstruction::ReturnFault { .. }) => true,
            _ => continue,
        };
        let Some(proven) = values.iter().map(|value| unhanded_home_v1(function, *value).map(|acquired| (*value, acquired)))
            .collect::<Option<Vec<_>>>() else { continue };
        errors.extend(proven.into_iter().map(|(value, acquired)| VerificationError::ProvenOwnershipViolation {
            function: symbol.clone(),
            value,
            acquired,
            exit: block,
            fault,
            reason: "missing-disposition-at-exit",
        }));
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// The NewBox block of the Home `value` names, when no use of the Home or a
/// Copy of it can transfer it: its own Birth receiver, the Copy and its
/// Ends. The walk already refuses a Home with more than one Copy. The
/// existing definition index names each value's defining row.
fn unhanded_home_v1(function: &MirFunction, value: ValueId) -> Option<BasicBlockId> {
    let definitions = crate::mir::value_origin::build_value_def_map(function);
    let defined = |value: ValueId| {
        let (block, index) = definitions.get(&value)?;
        function.blocks.get(block)?.instructions.get(*index)
    };
    let home = match defined(value)? {
        MirInstruction::Copy { src, .. } => *src,
        _ => value,
    };
    let Some(MirInstruction::InvokeNormalResult { invoke_block, .. }) = defined(home) else {
        return None;
    };
    if !matches!(function.blocks.get(invoke_block)?.terminator,
        Some(MirInstruction::Invoke { operation: InvokeOperation::NewBox { .. }, .. })) {
        return None;
    }
    let held = |used: &ValueId| *used == home
        || matches!(defined(*used), Some(MirInstruction::Copy { src, .. }) if *src == home);
    for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
        let allowed = match row {
            MirInstruction::Copy { src, .. } => *src == home,
            MirInstruction::Invoke { operation, .. } => match operation {
                InvokeOperation::Birth(call) => !call.arguments.iter().filter_map(|argument| argument.value()).any(|used| held(&used)),
                InvokeOperation::HomeRelease { .. } | InvokeOperation::HomeReleaseIfLive { .. }
                | InvokeOperation::ObjectEndIfOwned { .. } | InvokeOperation::ReclaimUnpublished { .. } => true,
                _ => false,
            },
            _ => false,
        };
        if !allowed && row.used_values().iter().any(held) {
            return None;
        }
    }
    Some(*invoke_block)
}
