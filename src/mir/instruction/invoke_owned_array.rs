//! Physical owned-slot operations. Source admission and transfer permission
//! remain on the retained holder Recipe; these operands cannot issue either.
use super::{CountedBoxTargetV1, InvokeNormalResultKind};
use crate::mir::{Effect, EffectMask, ValueId};
use hakorune_mir_defs::CanonicalObjectIdV1;

/// All operations on one holder use this same immutable descriptor. The final
/// ABI resolves its canonical layout to a runtime type and complete End thunk;
/// neither the handle's bits nor a numeric Array contract may supply them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct OwnedArraySlotDescriptorV1 {
    target: CountedBoxTargetV1,
    nullable: bool,
}
impl std::fmt::Debug for OwnedArraySlotDescriptorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut fields = formatter.debug_struct("OwnedArraySlotDescriptorV1");
        match self.target {
            CountedBoxTargetV1::Object(object) => fields.field("object", &object),
            CountedBoxTargetV1::Map | CountedBoxTargetV1::Array => fields.field("target", &self.target),
        };
        fields.field("nullable", &self.nullable).finish()
    }
}

impl OwnedArraySlotDescriptorV1 {
    pub(crate) fn new(object: CanonicalObjectIdV1, nullable: bool) -> Self {
        Self { target: object.into(), nullable }
    }
    pub(crate) fn counted_map(nullable: bool) -> Self {
        Self { target: CountedBoxTargetV1::Map, nullable }
    }
    pub(crate) fn counted_array(nullable: bool) -> Self {
        Self { target: CountedBoxTargetV1::Array, nullable }
    }
    pub fn target(self) -> CountedBoxTargetV1 { self.target }
    pub fn nullable(self) -> bool { self.nullable }

    #[cfg(test)]
    pub(crate) fn with_nullable(self, nullable: bool) -> Self {
        Self { nullable, ..self }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedArrayInvokeOperation {
    /// Claim already-acquired Array storage; this transfers no child.
    Claim { array: ValueId, descriptor: OwnedArraySlotDescriptorV1 },
    /// Only Normal moves the candidate's Home into a slot. On Fault the
    /// candidate stays caller-owned and its complete cleanup remains owed.
    Append { array: ValueId, descriptor: OwnedArraySlotDescriptorV1, candidate: ValueId },
    /// Normal borrows a nullable child while this holder remains live. It
    /// creates neither a child Home nor independent End authority.
    Get { array: ValueId, descriptor: OwnedArraySlotDescriptorV1, index: ValueId },
    /// Both outcomes consume the holder after complete reverse child End.
    End { array: ValueId, descriptor: OwnedArraySlotDescriptorV1 },
}
impl OwnedArrayInvokeOperation {
    pub fn descriptor(&self) -> OwnedArraySlotDescriptorV1 {
        match self {
            Self::Claim { descriptor, .. } | Self::Append { descriptor, .. }
            | Self::Get { descriptor, .. } | Self::End { descriptor, .. } => *descriptor,
        }
    }
    pub fn array(&self) -> ValueId {
        match self {
            Self::Claim { array, .. } | Self::Append { array, .. }
            | Self::Get { array, .. } | Self::End { array, .. } => *array,
        }
    }
    pub fn normal_result_kind(&self) -> Option<InvokeNormalResultKind> {
        match self {
            Self::Get { .. } => Some(InvokeNormalResultKind::BorrowedNullableHandle),
            Self::Claim { .. } | Self::Append { .. } | Self::End { .. } => None,
        }
    }
    pub fn effects(&self) -> EffectMask {
        match self {
            Self::Claim { .. } => EffectMask::WRITE.add(Effect::Control),
            Self::Append { .. } => EffectMask::WRITE.add(Effect::Alloc).add(Effect::Control),
            Self::Get { .. } => EffectMask::READ.add(Effect::Control),
            Self::End { .. } => EffectMask::WRITE.union(EffectMask::MUT)
                .union(EffectMask::IO).add(Effect::Control),
        }
    }
    pub fn used_values(&self) -> Vec<ValueId> {
        match self {
            Self::Claim { array, .. } | Self::End { array, .. } => vec![*array],
            Self::Append { array, candidate, .. } => vec![*array, *candidate],
            Self::Get { array, index, .. } => vec![*array, *index],
        }
    }
    pub fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Claim { array, .. } | Self::End { array, .. } => rewrite(array),
            Self::Append { array, candidate, .. } => { rewrite(array); rewrite(candidate); }
            Self::Get { array, index, .. } => { rewrite(array); rewrite(index); }
        }
    }
}

/// Claim and End for the empty Array residence used by field transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicCarrierArrayInvokeOperation {
    Claim { array: ValueId },
    End { array: ValueId },
}

impl DynamicCarrierArrayInvokeOperation {
    pub fn array(&self) -> ValueId {
        match self {
            Self::Claim { array } | Self::End { array } => *array,
        }
    }

    pub fn used_values(&self) -> Vec<ValueId> {
        match self {
            Self::Claim { array } | Self::End { array } => vec![*array],
        }
    }

    pub fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Claim { array } | Self::End { array } => rewrite(array),
        }
    }

    pub fn effects(&self) -> EffectMask {
        match self {
            Self::Claim { .. } => EffectMask::WRITE.add(Effect::Control),
            Self::End { .. } => EffectMask::WRITE.add(Effect::Io).add(Effect::Control),
        }
    }
}
