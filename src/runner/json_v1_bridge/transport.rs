//! Data-only fallible document reader. No module or source authority escapes.
use crate::mir::{BasicBlock, BasicBlockId, EffectMask, FunctionSignature, MirFunction, ValueId};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod array_read_tests;
#[cfg(test)]
mod array_seed_tests;
#[cfg(test)]
mod array_write_tests;
#[cfg(test)]
mod box_life_tests;
#[cfg(test)]
mod box_tests;
mod box_operation;
mod correspondence;
mod entry;
mod exit;
mod integers;
mod instruction;
mod objects;
mod plugin;
mod seed_admission;
mod shape;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod written_box_tests;
mod unique_json;
use seed_admission::SeedAdmissionV1;
use shape::*;

pub fn parse_canonical_document_transport_v1(json: &str) -> Result<Value, String> {
    let document = parse_wire_json(json)?;
    validate_canonical_document_transport_v1(&document)?;
    Ok(document)
}

fn validate_canonical_document_transport_v1(document: &Value) -> Result<(), String> {
    validate_canonical_document_from_source(document, None)
}

pub(crate) fn validate_canonical_document_from_source(
    document: &Value,
    source: Option<&crate::mir::instruction::PluginInvokeV1>,
) -> Result<(), String> {
    match SeedAdmissionV1::implied_by(&document["canonical_transport_v1"]) {
        Some(admission) => admit(document, source, admission).map(drop),
        None => decode_canonical_document(document, source, None).map(drop),
    }
}

/// The writer's own check of an executable root it wrote, v2 or v3: the
/// seed entry's rules, so the bytes it writes are the bytes the entry runs.
pub(crate) fn validate_seed_document_from_source(
    document: &Value,
    source: Option<&crate::mir::instruction::PluginInvokeV1>,
) -> Result<(), String> {
    let admission = SeedAdmissionV1::for_entry(&document["canonical_transport_v1"])?;
    admit(document, source, admission).map(drop)
}

/// The root of a seed that passed every reader check, including its closed
/// ownership walk, and every content rule of `SeedAdmissionV1`. Only that
/// owner makes one, and the physical issue reads it unchanged; no other
/// function can be substituted.
pub(crate) struct VerifiedSeedRootV1(MirFunction);

impl VerifiedSeedRootV1 {
    pub(crate) fn function(&self) -> &MirFunction {
        &self.0
    }
}

/// Independently validated executable transport: the seed owner decides
/// by the document's content. Other canonical documents keep their
/// inspection-only contract.
pub(crate) fn decode_string_seed(document: &Value) -> Result<VerifiedSeedRootV1, String> {
    let admission = SeedAdmissionV1::for_entry(&document["canonical_transport_v1"])?;
    admit(document, None, admission)
}

/// One read under the seed owner: its whole-document rule before any
/// function is decoded, then its content rules on the verified root.
fn admit(
    document: &Value,
    source: Option<&crate::mir::instruction::PluginInvokeV1>,
    admission: SeedAdmissionV1,
) -> Result<VerifiedSeedRootV1, String> {
    let functions = decode_canonical_document(document, source, Some(&admission))?;
    admission.root(functions)
}

pub(crate) fn parse_wire_json(json: &str) -> Result<Value, String> {
    unique_json::parse(json)
}

