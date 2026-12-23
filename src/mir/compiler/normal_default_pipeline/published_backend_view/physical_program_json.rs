//! Closed JSON transport for the final lifecycle physical program.
//!
//! This deliberately does not share generic MIR JSON: generic egress changes
//! function and PHI order, while this transport preserves issued physical order.

use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::instruction::plugin_wire::PluginWireDeclarations;
use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::mir::edge_args::JumpArgsLayout;
use crate::mir::instruction::{FaultFrameMode, InvokeOperation};
use crate::mir::{BasicBlockId, BinaryOp, Callee, ConstValue, EdgeArgs, MirInstruction, ValueId};
use hakorune_mir_defs::CanonicalFieldRefV1;

use super::physical_abi::{
    PublishedLifecycleOperationDiagnosticSiteV1, PublishedLifecyclePhysicalAbiInputV1,
};
use super::physical_program::{
    typed_bool_not, PublishedLifecyclePhysicalFunctionV1, PublishedLifecyclePhysicalProgramV1,
};

#[path = "physical_program_json_call_transport.rs"]
mod call_transport;
#[path = "physical_program_json_numeric.rs"]
mod numeric;
#[path = "physical_program_json_object_return.rs"]
mod object_return;
#[path = "physical_program_json_operation.rs"]
mod operation;
#[cfg(test)]
pub(super) use call_transport::corroborate_function as corroborate_borrowed_function_snapshot;
#[cfg(test)]
pub(super) use object_return::encode_object_return;
use operation::encode_invoke;

const SCHEMA: &str = "hako.published-lifecycle-physical-program.v2";

#[cfg(test)]
pub(super) fn emit_lifecycle_physical_program_value(
    program: &PublishedLifecyclePhysicalProgramV1<'_>,
    abi_input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>,
) -> Result<Value, String> {
    emit_program_with_coordinates(program, abi_input).map(|(wire, _)| wire)
}

fn emit_program_with_coordinates(
    program: &PublishedLifecyclePhysicalProgramV1<'_>,
    abi_input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>,
) -> Result<(Value, Vec<BoolNotProjection>), String> {
    call_transport::verify_borrowed_projection(program, abi_input)?;
    encode_program(
        program.functions(),
        abi_input,
        abi_input.map(PublishedLifecyclePhysicalAbiInputV1::diagnostic_sites),
    )
}

