//! The effect contract of one canonical direct call.

use crate::mir::{Effect, EffectMask};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerifiedDirectCallEffectV1 {
    ConservativeBarrier,
}

pub(crate) fn materialize_direct_call_effect_v1(effect: VerifiedDirectCallEffectV1) -> EffectMask {
    match effect {
        VerifiedDirectCallEffectV1::ConservativeBarrier => EffectMask::MUT
            .union(EffectMask::IO)
            .union(EffectMask::WRITE)
            .add(Effect::Control)
            .add(Effect::P2P)
            .add(Effect::FFI)
            .add(Effect::Panic)
            .add(Effect::Alloc)
            .add(Effect::Global)
            .add(Effect::Async)
            .add(Effect::Unsafe)
            .add(Effect::Debug)
            .add(Effect::Barrier),
    }
}
