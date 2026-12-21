//! The v3 object declaration table: original declaration numbers, names and
//! the fields of each box in declaration order. Every row must be referenced
//! by the document; a reference outside the table is refused. A document
//! with no object references carries an empty table.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::shape::{array, boolean, error, fields, handle_name, id, id_value, string};
use crate::mir::value_origin::{build_value_def_map, ValueDefMap, ValueOriginQueryContext};
use crate::mir::{MirFunction, MirInstruction as MI, MirType, ValueId};
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextOperand {
    String,
    UnannotatedFormal,
    Other,
}

fn text_operand(
    function: &MirFunction,
    definitions: &ValueDefMap,
    origins: &mut ValueOriginQueryContext<'_>,
    value: ValueId,
) -> TextOperand {
    let original = origins.origin(value);
    let mut origin = original;
    let mut additions = BTreeSet::new();
    while let Some(&(block, index)) = definitions.get(&origin) {
        match function.blocks[&block].instructions.get(index) {
            Some(MI::Const { value: crate::mir::ConstValue::String(_), .. }) =>
                return TextOperand::String,
            // Only the left operand establishes String concatenation. The
            // caller checks the right operand on every corresponding Add.
            Some(MI::BinOp { op: crate::mir::BinaryOp::Add, lhs, .. }) if additions.insert(origin) =>
                origin = origins.origin(*lhs),
            _ => return TextOperand::Other,
        }
    }
    let Some(index) = function.params.iter().position(|parameter| *parameter == origin) else {
        return TextOperand::Other;
    };
    match function.signature.params.get(index) {
        Some(MirType::String) => TextOperand::String,
        Some(MirType::Unknown)
            if origin == original && function.metadata.declared_param_decls.get(index).is_some_and(|declaration|
                declaration.declared_type_name.is_none() && !declaration.implicit_receiver) =>
            TextOperand::UnannotatedFormal,
        _ => TextOperand::Other,
    }
}

impl ObjectTable {
    pub(super) fn read(module: &Value) -> Result<Self, String> {
        let mut table = Self::default();
        for row in array(module, "object_definitions")? {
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
        let name = handle_name(value)?;
        self.owner(name)?;
        Ok(MirType::Box(name.to_owned()))
    }

    /// A box named by a handle type or a callable owner.
    pub(super) fn owner(&self, name: &str) -> Result<u32, String> {
        let object = *self.by_name.get(name).ok_or_else(|| error("undeclared-object"))?;
        self.used.borrow_mut().insert(object);
        Ok(object)
    }

    /// The declared box of a row's `object` number, and its name.
    pub(super) fn object(&self, value: &Value) -> Result<(CanonicalObjectIdV1, &str), String> {
        let object = id(value, "object")?;
        let row = self.rows.get(&object).ok_or_else(|| error("undeclared-object"))?;
        self.used.borrow_mut().insert(object);
        Ok((CanonicalObjectIdV1::from_declaration_index(object as usize).ok_or_else(|| error("id-range"))?, &row.name))
    }

    /// A declared field `{object, ordinal}`.
    pub(super) fn field(&self, value: &Value) -> Result<CanonicalFieldRefV1, String> {
        fields(value, &["object", "ordinal"], &[])?;
        let (object, _) = self.object(value)?;
        let ordinal = id_value(&value["ordinal"])?;
        if ordinal as usize >= self.rows[&object.declaration_index()].fields.len() {
            return Err(error("field-ordinal"));
        }
        CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal as usize).ok_or_else(|| error("id-range"))
    }

