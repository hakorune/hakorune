//! A root that hands no ownership across its boundary can prove its counted
//! Array Homes from the published MIR alone. This module alone issues that
//! proof; the Home walk itself is the one shared with the source entry.

use super::error::OwnershipSsaErrorV1 as Error;
use super::model::OwnershipFunctionOwnerV1;
use super::published_homes::{verify_homes, PublishedHomeVerdictV1};
use crate::mir::instruction::{CountedBoxInvokeOperation, CountedBoxTargetV1, InvokeOperation};
use crate::mir::{MirFunction, MirInstruction, MirType};
use std::collections::BTreeMap;

/// Issued only by `verify_closed_array_homes`, after the closed conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ClosedArrayRootV1(());

/// No parameters, an i64 result, no external declarations or placement
/// dependency, and local direct counted Arrays as the only managed values.
/// Nothing here reads the source module or a source owner.
pub(crate) fn verify_closed_array_homes(
    function: &MirFunction,
) -> Result<PublishedHomeVerdictV1, Error> {
    if !super::contains_counted_box_v1(function) {
        return Ok(PublishedHomeVerdictV1::NoHomes);
    }
    let closed = function.params.is_empty()
        && function.signature.params.is_empty()
        && function.signature.return_type == MirType::Integer
        && function.metadata.physical_param_carriers.as_deref().is_none_or(<[_]>::is_empty)
        && function.blocks.values().flat_map(|block| block.all_instructions()).all(|row| match row {
            MirInstruction::Invoke { operation, .. } => local_array_operation(operation),
            MirInstruction::ObjectFieldGet { .. }
            | MirInstruction::CopyOwned { .. }
            | MirInstruction::DestroyOwned { .. } => false,
            _ => true,
        });
    if !closed {
        return Err(Error::UnsupportedManagedInstruction { block: function.entry_block });
    }
    let owner = OwnershipFunctionOwnerV1::ClosedArrayRoot(ClosedArrayRootV1(()));
    let (verdict, _) = verify_homes(function, owner, &BTreeMap::new(), &BTreeMap::new(), None)?;
    verify_fault_paths(function)?;
    Ok(verdict)
}

fn local_array_operation(operation: &InvokeOperation) -> bool {
    operation.counted_container_new_target() == Some(CountedBoxTargetV1::Array)
        || matches!(operation, InvokeOperation::CountedBox(counted)
            if counted.target() == CountedBoxTargetV1::Array)
}

/// A Fault edge enters the failed state for the rest of the path. Cleanup
/// still runs, but nothing is acquired and the only exit is `return_fault`;
/// a path that never faulted cannot leave through `return_fault`.
fn verify_fault_paths(function: &MirFunction) -> Result<(), Error> {
    let mut states = BTreeMap::from([(function.entry_block, false)]);
    let mut pending = vec![function.entry_block];
    while let Some(block) = pending.pop() {
        let faulted = states[&block];
        let invalid = || Error::InvalidFaultPath { block };
        let body = function.blocks.get(&block).ok_or_else(invalid)?;
        let edges = match &body.terminator {
            Some(MirInstruction::Invoke { operation, normal_landing, fault_landing, .. }) => {
                if faulted
                    && (operation.counted_container_new_target().is_some()
                        || matches!(operation,
                            InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain { .. })))
                {
                    return Err(invalid());
                }
                vec![(*normal_landing, faulted), (*fault_landing, true)]
            }
            Some(MirInstruction::Return { .. }) if faulted => return Err(invalid()),
            Some(MirInstruction::ReturnFault { .. }) if !faulted => return Err(invalid()),
            Some(_) => body
                .successors_from_terminator()
                .into_iter()
                .map(|target| (target, faulted))
                .collect(),
            None => return Err(invalid()),
        };
        for (target, state) in edges {
            match states.get(&target) {
                Some(previous) if *previous != state => {
                    return Err(Error::InvalidFaultPath { block: target })
                }
                Some(_) => {}
                None => {
                    states.insert(target, state);
                    pending.push(target);
                }
            }
        }
    }
    Ok(())
}
