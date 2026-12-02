//! Ordinary Box references: payload identity and independent ownership slots
//! are separate. Copy transports the reference; Retain.Normal acquires a slot.
use super::ObjectEndStepV1;
use crate::mir::{Effect, EffectMask, ValueId};
use hakorune_mir_defs::CanonicalObjectIdV1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountedBoxInvokeOperation {
    /// Unit on both edges. Normal acquires this slot without consuming its
    /// support. Overflow leaves the counter unchanged and acquires nothing.
    Retain {
        object: CanonicalObjectIdV1,
        value: ValueId,
        nullable: bool,
    },
    /// Consume this slot on either edge. Only the last share executes End;
    /// there must not be a separate decrement or ObjectEndIfOwned afterwards.
    Release {
        object: CanonicalObjectIdV1,
        value: ValueId,
        nullable: bool,
        end: Box<[ObjectEndStepV1]>,
    },
}

impl CountedBoxInvokeOperation {
    pub fn object(&self) -> CanonicalObjectIdV1 {
        match self {
            Self::Retain { object, .. } | Self::Release { object, .. } => *object,
        }
    }

    pub fn value(&self) -> ValueId {
        match self {
            Self::Retain { value, .. } | Self::Release { value, .. } => *value,
        }
    }

    pub fn nullable(&self) -> bool {
        match self {
            Self::Retain { nullable, .. } | Self::Release { nullable, .. } => *nullable,
        }
    }

    pub fn effects(&self) -> EffectMask {
        match self {
            Self::Retain { .. } => EffectMask::WRITE.add(Effect::Control),
            Self::Release { .. } => EffectMask::WRITE
                .union(EffectMask::MUT)
                .union(EffectMask::IO)
                .add(Effect::Control),
        }
    }

    pub fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Retain { value, .. } | Self::Release { value, .. } => rewrite(value),
        }
    }
}
