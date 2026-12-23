//! A function that hands no ownership across its boundary can prove its
//! Homes from the published MIR alone: a root's local counted Arrays, or the
//! local user boxes a function allocates, births and ends itself. This module
//! alone issues those proofs; the Home walk itself is the one shared with the
//! source entry.

use super::error::OwnershipSsaErrorV1 as Error;
use super::model::OwnershipFunctionOwnerV1;
use super::published_homes::{verify_homes, PublishedHomeVerdictV1};
use crate::mir::instruction::{
    CountedBoxInvokeOperation, CountedBoxTargetV1, InvokeOperation, StringInvokeOperand,
    StringInvokeOperation, ArrayElementWriteValueV1,
};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, MirType};
use std::collections::BTreeMap;

/// Issued only by `verify_closed_homes`, after the closed Array conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ClosedArrayRootV1(());

/// Issued only by `verify_closed_homes`, after the closed box conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ClosedBoxRootV1(());

/// Counted Arrays: scalar parameters, an i64 or Void result, no external declarations or
/// placement dependency, and local direct counted Arrays as the only managed
/// values (a print of a scalar or static text manages none). User boxes: see `verify_closed_boxes`, which reads the carrier
/// list its caller checked (a document's list never reaches the function's
/// metadata). Nothing here reads the source module or a source owner.
pub(crate) fn verify_closed_homes(
    function: &MirFunction,
    carriers: Option<&[hakorune_mir_ir::PhysicalCallableLaneCarrierV1]>,
) -> Result<PublishedHomeVerdictV1, Error> {
    if !super::contains_counted_box_v1(function) {
        return verify_closed_boxes(function, carriers);
    }
    // Scalar parameters carry no Home across the boundary, as for boxes.
    let closed = function.signature.params.iter().all(|ty| matches!(ty, MirType::Integer | MirType::Bool))
        && matches!(function.signature.return_type, MirType::Integer | MirType::Void)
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

/// A function with any box lifecycle step must allocate its own boxes and
/// end them on every exit: scalar parameters and result, no tagged carrier,
/// only allocation, Birth, release, reclaim and scalar calls, and no take
/// (empty transfer tables). A release or Birth without an allocation is
/// refused here, since the walk sees no Home to check it against. The walk
/// then starts every allocation unpublished: only the Normal edge of the
/// Birth on that same Home publishes it, so dropping the Birth leaves the
/// release unpublished, and nothing but `Verified` passes.
fn verify_closed_boxes(
    function: &MirFunction,
    carriers: Option<&[hakorune_mir_ir::PhysicalCallableLaneCarrierV1]>,
) -> Result<PublishedHomeVerdictV1, Error> {
    let operations = || function.blocks.values().filter_map(|block| match &block.terminator {
        Some(MirInstruction::Invoke { operation, .. }) => Some(operation),
        _ => None,
    });
    let lifecycle = |operation: &InvokeOperation| matches!(operation,
        InvokeOperation::NewBox { .. } | InvokeOperation::Birth(_)
            | InvokeOperation::HomeRelease { .. } | InvokeOperation::ReclaimUnpublished { .. });
    if !operations().any(lifecycle) {
        return Ok(PublishedHomeVerdictV1::NoHomes);
    }
    let scalar = |ty: &MirType| matches!(ty, MirType::Integer | MirType::Bool);
    let closed = function.signature.params.iter().all(scalar)
        && (scalar(&function.signature.return_type) || function.signature.return_type == MirType::Void)
        && carriers.is_none_or(<[_]>::is_empty)
        && operations().any(|operation| matches!(operation, InvokeOperation::NewBox { .. }))
        && operations().all(|operation| lifecycle(operation) || matches!(operation, InvokeOperation::Call { .. }))
        && function.blocks.values().flat_map(|block| &block.instructions).all(|row| !matches!(row,
            MirInstruction::ObjectFieldGet { .. } | MirInstruction::CopyOwned { .. } | MirInstruction::DestroyOwned { .. }));
    if !closed {
        return Err(Error::UnsupportedManagedInstruction { block: function.entry_block });
    }
    let owner = OwnershipFunctionOwnerV1::ClosedBoxRoot(ClosedBoxRootV1(()));
    match verify_homes(function, owner, &BTreeMap::new(), &BTreeMap::new(), None)? {
        (PublishedHomeVerdictV1::Verified, _) => Ok(PublishedHomeVerdictV1::Verified),
        _ => Err(Error::UnsupportedManagedInstruction { block: function.entry_block }),
    }
}

fn local_array_operation(operation: &InvokeOperation) -> bool {
    operation.counted_container_new_target() == Some(CountedBoxTargetV1::Array)
        || matches!(operation, InvokeOperation::CountedBox(counted)
            if counted.target() == CountedBoxTargetV1::Array)
        // A checked element write of an I64 or a static Text borrows its
        // Array: the shared walk checks that the receiver is a live, published
        // local Array. A static Text is no managed value.
        || matches!(operation, InvokeOperation::ArrayElementWrite { kind, producer, index, value, .. }
            if (value.scalar().is_some() || matches!(value,
                    ArrayElementWriteValueV1::Text(StringInvokeOperand::StaticText { .. })
                        | ArrayElementWriteValueV1::Bool(_) | ArrayElementWriteValueV1::Null(_)
                        | ArrayElementWriteValueV1::F64(_)))
                && value.valid_for(*kind, *producer, *index))
        || matches!(operation, InvokeOperation::String(StringInvokeOperation::Print { value })
            if unmanaged_print_operand(value))
}

/// A print of a scalar or static text holds no managed value.
fn unmanaged_print_operand(value: &StringInvokeOperand) -> bool {
    matches!(value, StringInvokeOperand::NormalInteger(_) | StringInvokeOperand::NormalBool(_)
        | StringInvokeOperand::NormalFloat(_) | StringInvokeOperand::StaticText { .. })
}

/// A closed root's Fault polarity, carried by the one Home walk. A Fault
/// edge enters the failed state for the rest of the path, cleanup's Normal
/// edges included: cleanup still runs, but nothing is acquired (no Array,
/// retain or box allocation) and the only exit is `return_fault`; a path that
/// never faulted cannot leave through `return_fault`. The first violation is
/// reported only after the walk found no ownership error, as before.
#[derive(Default)]
pub(super) struct ClosedFaultPolarityV1 {
    failed: BTreeMap<BasicBlockId, bool>,
    violation: Option<BasicBlockId>,
}

impl ClosedFaultPolarityV1 {
    pub(super) fn for_owner(owner: OwnershipFunctionOwnerV1, entry: BasicBlockId) -> Option<Self> {
        owner.is_closed().then(|| Self { failed: BTreeMap::from([(entry, false)]), violation: None })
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
                        || matches!(operation, InvokeOperation::NewBox { .. }
                            | InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain { .. })))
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
