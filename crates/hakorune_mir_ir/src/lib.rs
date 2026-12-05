//! Physical instruction vocabulary shared by MIR producers and readers.

mod array;
pub mod call_unified;
mod memop;
mod operands;
mod physical_callable_lane;

pub use array::{
    ArrayElementWriteKind, ArrayElementWriteValueV1, ArrayReadOperationV1, ArrayReadSiteId,
    ArrayWriteProducerKind, ArrayWriteSiteId, WeakFieldWriteSiteId,
};
pub use call_unified::{CallFlags, Callee, CalleeBoxKind, MirCall, TypeCertainty};
pub use memop::{FastMemRegionId, MemOpAccess, MemOpKind};
pub use operands::{DynamicInvocationOperandV1, StringInvokeOperand};
pub use physical_callable_lane::PhysicalCallableLaneCarrierV1;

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
