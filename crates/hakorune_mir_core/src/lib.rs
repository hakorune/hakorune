pub mod basic_block_id;
pub mod binding_id;
pub mod control_ids;
pub mod edge_args;
pub mod effect;
pub mod local_slot_id;
pub mod types;
pub mod value_id;
pub mod value_kind;

pub use basic_block_id::{BasicBlockId, BasicBlockIdGenerator};
pub use binding_id::BindingId;
pub use control_ids::{ContinueEdgeId, ExitEdgeId, LoopId};
pub use edge_args::{EdgeArgs, JumpArgsLayout};
pub use effect::{Effect, EffectMask};
pub use local_slot_id::LocalSlotId;
pub use types::{
    BarrierOp, BinaryOp, CompareOp, ConstValue, MirType, TypeOpKind, UnaryOp, WeakRefOp,
};
pub use value_id::{LocalId, LocalIdGenerator, ValueId, ValueIdGenerator};
pub use value_kind::{MirValueKind, TypedValueId};