/// Every function of one document, verified and in document order. The
/// version selects the grammar only; whether the document runs is the seed
/// owner's question, asked before any function is decoded and of each
/// decoded function before its verification.
fn decode_canonical_document(
    document: &Value,
    source: Option<&crate::mir::instruction::PluginInvokeV1>,
    admission: Option<&SeedAdmissionV1>,
) -> Result<Vec<MirFunction>, String> {
    if document["schema_version"] != "1.0" {
        return Err(error("schema"));
    }
    if document.get("object_definitions").is_some() {
        return Err(error("object-definitions-placement"));
    }
    let module = &document["canonical_transport_v1"];
    let version = VersionV1::read(module)?;
    // The version decides the keys: v3 alone carries the declaration table.
    let keys: &[&str] = if version == VersionV1::Boxes {
        &["version", "module_name", "callable_definitions", "object_definitions"]
    } else {
        &["version", "module_name", "callable_definitions"]
    };
    fields(module, keys, &[])?;
    let profile = ProfileV1 {
        version,
        objects: (version == VersionV1::Boxes).then(|| objects::ObjectTable::read(module)).transpose()?,
    };
    string(module, "module_name")?;
    let functions = array(document, "functions")?;
    let mut by_name = BTreeMap::new();
    for function in functions {
        let name = string(function, "name")?;
        if by_name.insert(name, function).is_some() {
            return Err(error("duplicate-function"));
        }
    }
    let mut definitions = BTreeMap::new();
    let mut symbols = BTreeMap::new();
    for row in array(module, "callable_definitions")? {
        fields(row, &["key", "symbol"], &[])?;
        let key = key(&row["key"])?;
        let symbol = string(row, "symbol")?;
        let function = by_name
            .get(symbol)
            .ok_or_else(|| error("foreign-definition-symbol"))?;
        let count = array(function, "params")?.len();
        let implicit = usize::from(matches!(key.0, "instance_box_method" | "birth_constructor"));
        if count != key.3 as usize + implicit {
            return Err(error("definition-arity"));
        }
        // A v3 receiver is a declared box: its owner and first parameter.
        if let (Some(objects), 1) = (&profile.objects, implicit) {
            objects.owner(key.1)?;
            let receiver = &function["metadata"]["canonical_transport_v1"]["signature"]["params"][0];
            if objects.handle(receiver)? != crate::mir::MirType::Box(key.1.to_owned()) {
                return Err(error("receiver-type"));
            }
        }
        if definitions.insert(key, *function).is_some() || symbols.insert(symbol, key).is_some() {
            return Err(error("duplicate-definition"));
        }
    }
    if let Some(admission) = admission {
        admission.document(functions, &definitions, profile.objects.as_ref())?;
    }
    let mut plugin_table = plugin::PluginTable::bind(document, version, source)?;
    let mut verified = Vec::with_capacity(functions.len());
    for function in functions {
        let name = string(function, "name")?;
        verified.push(
            validate_function(function, &definitions, &symbols, &profile, plugin_table.as_mut(), admission)
                .map_err(|reason| format!("{reason} function={name}"))?,
        );
    }
    if let Some(table) = plugin_table {
        table.verify_used()?;
    }
    if let Some(objects) = &profile.objects {
        objects.verify_used()?;
        integers::verify_integer_operations(&verified, &definitions)?;
    }
    Ok(verified.into_iter().map(|decoded| decoded.function).collect())
}

/// What one document's version permits, with the v3 declaration table.
struct ProfileV1 {
    version: VersionV1,
    objects: Option<objects::ObjectTable>,
}

impl ProfileV1 {
    /// A wire type: a declared box handle only in v3, `"string"` from v2.
    fn ty(&self, value: &Value) -> Result<crate::mir::MirType, String> {
        match &self.objects {
            Some(objects) if value.is_object() => objects.handle(value),
            _ => transport_type(value, self.version.strings()),
        }
    }
}

