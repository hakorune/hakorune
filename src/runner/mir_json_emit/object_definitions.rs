//! The v3 declaration table, written one way from the finished module's
//! object definitions: every box a published function names (a handle type,
//! an instance or Birth owner, a box operation's object), by its original declaration
//! number. A box outside the first profile (a destruction other than numeric
//! no-hook, a field other than a non-weak i64) is a type outside the profile:
//! refused, never rounded.
use crate::mir::function::ObjectDestructionDispositionV1;
use crate::mir::{MirInstruction, MirModule, MirType};
use hakorune_mir_defs::SameModuleCallableNamespaceV1 as Namespace;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const OUTSIDE: &str = "[freeze:contract][mir-json/canonical-transport/type-outside-profile]";

/// The table, collected once: its rows in declaration order, and the names
/// whose rows the older tables (`user_box_decls`, `typed_object_plans`) no
/// longer repeat.
pub(super) struct ObjectDefinitionsV1 {
    pub(super) rows: Vec<Value>,
    pub(super) names: BTreeSet<String>,
}

pub(super) fn collect(module: &MirModule) -> Result<ObjectDefinitionsV1, String> {
    // A module that names no box (one with counted Arrays only) has no table
    // to read; asking it for a number is the refusal.
    let definitions = module.canonical_object_definitions();
    let number = |name: &str| {
        definitions
            .ok_or(OUTSIDE)?
            .iter()
            .position(|definition| definition.diagnostic_name() == name)
            .and_then(|index| u32::try_from(index).ok())
            .ok_or(OUTSIDE)
    };
    let mut objects = BTreeSet::new();
    for key in module.canonical_callable_definitions.keys() {
        if matches!(key.namespace(), Namespace::InstanceBoxMethod | Namespace::BirthConstructor) {
            objects.insert(number(key.owner())?);
        }
    }
    for function in module.functions.values() {
        // A built-in Array result is its producer's projection, never a row
        // of this table: the writer hides its type row and the reader
        // restores it.
        let projected = crate::mir::public_seed_profile::ProjectedResultsV1::of(function);
        let types = function.signature.params.iter()
            .chain(std::iter::once(&function.signature.return_type))
            .chain(&function.locals)
            .chain(function.metadata.value_types.iter()
                .filter(|(value, _)| !projected.contains(**value))
                .map(|(_, ty)| ty));
        for ty in types {
            if let MirType::Box(name) = ty {
                objects.insert(number(name)?);
            }
        }
        for block in function.blocks.values() {
            if let Some(MirInstruction::Invoke { operation, .. }) = &block.terminator {
                if let Some(object) = super::emitters::boxes::row(operation).and_then(|row| row.object()) {
                    objects.insert(object.declaration_index());
                }
            }
        }
    }
    let mut table = ObjectDefinitionsV1 { rows: Vec::with_capacity(objects.len()), names: BTreeSet::new() };
    for object in objects {
        let definition = definitions.and_then(|rows| rows.get(object as usize)).ok_or(OUTSIDE)?;
        if definition.destruction_disposition() != ObjectDestructionDispositionV1::NUMERIC_NO_HOOK {
            return Err(OUTSIDE.to_owned());
        }
        let fields = definition
            .fields()
            .iter()
            .map(|field| match (field.declared_type_name.as_deref(), field.is_weak) {
                (Some("i64"), false) => Ok(json!({"name": field.name, "type": "i64", "weak": false})),
                _ => Err(OUTSIDE.to_owned()),
            })
            .collect::<Result<Vec<_>, String>>()?;
        table.rows.push(json!({"object": object, "name": definition.diagnostic_name(),
            "destruction": "numeric_no_hook", "fields": fields}));
        table.names.insert(definition.diagnostic_name().to_owned());
    }
    Ok(table)
}
