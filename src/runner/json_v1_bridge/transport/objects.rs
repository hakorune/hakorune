//! The v3 object declaration table: original declaration numbers, names and
//! the fields of each box in declaration order. Every row must be referenced
//! by the document; a reference outside the table is refused.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::shape::{array, boolean, error, fields, id, id_value, string};
use crate::mir::{MirFunction, MirInstruction as MI, MirType, ValueId};
use serde_json::Value;

struct ObjectRow {
    name: String,
    fields: Vec<MirType>,
}

#[derive(Default)]
pub(super) struct ObjectTable {
    rows: BTreeMap<u32, ObjectRow>,
    by_name: BTreeMap<String, u32>,
    used: RefCell<BTreeSet<u32>>,
}

impl ObjectTable {
    pub(super) fn read(module: &Value) -> Result<Self, String> {
        let rows = array(module, "object_definitions")?;
        if rows.is_empty() {
            return Err(error("object-definitions-empty"));
        }
        let mut table = Self::default();
        for row in rows {
            fields(row, &["object", "name", "destruction", "fields"], &[])?;
            let object = id(row, "object")?;
            if table.rows.last_key_value().is_some_and(|(last, _)| *last >= object) {
                return Err(error("object-order"));
            }
            let name = string(row, "name")?;
            if name.is_empty() || table.by_name.insert(name.to_owned(), object).is_some() {
                return Err(error("object-name"));
            }
            if string(row, "destruction")? != "numeric_no_hook" {
                return Err(error("object-destruction"));
            }
            let mut names = BTreeSet::new();
            let mut slots = Vec::new();
            for field in array(row, "fields")? {
                fields(field, &["name", "type", "weak"], &[])?;
                let field_name = string(field, "name")?;
                if field_name.is_empty() || !names.insert(field_name) {
                    return Err(error("field-name"));
                }
                if field["type"] != "i64" || boolean(field, "weak")? {
                    return Err(error("field-type-outside-profile"));
                }
                slots.push(MirType::Integer);
            }
            table.rows.insert(object, ObjectRow { name: name.to_owned(), fields: slots });
        }
        Ok(table)
    }

    /// A declared box handle type, `{"kind":"handle","box_type":B}`.
    pub(super) fn handle(&self, value: &Value) -> Result<MirType, String> {
        fields(value, &["kind", "box_type"], &[])?;
        if value["kind"] != "handle" {
            return Err(error("type-outside-profile"));
        }
        let name = string(value, "box_type")?;
        self.owner(name)?;
        Ok(MirType::Box(name.to_owned()))
    }

    /// A box named by a handle type or a callable owner.
    pub(super) fn owner(&self, name: &str) -> Result<u32, String> {
        let object = *self.by_name.get(name).ok_or_else(|| error("undeclared-object"))?;
        self.used.borrow_mut().insert(object);
        Ok(object)
    }

    /// The box name and declared type of `{object, ordinal}`.
    pub(super) fn field(&self, value: &Value) -> Result<(u32, u32, &str, &MirType), String> {
        fields(value, &["object", "ordinal"], &[])?;
        let object = id(value, "object")?;
        let ordinal = id_value(&value["ordinal"])?;
        let row = self.rows.get(&object).ok_or_else(|| error("undeclared-object"))?;
        let ty = row.fields.get(ordinal as usize).ok_or_else(|| error("field-ordinal"))?;
        self.used.borrow_mut().insert(object);
        Ok((object, ordinal, &row.name, ty))
    }

