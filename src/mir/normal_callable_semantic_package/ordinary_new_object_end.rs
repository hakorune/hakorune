//! One physical operation order for an already-proven complete object End.
//! Callers retain source and availability authority and attach their
//! own original release subjects. This projection creates no Home or receipt.
use super::{ObjectDestructionDispositionV1, OwnedFieldChildKindV1, OwnedFieldChildV1};
use crate::mir::instruction::{InvokeOperation, ObjectEndStepV1};
use crate::mir::ValueId;
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};

/// One ordered projection for ordinary and conditional complete End. The
/// conditional owner retains this body, never reconstructing it from layout.
pub(super) fn steps_v1(
    children: &[OwnedFieldChildV1],
) -> impl Iterator<Item = ObjectEndStepV1> + '_ {
    children
        .iter()
        .rev()
        .map(|child| match child.kind {
            OwnedFieldChildKindV1::Residence(mode) => ObjectEndStepV1::FieldResidence { mode, field: child.field },
            OwnedFieldChildKindV1::Object(object) => ObjectEndStepV1::ObjectField {
                field: child.field,
                child: object,
            },
        })
        .chain(std::iter::once(ObjectEndStepV1::ReleaseOuter))
}

pub(super) fn operations_v1(
    object: CanonicalObjectIdV1,
    nullable: bool,
    children: &[OwnedFieldChildV1],
    value: ValueId,
) -> impl Iterator<Item = (Option<CanonicalFieldRefV1>, InvokeOperation)> + '_ {
    steps_v1(children).map(move |step| match step {
        ObjectEndStepV1::FieldResidence { mode, field } => (
            Some(field),
            InvokeOperation::OwnedFieldResidenceRelease { mode, field, base: value },
        ),
        ObjectEndStepV1::ObjectField { field, child } => (
            Some(field),
            InvokeOperation::OwnedObjectFieldRelease {
                field,
                base: value,
                child,
            },
        ),
        ObjectEndStepV1::ReleaseOuter => (
            None,
            if nullable {
                InvokeOperation::HomeReleaseIfLive { object, value }
            } else {
                InvokeOperation::HomeRelease { object, value }
            },
        ),
    })
}

pub(super) fn fresh_fields_v1(
    destruction: ObjectDestructionDispositionV1,
    children: Option<&[OwnedFieldChildV1]>,
) -> Result<&[OwnedFieldChildV1], &'static str> {
    match destruction {
        ObjectDestructionDispositionV1::NUMERIC_NO_HOOK => Ok(&[]),
        _ if destruction.requires_field_end() => children.ok_or("fresh-result-cleanup/children"),
        _ => Err("fresh-result-cleanup/destruction"),
    }
}
