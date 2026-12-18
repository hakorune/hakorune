//! The one owner of the v3 spelling of user box rows, read back by
//! `json_v1_bridge::transport::box_operation`. Not the physical spelling
//! (`object_id`, sites, checks): only what the canonical document says.
//! 6b-2 adds the four lifecycle steps to `BoxRowV1`.
use crate::mir::instruction::{FieldSetModeV1, InvokeOperation};
use crate::mir::ValueId;
use hakorune_mir_defs::CanonicalFieldRefV1;
use serde_json::{json, Value};

/// A box operation v3 can spell, decided once: whether a row is in the
/// profile and how it is written come from this one value.
pub(crate) enum BoxRowV1 {
    FieldSet { field: CanonicalFieldRefV1, base: ValueId, value: ValueId },
}

/// `None` outside v3's box operations.
pub(crate) fn row(operation: &InvokeOperation) -> Option<BoxRowV1> {
    match operation {
        InvokeOperation::FieldSet { mode: FieldSetModeV1::ExactSlot, field, base, value } =>
            Some(BoxRowV1::FieldSet { field: *field, base: *base, value: *value }),
        _ => None,
    }
}

impl BoxRowV1 {
    /// The `operation` of an `invoke` row.
    pub(crate) fn to_json(&self) -> Value {
        match self {
            Self::FieldSet { field, base, value } => json!({
                "kind": "field_set", "mode": "exact_slot",
                "field": {"object": field.object().declaration_index(), "ordinal": field.declaration_ordinal()},
                "base": base.as_u32(), "value": value.as_u32()}),
        }
    }
}

/// A Text constant: `"string"`, never a handle of a box named the same.
pub(crate) fn text_constant(dst: ValueId, text: &str) -> Value {
    json!({"op": "const", "dst": dst.as_u32(), "value": {"type": "string", "value": text}})
}
