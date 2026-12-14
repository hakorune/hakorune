//! One spelling for allocation and counted-share operations. The public
//! transport writer and the physical program writer both use it; only the
//! physical writer adds its diagnostic `site`.

use serde_json::{json, Value};

use super::{CountedBoxInvokeOperation, CountedBoxTargetV1, MapPlacementV1, ObjectEndStepV1};

/// One wire owner for complete End plans, shared by all typed operations.
pub(crate) fn encode_end(end: &[ObjectEndStepV1]) -> Vec<Value> {
    use super::FieldResidenceEndModeV1 as Mode;
    use ObjectEndStepV1 as Step;
    end.iter().map(|step| match step {
        Step::FieldResidence { mode, field } => json!({
            "kind": match mode { Mode::ArrayResidence => "array_field", Mode::DynamicResidence => "dynamic_field" },
            "field_ordinal": field.declaration_ordinal(),
        }),
        Step::ObjectField { field, child } => json!({
            "kind":"object_field", "field_ordinal":field.declaration_ordinal(),
            "child_object_id":child.declaration_index(),
        }),
        Step::ReleaseOuter => json!({"kind":"release_outer"}),
    }).collect()
}

/// An Array allocation; the public and physical writers share its spelling.
pub(crate) fn encode_array_new(placement: MapPlacementV1) -> Value {
    encode_container_new("array_new", placement)
}

pub(crate) fn encode_map_new(placement: MapPlacementV1) -> Value {
    encode_container_new("map_new", placement)
}

fn encode_container_new(kind: &str, placement: MapPlacementV1) -> Value {
    match placement {
        MapPlacementV1::Local => json!({"kind": kind}),
        MapPlacementV1::DirectCounted => json!({"kind": kind, "placement": "direct_counted"}),
    }
}

/// One row over an ownership slot: its kind, the slot operand, nullability
/// and the counted target. Callers add the operation's own fields.
pub(crate) fn encode_slot_row(
    kind: &str,
    operand: &str,
    value: u32,
    nullable: bool,
    target: CountedBoxTargetV1,
) -> Value {
    let mut wire = json!({"kind": kind, operand: value, "nullable": nullable});
    encode_ownership_target(&mut wire, target);
    wire
}

fn encode_ownership_target(wire: &mut Value, target: CountedBoxTargetV1) {
    match target {
        CountedBoxTargetV1::Object(object) => {
            wire["object_id"] = json!(object.declaration_index());
        }
        CountedBoxTargetV1::Map => wire["builtin_target"] = json!("map"),
        CountedBoxTargetV1::Array => wire["builtin_target"] = json!("array"),
    }
}

pub(crate) fn encode_counted_box(operation: &CountedBoxInvokeOperation) -> Value {
    use CountedBoxInvokeOperation as Op;
    let kind = match operation {
        Op::Retain { .. } => "counted_box_retain",
        Op::Release { .. } => "counted_box_release",
    };
    let mut wire = encode_slot_row(kind, "value", operation.value().0, operation.nullable(), operation.target());
    if let Op::Release { end, .. } = operation {
        wire["end"] = json!(encode_end(end));
    }
    wire
}
