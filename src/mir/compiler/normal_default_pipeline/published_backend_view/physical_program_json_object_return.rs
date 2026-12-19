//! Serialize the SAME checked Return projection retained by the physical role.
//! Coordinates corroborate complete retained instructions; no origin inference.
use super::*;
use crate::mir::normal_callable_semantic_package::FinalizedObjectReturnOriginV1;
use crate::mir::{BasicBlockId, MirInstruction};

type Binding = (BasicBlockId, MirInstruction);

fn source_index(
    function: &PublishedLifecyclePhysicalFunctionV1<'_>,
    binding: &Binding,
) -> Result<u32, String> {
    let mut matches = function
        .blocks()
        .iter()
        .filter(|block| block.id() == binding.0)
        .flat_map(|block| {
            block
                .instructions()
                .iter()
                .copied()
                .chain(std::iter::once(block.terminator()))
        })
        .filter(|row| row.instruction() == &binding.1);
    let row = matches
        .next()
        .ok_or_else(|| fault("object-return/json-binding-missing"))?;
    if matches.next().is_some() {
        return Err(fault("object-return/json-binding-duplicate"));
    }
    Ok(row.index())
}

#[cfg(test)]
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn encode_object_return(
    function: &PublishedLifecyclePhysicalFunctionV1<'_>,
    at: (BasicBlockId, u32),
    instruction: &MirInstruction,
) -> Result<Option<Value>, String> {
    encode_object_return_with_coordinates(function, at, instruction, &BoolNotProjection::default())
}

pub(super) fn encode_object_return_with_coordinates(
    function: &PublishedLifecyclePhysicalFunctionV1<'_>,
    at: (BasicBlockId, u32),
    instruction: &MirInstruction,
    coordinates: &BoolNotProjection,
) -> Result<Option<Value>, String> {
    let Some(rows) = function.role().object_return_outcomes() else {
        return Ok(None);
    };
    let mut matching = rows
        .iter()
        .filter(|row| row.returned().0 == at.0 && &row.returned().1 == instruction);
    let row = matching
        .next()
        .ok_or_else(|| fault("object-return/json-source-missing"))?;
    if matching.next().is_some() {
        return Err(fault("object-return/json-source-duplicate"));
    }
    if source_index(function, row.returned())? != at.1 {
        return Err(fault("object-return/json-return-coordinate"));
    }
    let coordinate = |binding: &Binding| -> Result<Value, String> {
        let index = coordinates.index(binding.0, source_index(function, binding)?)?;
        Ok(json!({ "block": binding.0.0, "index": index }))
    };
    let mut wire = match row.origin() {
        FinalizedObjectReturnOriginV1::Null { producer } => {
            json!({ "kind": "null", "producer": coordinate(producer)? })
        }
        FinalizedObjectReturnOriginV1::Fresh {
            producer,
            allocation,
        } => json!({ "kind": "fresh", "producer": coordinate(producer)?,
                "invoke": coordinate(allocation)? }),
        FinalizedObjectReturnOriginV1::OwnedCall { producer, invoke } => {
            json!({ "kind": "owned_call", "producer": coordinate(producer)?,
                "invoke": coordinate(invoke)? })
        }
        FinalizedObjectReturnOriginV1::BorrowedCall {
            producer,
            invoke,
            support,
        } => {
            let mut origin = json!({ "kind": "borrowed_call", "producer": coordinate(producer)?,
                "invoke": coordinate(invoke)? });
            match support {
                crate::mir::instruction::BorrowedResultSupportV1::Formal(ordinal) => origin["formal_ordinal"] = json!(ordinal),
                crate::mir::instruction::BorrowedResultSupportV1::Receiver => origin["result_support"] = json!({"kind":"receiver"}),
                _ => return Err(fault("object-return/json-source-missing")),
            }
            origin
        },
        FinalizedObjectReturnOriginV1::MapSlot(source) => {
            let crate::mir::instruction::BorrowedResultSupportV1::ReceiverFieldSlot { field, key_ordinal, object } = source.support()
                else { return Err(fault("object-return/json-source-missing")); };
            let mut encoded = json!({ "kind": "borrowed_map_slot", "producer": coordinate(source.producer())?,
                "invoke": coordinate(source.invoke())?,
                "field": { "object_id": field.object().declaration_index(), "field_ordinal": field.declaration_ordinal() },
                "key_ordinal": key_ordinal, "object_id": object.declaration_index() });
            if let Some((normal, end)) = source.installed_bindings() {
                encoded["installed"] = json!({"normal":coordinate(normal)?, "end":coordinate(end)?});
            }
            if let Some(rows) = source.present_bindings() {
                encoded["present"] = json!({"invoke":coordinate(&rows[0])?,
                    "normal":coordinate(&rows[1])?,
                    "copies":rows[2..rows.len() - 1].iter().map(|row| coordinate(row))
                        .collect::<Result<Vec<_>, _>>()?,
                    "branch":coordinate(&rows[rows.len() - 1])?});
            }
            encoded
        }
        FinalizedObjectReturnOriginV1::BorrowedReceiverField { source, invoke, producer, .. } => json!({
            "kind": "borrowed_receiver_field", "invoke": coordinate(invoke)?, "producer": coordinate(producer)?,
            "field": { "object_id": source.field().object().declaration_index(), "field_ordinal": source.field().declaration_ordinal() },
            "object_id": source.child().declaration_index(),
        }),
        FinalizedObjectReturnOriginV1::BorrowedReceiver { .. } => json!({ "kind": "borrowed_receiver" }),
        FinalizedObjectReturnOriginV1::BorrowedFormal { formal_ordinal, .. } => {
            json!({ "kind": "borrowed_formal", "formal_ordinal": formal_ordinal })
        }
    };
    wire["copies"] = Value::Array(
        row.transport_bindings()
            .iter()
            .map(|binding| coordinate(binding))
            .collect::<Result<Vec<_>, _>>()?,
    );
    if row.has_field_supports() {
        wire["field_supports"] = Value::Array(row.field_supports().iter().map(|support| {
            let (field, child, constructor_ordinal, outer_ordinal) = support.field_dependency()?;
            Ok(json!({
                "field": { "object_id": field.object().declaration_index(),
                    "field_ordinal": field.declaration_ordinal(),
                    "child_object_id": child.declaration_index(),
                    "constructor_formal_ordinal": constructor_ordinal },
                "formal_ordinal": outer_ordinal,
                "entry": support.entry().0,
                "copies": support.copies().iter().map(|binding| coordinate(binding))
                    .collect::<Result<Vec<_>, String>>()?,
                "call": { "invoke": coordinate(&support.call()[0])?,
                    "producer": coordinate(&support.call()[1])?,
                    "formal_ordinal": support.callee_ordinal() },
                "construction": support.construction().map(|binding| coordinate(binding)).transpose()?,
            }))
        }).collect::<Result<Vec<_>, String>>()?);
    }
    Ok(Some(wire))
}
