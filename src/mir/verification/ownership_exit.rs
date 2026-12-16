//! Proven exit violations of ordinary object Homes in a finished module.
//!
//! The one Home walk (`verify_published_object_homes_v1`) runs for each
//! function whose real owner the finished ledger lends, with empty take
//! tables. Those tables are exact only for a Home that nothing can hand on:
//! a held Home is a violation only when it and its one Copy are used solely
//! to publish it (its own Birth receiver) or to end it. Any other use, any
//! other walk error and every function without a lent owner stays as the
//! existing unconfirmed report.

use super::ownership_coverage::ExitOwnershipRowsV1;
use crate::mir::instruction::InvokeOperation;
use crate::mir::ownership_ssa::{contains_counted_box_v1, verify_published_object_homes_v1, OwnershipSsaErrorV1};
use crate::mir::verification_types::VerificationError;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, MirModule, ValueId};
use std::collections::BTreeMap;

pub(in crate::mir) fn proven_object_exit_violations(
    module: &MirModule,
    rows: &ExitOwnershipRowsV1,
) -> Result<(), Vec<VerificationError>> {
    let mut errors = Vec::new();
    for (symbol, row) in rows {
        let Some(function) = module.functions.get(symbol) else { continue };
        // Counted functions are proved by the final counted pass.
        if contains_counted_box_v1(function) {
            continue;
        }
        let walked = verify_published_object_homes_v1(function, row.owner, &BTreeMap::new(), &BTreeMap::new(), None);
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

/// The NewBox block of the Home `value` names, when no use of the Home or its
/// one Copy can transfer it: its own Birth receiver, the Copy and its ends.
fn unhanded_home_v1(function: &MirFunction, value: ValueId) -> Option<BasicBlockId> {
    let copy_source = |dst: ValueId| function.blocks.values().flat_map(|block| &block.instructions)
        .find_map(|row| match row { MirInstruction::Copy { dst: copied, src } if *copied == dst => Some(*src), _ => None });
    let home = copy_source(value).unwrap_or(value);
    let acquired = function.blocks.values().flat_map(|block| &block.instructions).find_map(|row| match row {
        MirInstruction::InvokeNormalResult { invoke_block, dst } if *dst == home => Some(*invoke_block),
        _ => None,
    })?;
    if !matches!(function.blocks.get(&acquired)?.terminator,
        Some(MirInstruction::Invoke { operation: InvokeOperation::NewBox { .. }, .. })) {
        return None;
    }
    let mut family = vec![home];
    family.extend(function.blocks.values().flat_map(|block| &block.instructions).filter_map(|row| match row {
        MirInstruction::Copy { dst, src } if *src == home => Some(*dst),
        _ => None,
    }));
    if family.len() > 2 {
        return None;
    }
    let held = |used: &ValueId| family.contains(used);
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
    Some(acquired)
}
