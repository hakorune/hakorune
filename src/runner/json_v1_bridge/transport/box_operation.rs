//! The v3 box operations: an exact-slot field write and the four steps of a
//! local box's life (allocate, Birth, release, reclaim), checked here against
//! the declaration table and the callable definitions. Their order on every
//! path is proven by the closed Home walk (`ownership_ssa::verify_closed_homes`),
//! not by this reader.
use super::{shape::*, Definitions};
use crate::mir::instruction::{BirthInvokeV1, FieldSetModeV1, InvokeOperation};
use crate::mir::ValueId;
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;
use serde_json::Value;

/// `None` when the row is no box operation; v3 alone has the table.
pub(super) fn parse(
    row: &Value,
    definitions: &Definitions<'_>,
    profile: &super::ProfileV1,
) -> Result<Option<InvokeOperation>, String> {
    let Some(objects) = &profile.objects else {
        return Ok(None);
    };
    Ok(Some(match row["kind"].as_str() {
        Some("field_set") => {
            fields(row, &["kind", "mode", "field", "base", "value"], &[])?;
            if row["mode"] != "exact_slot" {
                return Err(error("field-set-mode"));
            }
            InvokeOperation::FieldSet {
                mode: FieldSetModeV1::ExactSlot,
                field: objects.field(&row["field"])?,
                base: ValueId::new(id(row, "base")?),
                value: ValueId::new(id(row, "value")?),
            }
        }
        // Only a box with a Birth is allocated: its Birth alone publishes it.
        Some("new_box") => {
            fields(row, &["kind", "object"], &[])?;
            let (object, name) = objects.object(row)?;
            if !definitions.keys().any(|key| key.0 == "birth_constructor" && key.1 == name) {
                return Err(error("new-box-without-birth"));
            }
            InvokeOperation::NewBox { object }
        }
        Some("birth_call") => InvokeOperation::Birth(birth_call(row, definitions, objects)?),
        Some(kind @ ("home_release" | "reclaim_unpublished")) => {
            fields(row, &["kind", "object", "value"], &[])?;
            let (object, _) = objects.object(row)?;
            let value = ValueId::new(id(row, "value")?);
            if kind == "home_release" {
                InvokeOperation::HomeRelease { object, value }
            } else {
                InvokeOperation::ReclaimUnpublished { object, value }
            }
        }
        _ => return Ok(None),
    }))
}

/// A Birth targets a defined `birth_constructor` of a declared box by its
/// public key: a Unit result and, for now, explicit i64 parameters, whose
/// count is the key's arity. The call's own effects are stored apart from
/// the definition's. Its receiver and actuals are checked per function.
fn birth_call(
    row: &Value,
    definitions: &Definitions<'_>,
    objects: &super::objects::ObjectTable,
) -> Result<BirthInvokeV1, String> {
    fields(row, &["kind", "target", "receiver", "args", "effects_bits"], &[])?;
    let target = key(&row["target"])?;
    if target.0 != "birth_constructor" || target.2 != "birth" {
        return Err(error("birth-target"));
    }
    objects.owner(target.1)?;
    let definition = definitions.get(&target).ok_or_else(|| error("foreign-invoke-target"))?;
    let signature = &definition["metadata"]["canonical_transport_v1"]["signature"];
    if signature["return_type"] != "void" {
        return Err(error("birth-result"));
    }
    if array(signature, "params")?.iter().skip(1).any(|ty| ty != "i64") {
        return Err(error("birth-argument-type"));
    }
    let args = array(row, "args")?
        .iter()
        .map(|value| id_value(value).map(ValueId::new))
        .collect::<Result<Vec<_>, _>>()?;
    if args.len() != target.3 as usize {
        return Err(error("invoke-arity"));
    }
    Ok(BirthInvokeV1::from_value_arguments(
        CanonicalSameModuleCallableKeyV1::birth_constructor(target.1, target.3),
        ValueId::new(id(row, "receiver")?),
        args,
        effects(row)?,
    ))
}