type Definitions<'a> = BTreeMap<(&'a str, &'a str, &'a str, u32), &'a Value>;
/// Each defined function's checked canonical key, by its symbol.
type Symbols<'a> = BTreeMap<&'a str, (&'a str, &'a str, &'a str, u32)>;

struct DecodedFunction {
    function: MirFunction,
    carriers: Option<Vec<hakorune_mir_ir::PhysicalCallableLaneCarrierV1>>,
}

fn validate_function(
    value: &Value,
    definitions: &Definitions<'_>,
    symbols: &Symbols<'_>,
    profile: &ProfileV1,
    mut plugin_table: Option<&mut plugin::PluginTable>,
    admission: Option<&SeedAdmissionV1>,
) -> Result<DecodedFunction, String> {
    let name = string(value, "name")?;
    let metadata = &value["metadata"];
    // A v3 function carries only what its reader reads; any other row (an
    // obligation written beside it, a placement fact) is refused, never
    // skipped. v1 and v2 keep their open metadata.
    if profile.objects.is_some() {
        fields(metadata, &["canonical_transport_v1", "value_types", "declared_param_decls"], &[])?;
    }
    let contract = &metadata["canonical_transport_v1"];
    fields(
        contract,
        &[
            "signature",
            "entry_block",
            "next_value_id",
            "locals",
            "physical_param_carriers",
            "source_file",
            "line_number",
            "declared_params",
            "block_spans",
        ],
        // Only v3 keeps a source return annotation, and only when there is one.
        if profile.objects.is_some() { &["declared_return_type_name"] } else { &[] },
    )?;
    let signature = &contract["signature"];
    fields(
        signature,
        &["name", "params", "return_type", "effects_bits"],
        &[],
    )?;
    if string(signature, "name")? != name {
        return Err(error("signature-name"));
    }
    let types = array(signature, "params")?
        .iter()
        .map(|value| profile.ty(value))
        .collect::<Result<Vec<_>, _>>()?;
    let params = array(value, "params")?
        .iter()
        .map(id_value)
        .collect::<Result<Vec<_>, _>>()?;
    if params.len() != types.len() {
        return Err(error("signature-arity"));
    }
    // A v3 instance or Birth definition's implicit receiver, by the key
    // checked for this very symbol: never by its name or a flag alone.
    let receiver = profile.objects.as_ref()
        .and(symbols.get(name))
        .filter(|key| matches!(key.0, "instance_box_method" | "birth_constructor"))
        .map(|key| key.1);
    let carriers = validate_carriers(contract, &types, receiver)?;
    nullable_string(contract, "source_file")?;
    if !contract["line_number"].is_null() {
        id(contract, "line_number")?;
    }
    let mut declarations = Vec::new();
    for declaration in array(contract, "declared_params")? {
        fields(
            declaration,
            &["name", "declared_type_name", "implicit_receiver"],
            &[],
        )?;
        nullable_string(declaration, "declared_type_name")?;
        declarations.push(crate::mir::function::MirParamDecl {
            name: string(declaration, "name")?.to_owned(),
            declared_type_name: declaration["declared_type_name"].as_str().map(str::to_owned),
            implicit_receiver: boolean(declaration, "implicit_receiver")?,
        });
    }
    let entry = BasicBlockId::new(id(contract, "entry_block")?);
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.into(),
            params: types,
            return_type: profile.ty(&signature["return_type"])?,
            effects: effects(signature)?,
        },
        entry,
    );
    function.blocks.clear();
    function.params = params.iter().copied().map(ValueId::new).collect();
    if profile.objects.is_some() {
        entry::restore_contracts(&mut function, declarations, receiver.is_some(), carriers.as_deref())?;
    }
    function.next_value_id = id(contract, "next_value_id")?;
    function.locals = array(contract, "locals")?
        .iter()
        .map(|value| profile.ty(value))
        .collect::<Result<_, _>>()?;
    let mut defined = BTreeSet::new();
    for param in &params {
        if !defined.insert(*param) {
            return Err(error("duplicate-parameter"));
        }
    }
    let mut used = BTreeSet::new();
    for block in array(value, "blocks")? {
        fields(block, &["id", "instructions"], &[])?;
        let block_id = BasicBlockId::new(id(block, "id")?);
        let mut bb = BasicBlock::new(block_id);
        let rows = array(block, "instructions")?;
        if rows.is_empty() {
            return Err(error("empty-block"));
        }
        for (index, row) in rows.iter().enumerate() {
            let instruction = instruction::parse(row, definitions, profile, plugin_table.as_deref_mut())?;
            if matches!(
                instruction,
                crate::mir::MirInstruction::Return { .. }
                    | crate::mir::MirInstruction::ReturnFault { .. }
                    | crate::mir::MirInstruction::Invoke { .. }
                    | crate::mir::MirInstruction::Branch { .. }
                    | crate::mir::MirInstruction::Jump { .. }
            ) != (index + 1 == rows.len())
            {
                return Err(error("terminator-order"));
            }
            if let Some(dst) = instruction.dst_value() {
                if !defined.insert(dst.as_u32()) {
                    return Err(error("duplicate-destination"));
                }
            }
            used.extend(
                instruction
                    .used_values()
                    .iter()
                    .map(|operand| operand.as_u32()),
            );
            bb.add_instruction(instruction);
        }
        if function.blocks.insert(block_id, bb).is_some() {
            return Err(error("duplicate-block"));
        }
    }
    if !function.blocks.contains_key(&entry) {
        return Err(error("missing-entry"));
    }
    if defined
        .iter()
        .chain(&used)
        .any(|id| *id >= function.next_value_id)
        || used.iter().any(|id| !defined.contains(id))
    {
        return Err(error("value-bound-or-definition"));
    }
    let type_rows = metadata["value_types"]
        .as_object()
        .ok_or_else(|| error("value-types"))?;
    for (key, value) in type_rows {
        let id: u32 = key.parse().map_err(|_| error("value-type-id"))?;
        if key != &id.to_string() || id >= function.next_value_id {
            return Err(error("foreign-value-type"));
        }
        let ty = if plugin_table.is_some() {
            plugin::value_type(value)?
        } else {
            profile.ty(value)?
        };
        function
            .metadata
            .value_types
            .insert(ValueId::new(id), ty);
    }
    // An Array result's kind is its producer's Normal projection. The table
    // never restates it (a fake `i64`, `handle` or `unknown` row is refused);
    // the projection, not the table, restores its internal type.
    let projected = crate::mir::public_seed_profile::ProjectedResultsV1::of(&function);
    if !projected.restore(&mut function) {
        return Err(error("projected-result-type"));
    }
    correspondence::validate(value, &function, definitions, profile)?;
    validate_spans(contract, &function)?;
    correspondence::validate_return_env(contract, &function)?;
    if let Some(objects) = &profile.objects {
        objects.validate_handles(&function, carriers.as_deref(), &projected)?;
        exit::restore_exit_contract(&mut function, contract, carriers.as_deref())?;
        objects.validate_text(value, &function)?;
        crate::mir::public_seed_profile::verify_document_string_operands(&function)?;
    }
    if let Some(admission) = admission {
        admission.function(contract, &function)?;
    }
    crate::mir::MirVerifier::new_strict()
        .verify_function(&function)
        .map_err(|errors| format!("{}: {errors:?}", error("structural-verification")))?;
    crate::mir::ownership_ssa::verify_closed_homes(&function, carriers.as_deref())
        .map_err(|issue| format!("{}: {issue:?}", error("closed-ownership")))?;
    Ok(DecodedFunction { function, carriers })
}

