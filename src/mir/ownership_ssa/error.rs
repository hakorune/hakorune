use super::model::MirOwnershipKindV1;
use crate::mir::{BasicBlockId, ValueId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OwnershipSsaErrorV1 {
    InvalidCountedCfg { block: BasicBlockId },
    InvalidCountedSlot { block: BasicBlockId, value: ValueId },
    InvalidAcquisition { block: BasicBlockId },
    InvalidSourceAlias { value: ValueId },
    UnsupportedManagedInstruction { block: BasicBlockId },
    InvalidObjectLifecycle { block: BasicBlockId, value: ValueId },
    InvalidSharedLifecycle { block: BasicBlockId, value: ValueId },
    InvalidSharedCfg { block: BasicBlockId },
    /// A failed path acquires, returns normally, or a healthy path faults out.
    InvalidFaultPath { block: BasicBlockId },
    ParameterArity {
        expected: usize,
        actual: usize,
    },
    UnreachableBlock {
        block: BasicBlockId,
    },
    EdgeArgumentsForbidden {
        source: BasicBlockId,
        target: BasicBlockId,
    },
    UnknownValueKind {
        value: ValueId,
    },
    PhiKindMismatch {
        block: BasicBlockId,
        dst: ValueId,
    },
    BorrowedPhiForbidden {
        block: BasicBlockId,
        dst: ValueId,
    },
    BorrowedReturnForbidden {
        block: BasicBlockId,
        value: ValueId,
    },
    ResultOwnershipMismatch {
        block: BasicBlockId,
    },
    CopyOwnedSourceNotStrong {
        block: BasicBlockId,
        value: ValueId,
    },
    DestroyRequiresOwned {
        block: BasicBlockId,
        value: ValueId,
    },
    CopyOnOwned {
        block: BasicBlockId,
        value: ValueId,
    },
    OwnedUseAfterConsume {
        block: BasicBlockId,
        value: ValueId,
    },
    DuplicateConsumeOnEdge {
        source: BasicBlockId,
        target: BasicBlockId,
        value: ValueId,
    },
    PhiInputMissing {
        source: BasicBlockId,
        target: BasicBlockId,
        dst: ValueId,
    },
    PhiPredecessorMismatch {
        block: BasicBlockId,
        dst: ValueId,
    },
    ManagedCallOwnershipUnsupported {
        block: BasicBlockId,
    },
    LiveSetMismatch {
        block: BasicBlockId,
    },
    MissingDispositionAtExit {
        block: BasicBlockId,
        values: Box<[ValueId]>,
    },
    OwnedDestinationAlreadyLive {
        block: BasicBlockId,
        value: ValueId,
    },
    KindConflict {
        value: ValueId,
        first: MirOwnershipKindV1,
        second: MirOwnershipKindV1,
    },
}

impl OwnershipSsaErrorV1 {
    /// The block a diagnostic points at; the source block of an edge.
    pub(crate) fn block(&self) -> Option<BasicBlockId> {
        use OwnershipSsaErrorV1 as E;
        match self {
            E::InvalidCountedCfg { block } | E::InvalidCountedSlot { block, .. }
            | E::InvalidAcquisition { block } | E::UnsupportedManagedInstruction { block }
            | E::InvalidObjectLifecycle { block, .. } | E::InvalidSharedLifecycle { block, .. }
            | E::InvalidSharedCfg { block } | E::InvalidFaultPath { block }
            | E::UnreachableBlock { block } | E::PhiKindMismatch { block, .. }
            | E::BorrowedPhiForbidden { block, .. } | E::BorrowedReturnForbidden { block, .. }
            | E::ResultOwnershipMismatch { block } | E::CopyOwnedSourceNotStrong { block, .. }
            | E::DestroyRequiresOwned { block, .. } | E::CopyOnOwned { block, .. }
            | E::OwnedUseAfterConsume { block, .. } | E::PhiPredecessorMismatch { block, .. }
            | E::ManagedCallOwnershipUnsupported { block } | E::LiveSetMismatch { block }
            | E::MissingDispositionAtExit { block, .. } | E::OwnedDestinationAlreadyLive { block, .. } => Some(*block),
            E::EdgeArgumentsForbidden { source, .. } | E::DuplicateConsumeOnEdge { source, .. }
            | E::PhiInputMissing { source, .. } => Some(*source),
            E::InvalidSourceAlias { .. } | E::ParameterArity { .. } | E::UnknownValueKind { .. }
            | E::KindConflict { .. } => None,
        }
    }
}