fn encode_program(
    physical_functions: &[PublishedLifecyclePhysicalFunctionV1<'_>],
    abi_input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>,
    diagnostic_sites: Option<&[PublishedLifecycleOperationDiagnosticSiteV1]>,
) -> Result<(Value, Vec<BoolNotProjection>), String> {
    let coordinates = physical_functions.iter().map(BoolNotProjection::issue)
        .collect::<Result<Vec<_>, _>>()?;
    let (births, ordinary) = function_ordinals(physical_functions)?;
    let mut plugin_declarations = PluginWireDeclarations::default();
    let functions = physical_functions
        .iter()
        .zip(&coordinates)
        .enumerate()
        .map(|(function_ordinal, (function, coordinates))| {
            if !function.role().read_result_matches_declaration_v1() { return Err(fault("ordinary-result-kind")); }
            let function_ordinal = u32::try_from(function_ordinal)
                .map_err(|_| fault("function-ordinal"))?;
            let blocks = function
                .blocks()
                .iter()
                .map(|block| {
                    let mut instructions = Vec::new();
                    for row in block.instructions() {
                        let original = row.instruction();
                        if coordinates.encode(block.id(), row.index(), original, function, &mut instructions)? {
                            continue;
                        }
                        let coordinate = (block.id(), row.index());
                        instructions.push(json!({
                            "index": coordinates.index(coordinate.0, coordinate.1)?,
                            "instruction": encode_instruction(
                                row.field_ref(), row.projected_instruction().as_ref(), &births,
                                function_ordinal,
                                diagnostic_site(diagnostic_sites, function_ordinal, coordinate.0.0, coordinate.1, original)?,
                                abi_input,
                                &ordinary,
                                Some((physical_functions, function, coordinate, coordinates)),
                                &mut plugin_declarations,
                            )?,
                        }));
                    }
                    Ok(json!({
                        "id": block.id().0,
                        "instructions": instructions,
                        "terminator": {
                            "index": coordinates.index(block.id(), block.terminator().index())?,
                            "instruction": encode_instruction(
                                block.terminator().field_ref(), block.terminator().projected_instruction().as_ref(),
                                &births, function_ordinal,
                                diagnostic_site(
                                    diagnostic_sites, function_ordinal, block.id().0,
                                    block.terminator().index(), block.terminator().instruction(),
                                )?,
                                abi_input,
                                &ordinary,
                                Some((physical_functions, function, (block.id(), block.terminator().index()), coordinates)),
                                &mut plugin_declarations,
                            )?,
                        },
                        "edges": block.edges().iter().map(encode_edge).collect::<Vec<_>>(),
                    }))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let mut wire = json!({
                "name": function.name(),
                "role": function.role().wire_name(),
                "receiver": function.role().receiver_value(function.params()).map(|value| value.0),
                "receiver_object": function
                    .role()
                    .receiver_object()
                    .map(|object| object.declaration_index()),
                "params": call_transport::encode_parameters(function, function_ordinal, abi_input)?,
                "entry": function.entry().0,
                "blocks": blocks,
            });
            if let Some(kind) = function.role().unsupported_result_kind() {
                wire["result_kind"] = json!(kind);
            }
            if let Some(result) = function.role().ordinary_result() {
                call_transport::encode_result_support_v1(result, &mut wire)?;
            }
            Ok(wire)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let declarations = plugin_declarations.into_physical_rows().map_err(|issue| fault(&issue))?;
    let mut wire = json!({ "schema": SCHEMA, "functions": functions });
    if !declarations.is_empty() {
        wire["plugin_declarations"] = Value::Array(declarations);
    }
    Ok((wire, coordinates))
}

// This expansion reuses the Bool equality wire operation without altering the source MIR.
#[derive(Default)]
struct BoolNotProjection {
    blocks: BTreeMap<BasicBlockId, (u32, ValueId)>,
}

impl BoolNotProjection {
    fn issue(function: &PublishedLifecyclePhysicalFunctionV1<'_>) -> Result<Self, String> {
        let first_not = function.blocks().iter().filter_map(|block| {
            let row = block.instructions().iter().find(|row|
                typed_bool_not(row.instruction(), function.value_types()).is_some())?;
            Some((block.id(), row.index()))
        });
        let mut first_not = first_not.peekable();
        if first_not.peek().is_none() {
            return Ok(Self::default());
        }

        let (definitions, _) = crate::mir::value_origin::indexed_value_definitions(function.function());
        let uses = function.function().blocks.values()
            .flat_map(crate::mir::BasicBlock::all_instructions)
            .flat_map(MirInstruction::used_values);
        let max_id = definitions.keys().chain(function.value_types().keys()).copied()
            .chain(uses).map(|id| id.0).max().unwrap_or_default();
        let mut next = max_id;
        let mut blocks = BTreeMap::new();
        for (block, index) in first_not {
            next = next.checked_add(1).ok_or_else(|| fault("bool-not-value-id"))?;
            blocks.insert(block, (index, ValueId(next)));
        }
        Ok(Self { blocks })
    }

    fn index(&self, block: BasicBlockId, source_index: u32) -> Result<u32, String> {
        // The C wire uses dense indices. Source evidence always keeps its original index.
        let offset = u32::from(self.blocks.get(&block).is_some_and(|(first, _)| *first <= source_index));
        source_index.checked_add(offset).ok_or_else(|| fault("instruction-index"))
    }

    fn encode(
        &self,
        block: BasicBlockId,
        index: u32,
        row: &MirInstruction,
        function: &PublishedLifecyclePhysicalFunctionV1<'_>,
        instructions: &mut Vec<Value>,
    ) -> Result<bool, String> {
        let Some((dst, operand)) = typed_bool_not(row, function.value_types()) else {
            return Ok(false);
        };
        let (first, false_value) = self.blocks.get(&block).ok_or_else(|| fault("bool-not-block"))?;
        if index == *first {
            instructions.push(json!({
                "index": index,
                "instruction": encode_bool_constant(*false_value, false),
            }));
        }
        instructions.push(json!({
            "index": self.index(block, index)?,
            "instruction": encode_comparison(dst, operand, *false_value, "eq"),
        }));
        Ok(true)
    }
}

/// The executable seed profile has no source-derived layouts or parameter
/// carriers. External calls carry declarations bound to the selected target.
pub(crate) struct PortableStringPhysicalInput(String);

impl PortableStringPhysicalInput {
    pub(crate) fn json(&self) -> &str {
        &self.0
    }
}

/// Both verified source output and reconstructed seed data use this physical
/// projection. It is independent of the source-only finalization handoff.
pub(crate) fn issue_portable_string_input(
    root: &crate::mir::MirFunction,
) -> Result<PortableStringPhysicalInput, String> {
    use super::compiled_entry_contract::CompiledEntryRootResultV1;
    use super::physical_program::{
        issue_function_with_module, PublishedLifecyclePhysicalFunctionRoleV1,
    };
    if !crate::mir::public_seed_profile::supports(root) {
        return Err(fault("portable-string-profile"));
    }
    crate::mir::public_seed_profile::verify_scalar_operands(root)?;
    let physical = issue_function_with_module(
        None,
        root,
        PublishedLifecyclePhysicalFunctionRoleV1::Root {
            result: CompiledEntryRootResultV1::I64,
        },
        &[],
        None,
        None,
    )?;
    let functions = std::slice::from_ref(&physical);
    let sites = super::physical_abi::issue_diagnostic_sites(functions)?;
    let (mut root, _) = encode_program(functions, None, Some(&sites))?;
    root["process_result_site"] = json!(sites.len());
    root["fault_abi_version"] = json!(1);
    root["storage_profile"] = json!(1);
    root["layouts"] = json!([]);
    serde_json::to_string(&root)
        .map(PortableStringPhysicalInput)
        .map_err(|issue| fault(&format!("serialize:{issue}")))
}

/// Extends the issued program transport with layout rows from the same final
/// view and the runtime-owned FaultFrame ABI revision. Uses the retained
/// program and argument relations without source reclassification.
pub(crate) fn emit_lifecycle_physical_abi_json(
    input: &PublishedLifecyclePhysicalAbiInputV1<'_>,
) -> Result<String, String> {
    let (mut root, coordinates) = emit_program_with_coordinates(input.program(), Some(input))?;
    let object = root.as_object_mut().ok_or_else(|| fault("program-root"))?;
    if !input.usize_returns().is_empty() {
        let functions = object.get_mut("functions").and_then(Value::as_array_mut)
            .ok_or_else(|| fault("usize-return-functions"))?;
        let contracts = encode_usize_returns(input, functions, &coordinates)?;
        object.insert("return_contracts".into(), Value::Array(contracts));
    }
    if let Some(rows) = input.program().dynamic_dispatch_wire_v1(input.has_program_dispatch_layouts_v1())? {
        let functions = object.get("functions").and_then(Value::as_array)
            .ok_or_else(|| fault("dynamic-dispatch-target"))?;
        for row in &rows {
            let target = row["target"].as_u64().and_then(|index| functions.get(index as usize))
                .and_then(|target| target["params"].as_array())
                .ok_or_else(|| fault("dynamic-dispatch-target"))?;
            let parameters = row["parameters"].as_array()
                .ok_or_else(|| fault("dynamic-dispatch-parameters"))?;
            if parameters.len() != target.len() || parameters.iter().zip(target).any(|(kind, param)| {
                match kind.as_u64() {
                    Some(0) => param["representation"] != "borrowed_kind_payload_v1"
                        || ["text_view", "integer_view", "bool_view", "object_view", "finite_domain"]
                            .iter().any(|field| !param[*field].is_null()),
                    Some(1) => param["representation"] != "i64",
                    _ => true,
                }
            }) {
                return Err(fault("dynamic-dispatch-parameter-representation"));
            }
        }
        object.insert("dynamic_dispatch".into(), Value::Array(rows));
    }
    object.insert(
        "process_result_site".into(),
        json!(input.process_result_site()),
    );
    object.insert("fault_abi_version".into(), json!(input.fault_abi_version()));
    object.insert(
        "storage_profile".into(),
        json!(input
            .storage_profile()
            .ok_or_else(|| fault("storage-profile-missing"))?),
    );
    object.insert(
        "layouts".into(),
        Value::Array(
            input
                .layouts()
                .iter()
                .map(|layout| {
                    let mut row = json!({
                        "object_id": layout.object_id(),
                        "runtime_type_id": layout.runtime_type_id(),
                        "field_count": layout.field_count(),
                        "fields": layout.fields().iter().map(|field| json!({
                            "declaration_ordinal": field.declaration_ordinal(),
                            "runtime_slot": field.runtime_slot(),
                            "storage_kind": field.storage_kind(),
                        })).collect::<Vec<_>>(),
                        "owned_residences": layout.owned_residences(),
                        "owned_object_residences": layout.owned_object_residences().iter()
                            .map(|(ordinal, child)| json!({"field_ordinal": ordinal, "child_object_id": child}))
                            .collect::<Vec<_>>(),
                    });
                    if let Some(plan) = layout.direct_placement() {
                        let mut end: Vec<_> = plan.children.iter().rev().map(|(field, child)| json!({
                            "kind": "object_field", "field_ordinal": field,
                            "child_object_id": child.declaration_index(),
                        })).collect();
                        end.push(json!({"kind": "release_outer"}));
                        row.as_object_mut().expect("object row").insert("placement".into(), json!({
                            "kind": "direct_v0", "representation": "unique_pointer_word_v0",
                            "target_layout": crate::mir::function::DirectObjectPlacementV1::TARGET,
                            "descriptor_object_id": layout.object_id(), "size": plan.size, "align": plan.align,
                            "parent_offset": 0, "cursor_offset": 8, "field_offsets": plan.field_offsets,
                            "end": end,
                        }));
                    }
                    row
                })
                .collect(),
        ),
    );
    serde_json::to_string(&root).map_err(|error| fault(&format!("serialize:{error}")))
}

fn encode_usize_returns(
    input: &PublishedLifecyclePhysicalAbiInputV1<'_>,
    functions: &mut [Value],
    coordinates: &[BoolNotProjection],
) -> Result<Vec<Value>, String> {
    input.usize_returns().iter().map(|row| {
        let function = functions.get_mut(row.function as usize)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| fault("usize-return-function"))?;
        if function.insert("declared_result_type".into(), json!(row.contract.declared_type_name)).is_some() {
            return Err(fault("usize-return-declaration-drift"));
        }
        let blocks = function.get_mut("blocks").and_then(Value::as_array_mut)
            .ok_or_else(|| fault("usize-return-blocks"))?;
        let exits = row.exits.iter().map(|exit| {
            let block = blocks.iter_mut()
                .find(|block| block["id"].as_u64() == Some(u64::from(exit.block)))
                .ok_or_else(|| fault("usize-return-block"))?;
            let wire_index = coordinates[row.function as usize]
                .index(crate::mir::BasicBlockId(exit.block), exit.instruction)?;
            let terminal = &mut block["terminator"];
            if terminal["index"].as_u64() != Some(u64::from(wire_index))
                || terminal["instruction"]["op"] != "return"
                || terminal["instruction"]["value"].as_u64() != Some(u64::from(exit.value.0))
                || terminal["instruction"].get("contract_site").is_some()
            {
                return Err(fault("usize-return-coordinate-drift"));
            }
            terminal["instruction"]["contract_site"] = json!(exit.site);
            Ok(json!({
                "block": exit.block,
                "instruction": wire_index,
                "value": exit.value.0,
                "source": format!("{:?}", exit.source.node().segments()),
                "site": exit.site,
            }))
        }).collect::<Result<Vec<_>, String>>()?;
        Ok(json!({
            "function": row.function,
            "contract_id": row.contract.contract_id,
            "declared_type": row.contract.declared_type_name,
            "runtime_check": row.contract.runtime_check_required,
            "proof_elision": row.contract.proof_elision_allowed,
            "target_bits": row.target_bits,
            "min": row.min,
            "max": row.max,
            "exits": exits,
        }))
    }).collect()
}

fn function_ordinals(
    functions: &[PublishedLifecyclePhysicalFunctionV1<'_>],
) -> Result<
    (
        BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
        BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
    ),
    String,
> {
    let mut births = BTreeMap::new();
    let mut ordinary = BTreeMap::new();
    for (ordinal, function) in functions.iter().enumerate() {
        let ordinal = u32::try_from(ordinal).map_err(|_| fault("function-ordinal"))?;
        if let Some(key) = function.role().birth_target() {
            if births.insert(key.clone(), ordinal).is_some() {
                return Err(fault("duplicate-birth-target"));
            }
        }
        if let Some(key) = function.role().ordinary_target() {
            if ordinary.insert(key.clone(), ordinal).is_some() {
                return Err(fault("duplicate-ordinary-target"));
            }
        }
    }
    Ok((births, ordinary))
}

fn encode_edge(edge: &super::physical_program::PublishedLifecyclePhysicalEdgeV1) -> Value {
    json!({ "target": edge.target().0, "args": edge.args().map(encode_edge_args) })
}

fn encode_edge_args(args: &EdgeArgs) -> Value {
    json!({
        "layout": match args.layout {
            JumpArgsLayout::CarriersOnly => "carriers_only",
            JumpArgsLayout::ExprResultPlusCarriers => "expr_result_plus_carriers",
        },
        "values": args.values.iter().map(|value| value.0).collect::<Vec<_>>(),
    })
}

fn encode_bool_constant(dst: ValueId, boolean: bool) -> Value {
    json!({ "op": "const_bool", "dst": dst.0, "value": boolean })
}

fn encode_comparison(dst: ValueId, lhs: ValueId, rhs: ValueId, predicate: &str) -> Value {
    json!({ "op": "compare", "dst": dst.0, "lhs": lhs.0, "rhs": rhs.0, "predicate": predicate })
}

/// The ordinary-call corroboration pair: the published function table and
/// the caller row whose sealed `value_types` names each actual. Only the
/// `InvokeOperation::Call` arm consumes it.
type CallContext<'module> = (
    &'module [PublishedLifecyclePhysicalFunctionV1<'module>],
    &'module PublishedLifecyclePhysicalFunctionV1<'module>,
    (crate::mir::BasicBlockId, u32),
    &'module BoolNotProjection,
);

#[allow(clippy::too_many_arguments)]
fn encode_instruction(
    field_ref: Option<CanonicalFieldRefV1>,
    instruction: &MirInstruction,
    births: &BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
    caller_function_index: u32,
    diagnostic_site: Option<u64>,
    abi_input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>,
    ordinary: &BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
    call_context: Option<CallContext<'_>>,
    plugin_declarations: &mut PluginWireDeclarations,
) -> Result<Value, String> {
    if let Some(row) = crate::mir::public_seed_profile::encode_string_read(instruction) {
        return Ok(row);
    }
    Ok(match instruction {
        MirInstruction::Const {
            dst,
            value: ConstValue::Bool(boolean),
        } => encode_bool_constant(*dst, *boolean),
        MirInstruction::Const {
            dst,
            value: ConstValue::Integer(integer),
        } => json!({ "op": "const_i64", "dst": value(dst), "value": integer }),
        MirInstruction::Const {
            dst,
            value: ConstValue::String(text),
        } => json!({ "op": "const_string", "dst": value(dst), "value": text }),
        MirInstruction::Const {
            dst,
            value: ConstValue::Null,
        } => json!({ "op": "const_null", "dst": value(dst) }),
        MirInstruction::Const {
            dst,
            value: ConstValue::Float(float),
        } => const_f64_bits_row(dst, *float),
        MirInstruction::Const {
            dst,
            value: ConstValue::Void,
        } => json!({ "op": "const_unit", "dst": value(dst) }),
        MirInstruction::BinOp { dst, op, lhs, rhs } => {
            let operator = match op {
                BinaryOp::Add => "add",
                BinaryOp::Mul => "mul",
                BinaryOp::Sub => "sub",
                BinaryOp::Div => "div",
                BinaryOp::Mod => "mod",
                _ => return Err(fault("instruction-unsupported")),
            };
            json!({ "op": operator, "dst": value(dst), "lhs": value(lhs), "rhs": value(rhs) })
        }
        MirInstruction::Compare { dst, op, lhs, rhs } => {
            let predicate = match op {
                crate::mir::CompareOp::Eq => "eq",
                crate::mir::CompareOp::Ne => "ne",
                crate::mir::CompareOp::DynamicScalarEquality { negated, .. } =>
                    if *negated { "ne" } else { "eq" },
                crate::mir::CompareOp::Lt => "slt",
                crate::mir::CompareOp::Le => "sle",
                crate::mir::CompareOp::Gt => "sgt",
                crate::mir::CompareOp::Ge => "sge",
            };
            let mut row = encode_comparison(*dst, *lhs, *rhs, predicate);
            if let crate::mir::CompareOp::DynamicScalarEquality { dynamic_left, .. } = op {
                row["contract"] = json!(if *dynamic_left {
                    "dynamic_scalar_equality_lhs"
                } else {
                    "dynamic_scalar_equality_rhs"
                });
            }
            row
        }
        MirInstruction::NullCompare { dst, op, lhs, rhs } => {
            let predicate = match op {
                crate::mir::CompareOp::Eq => "eq",
                crate::mir::CompareOp::Ne => "ne",
                _ => return Err(fault("null-comparison/operator")),
            };
            json!({ "op": "borrowed_null_compare", "dst": value(dst), "lhs": value(lhs),
                "rhs": value(rhs), "predicate": predicate })
        }
        // Optimizer-only SSA liveness hint; no Home, lease or runtime retain.
        MirInstruction::KeepAlive { values } => {
            json!({ "op": "keep_alive", "values": values.iter().map(|value| value.0).collect::<Vec<_>>() })
        }
        MirInstruction::Copy { dst, src } => {
            json!({ "op": "copy", "dst": value(dst), "src": value(src) })
        }
        MirInstruction::Phi { dst, inputs, .. } => {
            let text_operand = call_context.is_some_and(|(_, function, _, _)| {
                function.value_types().get(dst) == Some(&crate::mir::MirType::TextOperand)
            });
            let mut row = json!({
                "op": "phi", "dst": value(dst),
                "inputs": inputs.iter().map(|(block, value)| json!({ "block": block.0, "value": value.0 })).collect::<Vec<_>>(),
            });
            if text_operand {
                row["representation"] = json!("text_operand");
            }
            row
        }
        MirInstruction::ObjectFieldGet { dst, base, field } => json!({
            "op": "object_field_get", "dst": value(dst), "base": value(base),
            "object_id": field.object().declaration_index(), "field_ordinal": field.declaration_ordinal(),
        }),
        MirInstruction::FieldGet { dst, base, .. } => {
            let field = field_ref.ok_or_else(|| fault("field-get-route-missing"))?;
            json!({
                "op": "object_field_get", "dst": value(dst), "base": value(base),
                "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(),
            })
        }
        MirInstruction::FieldSet {
            base,
            value: stored,
            ..
        } => {
            let field = field_ref.ok_or_else(|| fault("field-set-route-missing"))?;
            let site = required_site(diagnostic_site, abi_input.is_some())?;
            let runtime_check =
                numeric::range_check(abi_input, caller_function_index, call_context);
            json!({
                "op": "field_set", "base": value(base),
                "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(),
                "value": value(stored), "site": site,
                "exact_numeric_runtime_check": runtime_check,
            })
        }
        MirInstruction::Invoke {
            operation,
            fault_frame,
            normal_landing,
            fault_landing,
        } => json!({
            "op": "invoke", "operation": encode_invoke(
                operation, births, ordinary, caller_function_index, diagnostic_site, abi_input,
                call_context, plugin_declarations,
            )?,
            "fault_frame": value(fault_frame), "normal": normal_landing.0, "fault": fault_landing.0,
        }),
        MirInstruction::InvokeNormalResult { invoke_block, dst } => {
            json!({ "op": "invoke_normal_result", "invoke_block": invoke_block.0, "dst": value(dst) })
        }
        MirInstruction::ArrayElementWrite {
            kind: crate::mir::ArrayElementWriteKind::Set,
            producer: crate::mir::ArrayWriteProducerKind::MethodCall,
            receiver,
            index: Some(index),
            value: stored,
            ..
        } => {
            let site = required_site(diagnostic_site, abi_input.is_some())?;
            json!({ "op": "array_set", "array": value(receiver),
                "index": value(index), "value": value(stored), "site": site })
        }
        MirInstruction::ArrayRead {
            dst,
            receiver,
            operation: crate::mir::instruction::ArrayReadOperationV1::Element { index },
            ..
        } => {
            json!({ "op": "array_get", "array": value(receiver),
                "index": value(index), "dst": dst.map(|value| value.0) })
        }
        MirInstruction::ArrayRead {
            dst,
            receiver,
            operation: crate::mir::instruction::ArrayReadOperationV1::Count,
            ..
        } => {
            json!({ "op": "array_length", "array": value(receiver), "dst": dst.map(|value| value.0) })
        }
        MirInstruction::StringCompare {
            dst,
            op,
            left,
            right,
        } => {
            json!({"op":"string_compare", "dst":value(dst),
                "comparison":operation::encode_text_comparison_v1(*op)?, "left":left, "right":right})
        }
        MirInstruction::StringResidenceInstall {
            value: installed,
            replaces,
            returning,
        } => {
            let (_, caller, _, _) =
                call_context.ok_or_else(|| fault("string-residence-caller-missing"))?;
            if let Some(input) = abi_input {
                call_transport::corroborate_function(caller, caller_function_index, input)?;
            } else if replaces.is_some() || *returning
                || !crate::mir::public_seed_profile::supports(caller.function()) {
                return Err(fault("string-residence-input-missing"));
            }
            let mut event = json!({ "op": "string_residence_install", "value": value(installed) });
            if let Some(previous) = replaces {
                event["replaces"] = json!(value(previous));
            }
            if *returning {
                event["returning"] = json!(true);
            }
            event
        }
        MirInstruction::ArrayResidenceRelease { value: released } => {
            // The issued function already checked native Script or exact
            // owned-holder source membership. Borrow that SAME ABI function;
            // a Script-only flag cannot represent the owned Claim Fault path.
            let input = abi_input.ok_or_else(|| fault("array-residence-input-missing"))?;
            let (_, caller, _, _) =
                call_context.ok_or_else(|| fault("array-residence-caller-missing"))?;
            call_transport::corroborate_function(caller, caller_function_index, input)?;
            json!({ "op": "array_residence_release", "value": value(released) })
        }
        MirInstruction::ReturnFault { fault_frame } => {
            json!({ "op": "return_fault", "fault_frame": value(fault_frame) })
        }
        MirInstruction::FaultFrameEnter { dst, mode } => json!({
            "op": "fault_frame_enter", "dst": value(dst),
            "mode": match mode { FaultFrameMode::RootOwned => "root_owned", FaultFrameMode::Borrowed => "borrowed" },
        }),
        MirInstruction::Branch {
            condition,
            then_bb,
            else_bb,
            then_edge_args,
            else_edge_args,
        } => json!({
            "op": "branch", "condition": value(condition), "then": then_bb.0, "else": else_bb.0,
            "then_args": then_edge_args.as_ref().map(encode_edge_args),
            "else_args": else_edge_args.as_ref().map(encode_edge_args),
        }),
        MirInstruction::Jump { target, edge_args } => json!({
            "op": "jump", "target": target.0, "args": edge_args.as_ref().map(encode_edge_args),
        }),
        MirInstruction::Return { value: result } => {
            let mut wire = json!({ "op": "return", "value": result.map(|value| value.0) });
            if let Some((_, function, coordinate, coordinates)) = call_context {
                if let Some(origin) =
                    object_return::encode_object_return_with_coordinates(function, coordinate, instruction, coordinates)?
                {
                    wire["result_origin"] = origin;
                }
            }
            wire
        }
        MirInstruction::Call(call) => {
            let Callee::BirthConstructor { key, receiver } = &call.callee else {
                return Err(fault("call-not-birth"));
            };
            let birth = crate::mir::instruction::BirthInvokeV1::from_value_arguments(
                key.clone(),
                *receiver,
                call.args.clone(),
                call.effects,
            );
            let mut wire = call_transport::encode_birth_call(
                &birth,
                births,
                caller_function_index,
                abi_input,
            )?;
            // Preserve the raw Compatibility row exactly; its destination is
            // never silently erased by the checked Unit-only representation.
            wire["dst"] = json!(call.dst.map(|value| value.0));
            json!({ "op": "birth_call", "call": wire })
        }
        _ => return Err(fault("instruction-unsupported")),
    })
}

fn diagnostic_site(
    diagnostic_sites: Option<&[PublishedLifecycleOperationDiagnosticSiteV1]>,
    function: u32,
    block: u32,
    instruction: u32,
    mir_instruction: &MirInstruction,
) -> Result<Option<u64>, String> {
    let Some(sites) = diagnostic_sites else {
        return Ok(None);
    };
    let expected = super::physical_abi::PublishedLifecycleCheckedOperationKindV1::from_instruction(
        mir_instruction,
    );
    let issued = sites.iter().find(|site| {
        site.function() == function && site.block() == block && site.instruction() == instruction
    });
    match (expected, issued) {
        (Some(expected), Some(issued)) if issued.kind() == expected => Ok(Some(issued.site())),
        (None, None) => Ok(None),
        _ => Err(fault("site-coordinate-drift")),
    }
}

fn required_site(site: Option<u64>, required: bool) -> Result<Option<u64>, String> {
    if required && site.is_none() {
        return Err(fault("site-missing"));
    }
    Ok(site)
}

/// A float constant as its exact bit pattern: signed zero and NaN payloads
/// survive the wire.
fn const_f64_bits_row(dst: &ValueId, float: f64) -> Value {
    json!({ "op": "const_f64_bits", "dst": value(dst), "bits": float.to_bits() })
}

fn value(value: &ValueId) -> u32 {
    value.0
}

fn fault(reason: &str) -> String {
    format!("[freeze:contract][published-lifecycle-physical-json/{reason}]")
}

#[cfg(test)]
#[path = "physical_program_json_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "physical_program_json_bool_result_tests.rs"]
mod bool_result_tests;
#[cfg(test)]
#[path = "physical_program_json_text_read_tests.rs"]
mod text_read_tests;