/// The checked carrier list, `None` when the document gives none (no
/// information, never a proof). A carrier rides an integer or unknown formal
/// or, in v3 only, the implicit receiver of an instance or Birth definition:
/// its declared box handle on the existing i64 lane, the first formal and the
/// only declaration marked as the receiver.
fn validate_carriers(
    contract: &Value,
    types: &[crate::mir::MirType],
    receiver: Option<&str>,
) -> Result<Option<Vec<hakorune_mir_ir::PhysicalCallableLaneCarrierV1>>, String> {
    use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;
    let Some(carriers) = contract["physical_param_carriers"].as_array() else {
        if contract["physical_param_carriers"].is_null() {
            return Ok(None);
        }
        return Err(error("missing-physical-carriers"));
    };
    if carriers.len() != types.len() {
        return Err(error("carrier-arity"));
    }
    let declared = array(contract, "declared_params")?;
    let mut checked = Vec::with_capacity(carriers.len());
    for (index, (carrier, ty)) in carriers.iter().zip(types).enumerate() {
        let lane = match carrier.as_str() {
            Some("existing_callable_i64") => Lane::ExistingCallableI64,
            Some("u64_bits_on_i64") => Lane::U64BitsOnI64,
            Some("borrowed_tagged_value") => Lane::BorrowedTaggedValue,
            _ => return Err(error("carrier-type")),
        };
        let scalar = matches!(ty, crate::mir::MirType::Integer | crate::mir::MirType::Unknown);
        let receiver_lane = index == 0
            && lane == Lane::ExistingCallableI64
            && receiver.is_some_and(|owner| *ty == crate::mir::MirType::Box(owner.to_owned()))
            && declared.iter().enumerate().all(|(at, row)| row["implicit_receiver"] == (at == 0));
        if !scalar && !receiver_lane {
            return Err(error("carrier-type"));
        }
        checked.push(lane);
    }
    Ok(Some(checked))
}

fn validate_spans(contract: &Value, function: &MirFunction) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for row in array(contract, "block_spans")? {
        fields(
            row,
            &[
                "block",
                "instructions",
                "terminator",
                "return_env",
                "return_env_layout",
            ],
            &[],
        )?;
        let block_id = BasicBlockId::new(id(row, "block")?);
        if !seen.insert(block_id) {
            return Err(error("duplicate-span-block"));
        }
        let block = function
            .blocks
            .get(&block_id)
            .ok_or_else(|| error("foreign-span-block"))?;
        if array(row, "instructions")?.len() != block.instructions.len() {
            return Err(error("span-alignment"));
        }
        if array(row, "instructions")?.iter().any(Value::is_null) {
            return Err(error("missing-instruction-span"));
        }
        for span in array(row, "instructions")?
            .iter()
            .chain(std::iter::once(&row["terminator"]))
        {
            if span.is_null() {
                continue;
            }
            fields(span, &["start", "end", "line", "column"], &[])?;
            let start = span["start"].as_u64().ok_or_else(|| error("span-start"))?;
            let end = span["end"].as_u64().ok_or_else(|| error("span-end"))?;
            if start > end || span["line"].as_u64().is_none() || span["column"].as_u64().is_none() {
                return Err(error("span-range"));
            }
        }
    }
    if seen.len() != function.blocks.len() {
        return Err(error("missing-span-block"));
    }
    Ok(())
}
