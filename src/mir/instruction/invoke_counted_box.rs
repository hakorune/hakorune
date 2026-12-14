//! Ordinary Box references: payload identity and independent ownership slots
//! are separate. Copy transports the reference; Retain.Normal acquires a slot.
use super::ObjectEndStepV1;
use crate::mir::{Effect, EffectMask, ValueId};
use hakorune_mir_defs::CanonicalObjectIdV1;

/// Identity of the payload whose lifetime a direct ownership slot supports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CountedBoxTargetV1 {
    Object(CanonicalObjectIdV1),
    Map,
    Array,
}

impl std::fmt::Debug for CountedBoxTargetV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Object(object) => std::fmt::Debug::fmt(object, formatter),
            Self::Map => formatter.write_str("Map"),
            Self::Array => formatter.write_str("Array"),
        }
    }
}

impl CountedBoxTargetV1 {
    pub fn object(self) -> Option<CanonicalObjectIdV1> {
        match self {
            Self::Object(object) => Some(object),
            Self::Map | Self::Array => None,
        }
    }
}

impl From<CanonicalObjectIdV1> for CountedBoxTargetV1 {
    fn from(object: CanonicalObjectIdV1) -> Self {
        Self::Object(object)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountedBoxInvokeOperation {
    /// Unit on both edges. Normal acquires this slot without consuming its
    /// support. Overflow leaves the counter unchanged and acquires nothing.
    Retain {
        object: CountedBoxTargetV1,
        value: ValueId,
        nullable: bool,
    },
    /// Consume this slot on either edge. Only the last share executes End;
    /// there must not be a separate decrement or ObjectEndIfOwned afterwards.
    Release {
        object: CountedBoxTargetV1,
        value: ValueId,
        nullable: bool,
        end: Box<[ObjectEndStepV1]>,
    },
}

impl CountedBoxInvokeOperation {
    pub(crate) fn release_share(object: CountedBoxTargetV1, value: ValueId, nullable: bool) -> Self {
        let end = match object {
            CountedBoxTargetV1::Object(_) => Box::new([ObjectEndStepV1::ReleaseOuter]) as Box<[_]>,
            CountedBoxTargetV1::Map | CountedBoxTargetV1::Array => Box::new([]),
        };
        Self::Release { object, value, nullable, end }
    }

    pub fn target(&self) -> CountedBoxTargetV1 {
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
