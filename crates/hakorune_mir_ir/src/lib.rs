//! Physical instruction vocabulary shared by MIR producers and readers.

mod array;
mod memop;
mod operands;

pub use array::{
    ArrayElementWriteKind, ArrayElementWriteValueV1, ArrayReadOperationV1, ArrayReadSiteId,
    ArrayWriteProducerKind, ArrayWriteSiteId, WeakFieldWriteSiteId,
};
pub use memop::{FastMemRegionId, MemOpAccess, MemOpKind};
pub use operands::{DynamicInvocationOperandV1, StringInvokeOperand};

/// Stable identifier for externalized closure bodies in module metadata.
pub type ClosureBodyId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalContractWriteKind {
    Init,
    Reassign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordValueBoundaryKind {
    Construct,
    WithUpdate,
}
