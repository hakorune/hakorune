//! A root that hands no ownership across its boundary can prove its counted
//! Array Homes from the published MIR alone. This module alone issues that
//! proof; the Home walk itself is the one shared with the source entry.

use super::error::OwnershipSsaErrorV1 as Error;
use super::model::OwnershipFunctionOwnerV1;
use super::published_homes::{verify_homes, PublishedHomeVerdictV1};
use crate::mir::instruction::{CountedBoxInvokeOperation, CountedBoxTargetV1, InvokeOperation};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction};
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
    let closed = function.has_nullary_i64_signature()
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
    Ok(verdict)
}

fn local_array_operation(operation: &InvokeOperation) -> bool {
    operation.counted_container_new_target() == Some(CountedBoxTargetV1::Array)
        || matches!(operation, InvokeOperation::CountedBox(counted)
            if counted.target() == CountedBoxTargetV1::Array)
}

/// The closed root's Fault polarity, carried by the one Home walk. A Fault
/// edge enters the failed state for the rest of the path: cleanup still runs,
/// but nothing is acquired and the only exit is `return_fault`; a path that
/// never faulted cannot leave through `return_fault`. The first violation is
/// reported only after the walk found no ownership error, as before.
#[derive(Default)]
pub(super) struct ClosedFaultPolarityV1 {
    failed: BTreeMap<BasicBlockId, bool>,
    violation: Option<BasicBlockId>,
}

impl ClosedFaultPolarityV1 {
    pub(super) fn for_owner(owner: OwnershipFunctionOwnerV1, entry: BasicBlockId) -> Option<Self> {
        matches!(owner, OwnershipFunctionOwnerV1::ClosedArrayRoot(_))
            .then(|| Self { failed: BTreeMap::from([(entry, false)]), violation: None })
    }

    /// Check one block's exit and record the failed state it hands each
    /// successor. A block reached both failed and healthy is a violation at
    /// that block.
    pub(super) fn leave(&mut self, block: BasicBlockId, body: &crate::mir::BasicBlock) {
        let failed = self.failed.get(&block).copied().unwrap_or(false);
        let edges = match &body.terminator {
            Some(MirInstruction::Invoke { operation, normal_landing, fault_landing, .. }) => {
                if failed
                    && (operation.counted_container_new_target().is_some()
                        || matches!(operation,
                            InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain { .. })))
                {
                    return self.reject(block);
                }
                vec![(*normal_landing, failed), (*fault_landing, true)]
            }
            Some(MirInstruction::Return { .. }) if failed => return self.reject(block),
            Some(MirInstruction::ReturnFault { .. }) if !failed => return self.reject(block),
            Some(_) => body.successors_from_terminator().into_iter().map(|target| (target, failed)).collect(),
            None => return self.reject(block),
        };
        for (target, state) in edges {
            match self.failed.get(&target) {
                Some(previous) if *previous != state => return self.reject(target),
                Some(_) => {}
                None => {
                    self.failed.insert(target, state);
                }
            }
        }
    }

    fn reject(&mut self, block: BasicBlockId) {
        self.violation.get_or_insert(block);
    }

    pub(super) fn finish(self) -> Result<(), Error> {
        self.violation.map_or(Ok(()), |block| Err(Error::InvalidFaultPath { block }))
    }
}
