//! The one owner of the v3 spelling of user box rows, read back by
//! `json_v1_bridge::transport::box_operation`. Not the physical spelling
//! (`object_id`, sites, checks): only what the canonical document says.
use crate::mir::instruction::{BirthArgumentV1, BirthInvokeV1, FieldSetModeV1, InvokeOperation};
use crate::mir::ValueId;
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
use serde_json::{json, Value};

/// A box operation v3 can spell, decided once: whether a row is in the
/// profile (and so whether a public module is written in v3) and how it is
/// written come from this one value.
pub(crate) enum BoxRowV1<'a> {
    FieldSet { field: CanonicalFieldRefV1, base: ValueId, value: ValueId },
    NewBox { object: CanonicalObjectIdV1 },
    /// A Birth whose actuals are all SSA values, in order and all of them; a
    /// static Text actual has no v3 spelling.
    Birth { birth: &'a BirthInvokeV1, args: Vec<ValueId> },
    HomeRelease { object: CanonicalObjectIdV1, value: ValueId },
    ReclaimUnpublished { object: CanonicalObjectIdV1, value: ValueId },
}

/// `None` outside v3's box operations.
pub(crate) fn row(operation: &InvokeOperation) -> Option<BoxRowV1<'_>> {
    Some(match operation {
        InvokeOperation::FieldSet { mode: FieldSetModeV1::ExactSlot, field, base, value } =>
            BoxRowV1::FieldSet { field: *field, base: *base, value: *value },
        InvokeOperation::NewBox { object } => BoxRowV1::NewBox { object: *object },
        InvokeOperation::Birth(birth) => BoxRowV1::Birth {
            birth,
            args: birth.arguments.iter().map(|argument| match argument {
                BirthArgumentV1::Value(value) => Some(*value),
                BirthArgumentV1::Text(_) => None,
            }).collect::<Option<_>>()?,
        },
        InvokeOperation::HomeRelease { object, value } => BoxRowV1::HomeRelease { object: *object, value: *value },
        InvokeOperation::ReclaimUnpublished { object, value } =>
            BoxRowV1::ReclaimUnpublished { object: *object, value: *value },
        _ => return None,
    })
}

impl BoxRowV1<'_> {
    /// The declared box the row names by number; a Birth names its owner
    /// through its definition's key instead.
    pub(crate) fn object(&self) -> Option<CanonicalObjectIdV1> {
        match self {
            Self::FieldSet { field, .. } => Some(field.object()),
            Self::NewBox { object } | Self::HomeRelease { object, .. }
            | Self::ReclaimUnpublished { object, .. } => Some(*object),
            Self::Birth { .. } => None,
        }
    }

    /// The `operation` of an `invoke` row. A Birth's own `effects_bits` are
    /// the call's, written apart from its definition's.
    pub(crate) fn to_json(&self) -> Value {
        match self {
            Self::FieldSet { field, base, value } => json!({
                "kind": "field_set", "mode": "exact_slot",
                "field": {"object": field.object().declaration_index(), "ordinal": field.declaration_ordinal()},
                "base": base.as_u32(), "value": value.as_u32()}),
            Self::NewBox { object } => json!({"kind": "new_box", "object": object.declaration_index()}),
            Self::Birth { birth, args } => json!({
                "kind": "birth_call", "target": super::super::canonical_transport::key(&birth.key),
                "receiver": birth.receiver.as_u32(),
                "args": args.iter().map(|value| value.as_u32()).collect::<Vec<_>>(),
                "effects_bits": birth.effects.bits()}),
            Self::HomeRelease { object, value } => json!({
                "kind": "home_release", "object": object.declaration_index(), "value": value.as_u32()}),
            Self::ReclaimUnpublished { object, value } => json!({
                "kind": "reclaim_unpublished", "object": object.declaration_index(), "value": value.as_u32()}),
        }
    }
}

/// A Text constant: `"string"`, never a handle of a box named the same.
pub(crate) fn text_constant(dst: ValueId, text: &str) -> Value {
    json!({"op": "const", "dst": dst.as_u32(), "value": {"type": "string", "value": text}})
}