    /// A box handle here is a borrowed parameter that only ever bases an
    /// exact-slot write of its own box: it is not copied, passed, stored or
    /// returned, so it is never counted as an acquired Home. Each write
    /// stores an i64 under a Borrowed frame whose Fault edge only returns
    /// that frame's Fault.
    pub(super) fn validate_borrowed_writes(&self, function: &MirFunction) -> Result<(), String> {
        use crate::mir::instruction::{FaultFrameMode, InvokeOperation};
        let handles: BTreeMap<ValueId, &str> = function
            .params
            .iter()
            .zip(&function.signature.params)
            .filter_map(|(value, ty)| match ty {
                MirType::Box(name) => Some((*value, name.as_str())),
                _ => None,
            })
            .collect();
        for (value, ty) in &function.metadata.value_types {
            if let MirType::Box(name) = ty {
                if handles.get(value) != Some(&name.as_str()) {
                    return Err(error("handle-definition"));
                }
            }
        }
        let mut frames = BTreeMap::new();
        let mut defining = BTreeMap::new();
        for block in function.blocks.values() {
            for row in block.all_instructions() {
                if let MI::FaultFrameEnter { dst, mode } = row {
                    frames.insert(*dst, *mode);
                }
                if let Some(dst) = row.dst_value() {
                    defining.insert(dst, row);
                }
            }
        }
        for block in function.blocks.values() {
            for row in block.all_instructions() {
                let write = match row {
                    MI::Invoke { operation: InvokeOperation::FieldSet { field, base, value, .. }, fault_frame, fault_landing, .. } =>
                        Some((field, *base, *value, *fault_frame, *fault_landing)),
                    _ => None,
                };
                for used in row.used_values() {
                    if handles.contains_key(&used) && write.is_none_or(|(_, base, value, _, _)| used != base || used == value) {
                        return Err(error("handle-escape"));
                    }
                }
                let Some((field, base, value, frame, fault)) = write else { continue };
                let row_object = self.rows.get(&field.object().declaration_index()).ok_or_else(|| error("undeclared-object"))?;
                if handles.get(&base) != Some(&row_object.name.as_str()) {
                    return Err(error("foreign-field"));
                }
                let integer = matches!(defining.get(&value), Some(MI::Const { value: crate::mir::ConstValue::Integer(_), .. }))
                    || function.metadata.value_types.get(&value) == Some(&MirType::Integer);
                if !integer {
                    return Err(error("field-value-type"));
                }
                if frames.get(&frame) != Some(&FaultFrameMode::Borrowed) {
                    return Err(error("field-frame"));
                }
                let exit = function.blocks.get(&fault).ok_or_else(|| error("field-fault-exit"))?;
                if !exit.instructions.is_empty()
                    || !matches!(exit.terminator, Some(MI::ReturnFault { fault_frame }) if fault_frame == frame)
                {
                    return Err(error("field-fault-exit"));
                }
            }
        }
        Ok(())
    }

    /// v3 text: a String value is a constant or the `+` of two Strings, and a
    /// String return matches the signature, both ways.
    pub(super) fn validate_text(&self, function: &MirFunction) -> Result<(), String> {
        let mut types = function.metadata.value_types.clone();
        for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
            if let MI::Const { dst, value: crate::mir::ConstValue::String(_) } = row {
                if types.insert(*dst, MirType::String).is_some_and(|ty| ty != MirType::String) {
                    return Err(error("text-type"));
                }
            }
        }
        let text = |value: &ValueId| types.get(value) == Some(&MirType::String);
        for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
            match row {
                MI::BinOp { dst, op, lhs, rhs } if text(dst) || text(lhs) || text(rhs) => {
                    if *op != crate::mir::BinaryOp::Add || !(text(dst) && text(lhs) && text(rhs)) {
                        return Err(error("text-operation"));
                    }
                }
                MI::Return { value } => {
                    let returns_text = value.as_ref().is_some_and(text);
                    if returns_text != (function.signature.return_type == MirType::String) {
                        return Err(error("text-return"));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// No declared box may go unreferenced.
    pub(super) fn verify_used(&self) -> Result<(), String> {
        if self.used.borrow().len() != self.rows.len() {
            return Err(error("unreferenced-object"));
        }
        Ok(())
    }
}