    /// The Homes of one function and their boxes: an allocation's Normal
    /// result and the copies of it. Types follow the allocation, not the
    /// value table, which is only compared against them.
    fn homes<'a>(&'a self, function: &MirFunction) -> BTreeMap<ValueId, &'a str> {
        use crate::mir::instruction::InvokeOperation;
        let mut homes = BTreeMap::new();
        for (block, row) in function.blocks.iter() {
            let Some(MI::Invoke { operation: InvokeOperation::NewBox { object }, normal_landing, .. }) = &row.terminator else {
                continue;
            };
            let Some(declared) = self.rows.get(&object.declaration_index()) else { continue };
            for landed in function.blocks.get(normal_landing).into_iter().flat_map(|landing| &landing.instructions) {
                if let MI::InvokeNormalResult { invoke_block, dst } = landed {
                    if invoke_block == block {
                        homes.insert(*dst, declared.name.as_str());
                    }
                }
            }
        }
        let copies: Vec<_> = function.blocks.values().flat_map(|block| &block.instructions)
            .filter_map(|row| match row { MI::Copy { dst, src } => Some((*dst, *src)), _ => None })
            .collect();
        while let Some((dst, name)) = copies.iter()
            .find_map(|(dst, src)| (!homes.contains_key(dst)).then(|| homes.get(src).map(|name| (*dst, *name))).flatten())
        {
            homes.insert(dst, name);
        }
        homes
    }

    /// A box handle is a borrowed parameter or a Home. A borrowed one only
    /// ever bases an exact-slot write of its own box: it is not copied,
    /// passed, stored or returned, so it is never counted as an acquired
    /// Home. Each write stores an i64 under a Borrowed frame whose Fault edge
    /// only returns that frame's Fault. A Birth's receiver is a Home of its
    /// own box and its actuals are i64. Every Home's path is the closed walk's.
    pub(super) fn validate_handles(
        &self,
        function: &MirFunction,
        carriers: Option<&[hakorune_mir_ir::PhysicalCallableLaneCarrierV1]>,
        projected: &crate::mir::public_seed_profile::ProjectedResultsV1,
    ) -> Result<(), String> {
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
        let homes = self.homes(function);
        for (value, ty) in &function.metadata.value_types {
            // The reader already restored this built-in Array from its
            // Normal result. The box table describes user declarations.
            if projected.contains(*value) {
                continue;
            }
            if let MirType::Box(name) = ty {
                if handles.get(value).or_else(|| homes.get(value)) != Some(&name.as_str()) {
                    return Err(error("handle-definition"));
                }
            }
        }
        let mut frames = BTreeMap::new();
        for block in function.blocks.values() {
            for row in block.all_instructions() {
                if let MI::FaultFrameEnter { dst, mode } = row {
                    frames.insert(*dst, *mode);
                }
            }
        }
        // A field write or a Birth actual carries a constant, a backed i64
        // formal, or a copy of one.
        let integers = super::integers::IntegersV1::of(function, carriers);
        let integer = |value: &ValueId| integers.proves(*value, super::integers::IntegerProofV1::Direct);
        for block in function.blocks.values() {
            for row in block.all_instructions() {
                if let MI::Invoke { operation: InvokeOperation::Birth(birth), .. } = row {
                    if homes.get(&birth.receiver) != Some(&birth.key.owner()) {
                        return Err(error("birth-receiver"));
                    }
                    if !birth.arguments.iter().all(|argument| argument.value().as_ref().is_some_and(integer)) {
                        return Err(error("birth-argument-type"));
                    }
                }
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
                if !integer(&value) {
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

    /// A v3 String addition comes from its left operand. A concrete return
    /// signature must agree with the observed type.
    pub(super) fn validate_text(&self, wire: &Value, function: &MirFunction) -> Result<(), String> {
        let definitions = build_value_def_map(function);
        let mut origins = ValueOriginQueryContext::new(function, &definitions);
        for block in array(wire, "blocks")? {
            for row in array(block, "instructions")? {
                if row.get("cmp_kind").is_none() {
                    continue;
                }
                // The hint describes this existing Eq/Ne. It cannot type the
                // unannotated operand or select another MIR operation.
                let left = text_operand(function, &definitions, &mut origins, ValueId::new(id(row, "lhs")?));
                let right = text_operand(function, &definitions, &mut origins, ValueId::new(id(row, "rhs")?));
                if left == TextOperand::Other || right == TextOperand::Other
                    || (left != TextOperand::String && right != TextOperand::String)
                {
                    return Err(error("compare-kind-outside-profile"));
                }
            }
        }
        let types = &function.metadata.value_types;
        let hinted_text = |value: &ValueId| types.get(value) == Some(&MirType::String);
        for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
            match row {
                MI::Const { dst, value: crate::mir::ConstValue::String(_) } => {
                    if types.get(dst).is_some_and(|ty| *ty != MirType::String) {
                        return Err(error("text-type"));
                    }
                }
                MI::BinOp { dst, op, lhs, rhs } => {
                    let left = text_operand(function, &definitions, &mut origins, *lhs);
                    let right = text_operand(function, &definitions, &mut origins, *rhs);
                    let uses_text = left == TextOperand::String || right == TextOperand::String
                        || [dst, lhs, rhs].into_iter().any(hinted_text);
                    if uses_text && (*op != crate::mir::BinaryOp::Add || left != TextOperand::String
                        || right == TextOperand::Other
                        || types.get(dst).is_some_and(|ty| !matches!(ty, MirType::String | MirType::Unknown)))
                    {
                        return Err(error("text-operation"));
                    }
                }
                MI::Return { value } => {
                    let returns_text = value.is_some_and(|value|
                        text_operand(function, &definitions, &mut origins, value) == TextOperand::String);
                    let return_hint = value.as_ref().is_some_and(hinted_text);
                    let matches = match function.signature.return_type {
                        MirType::String => returns_text,
                        MirType::Unknown => !return_hint || returns_text,
                        _ => !returns_text && !return_hint,
                    };
                    if !matches {
                        return Err(error("text-return"));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// No declared box may go unreferenced.
    pub(super) fn verify_used(&self) -> Result<(), String> {
        if self.used.borrow().len() != self.rows.len() {
            return Err(error("unreferenced-object"));
        }
        Ok(())
    }
}
