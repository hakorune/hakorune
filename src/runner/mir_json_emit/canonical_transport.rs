//! Lossless data projection of the selected fallible document.
//! Neither this projection nor its reader publishes source authority.
use crate::mir::{MirFunction, MirInstruction, MirModule, MirType};
use hakorune_mir_defs::{CanonicalSameModuleCallableKeyV1, SameModuleCallableNamespaceV1};
use serde_json::{json, Value};

/// How a module is written, chosen once: the executable seed (its one
/// portable root, version 2), the canonical fallible document (version 1),
/// the canonical document with user boxes or counted Arrays (version 3), or
/// the generic document. The version is this value's, never re-derived
/// from rows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TransportV1 {
    Generic,
    Canonical,
    Seed,
    Boxes,
}

impl TransportV1 {
    /// Canonical fallible rows; the seed and v3 are written in them too.
    pub(super) fn canonical(self) -> bool {
        self != Self::Generic
    }

    /// String operations, plugins, Arrays and the one executable root.
    pub(super) fn seed(self) -> bool {
        self == Self::Seed
    }

    /// The declaration table, user box handles, box operations and the
    /// Array rows of a public document.
    pub(super) fn boxes(self) -> bool {
        self == Self::Boxes
    }

    /// The `"string"` type and the handle type: from v2. v3 has no seed rights.
    fn strings(self) -> bool {
        matches!(self, Self::Seed | Self::Boxes)
    }

    /// The vocabulary of Phi and BinOp type hints. v2 keeps v1's: its Text
    /// comes from string invokes, never from a BinOp or a Phi hint.
    pub(super) fn hint_vocabulary(self) -> Self {
        if self == Self::Seed { Self::Canonical } else { self }
    }

    fn version(self) -> u8 {
        match self {
            Self::Generic | Self::Canonical => 1,
            Self::Seed => 2,
            Self::Boxes => 3,
        }
    }
}

/// Who reads the document. Only a public reader may get v3; the old OBJ and
/// EXE inputs keep the transports they had.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReaderV1 {
    Public,
    Internal,
}

pub(super) fn select(module: &MirModule, reader: ReaderV1) -> TransportV1 {
    if crate::mir::public_seed_profile::root(module).is_some() {
        TransportV1::Seed
    } else if invokes(module) {
        if reader == ReaderV1::Public && (spells_box_operations(module) || has_counted_arrays(module)) {
            TransportV1::Boxes
        } else {
            TransportV1::Canonical
        }
    } else {
        TransportV1::Generic
    }
}

/// A module with any box operation v3 spells (an exact-slot field write,
/// an allocation, a Birth, a release or a reclaim): the spelling owner
/// decides. Whether every other row is in v3 is checked where the row is
/// written, and a row outside is refused.
fn spells_box_operations(module: &MirModule) -> bool {
    module.functions.values().flat_map(|function| function.blocks.values()).any(|block| {
        matches!(&block.terminator, Some(MirInstruction::Invoke { operation, .. })
            if super::emitters::boxes::row(operation).is_some())
    })
}

/// A module that allocates a counted Array: a public reader gets its Array
/// rows in v3. The seed's profile reads the same answer.
fn has_counted_arrays(module: &MirModule) -> bool {
    module.functions.values().any(crate::mir::public_seed_profile::creates_counted_array)
}

fn invokes(module: &MirModule) -> bool {
    module.functions.values().any(|function| {
        function.blocks.values().any(|block| {
            block
                .instructions
                .iter()
                .chain(block.terminator.iter())
                .any(|inst| {
                    matches!(
                        inst,
                        MirInstruction::Invoke { .. }
                            | MirInstruction::InvokeNormalResult { .. }
                            | MirInstruction::ReturnFault { .. }
                    )
                })
        })
    })
}

pub(super) fn key(key: &CanonicalSameModuleCallableKeyV1) -> Value {
    json!({"namespace": match key.namespace() {
        SameModuleCallableNamespaceV1::FreeFunction => "free_function",
        SameModuleCallableNamespaceV1::StaticBoxMethod => "static_box_method",
        SameModuleCallableNamespaceV1::InstanceBoxMethod => "instance_box_method",
        SameModuleCallableNamespaceV1::BirthConstructor => "birth_constructor",
    }, "owner": key.owner(), "name": key.name(), "arity": key.arity()})
}

/// The module row; v3 also carries its declaration table.
pub(super) fn module(
    module: &MirModule,
    transport: TransportV1,
    objects: Option<&super::object_definitions::ObjectDefinitionsV1>,
) -> Value {
    let mut value = json!({"version": transport.version(), "module_name": module.name,
        "callable_definitions": module.canonical_callable_definitions.iter().map(|(id, symbol)| {
            json!({"key": key(id), "symbol": symbol})
        }).collect::<Vec<_>>()});
    if let Some(objects) = objects {
        value["object_definitions"] = json!(objects.rows);
    }
    value
}

/// The `operation` of a canonical Invoke row other than an ordinary i64
/// Call or a plugin call: the one table of which operations each version
/// spells, and how. `None` outside the version. The early check below and
/// the row's emitter both read it.
/// - v2: its String operations and the seed's Arrays.
/// - v1: the Array allocation, share release and checked write.
/// - v3: its box operations, the same Array rows, and the String print.
pub(super) fn spelled_operation(
    operation: &crate::mir::instruction::InvokeOperation,
    transport: TransportV1,
) -> Option<Value> {
    use crate::mir::instruction::{InvokeOperation, StringInvokeOperation};
    match operation {
        InvokeOperation::String(string)
            if transport.seed() || (transport.boxes() && matches!(string, StringInvokeOperation::Print { .. })) =>
        {
            crate::mir::public_seed_profile::encode_string_invoke(string)
        }
        InvokeOperation::String(_) => None,
        operation if transport.boxes() => super::emitters::boxes::row(operation)
            .map(|row| row.to_json())
            .or_else(|| crate::mir::public_seed_profile::encode_array_invoke(operation)),
        operation => crate::mir::public_seed_profile::encode_array_invoke(operation),
    }
}

/// The refusals a canonical function reports before anything else: the
/// seed's scalar operands, or an Invoke outside the canonical call profile.
/// Every other row is checked where it is written (`instruction`, `ty`).
pub(super) fn validate_source(function: &MirFunction, transport: TransportV1) -> Result<(), String> {
    if transport.seed() {
        return crate::mir::public_seed_profile::verify_scalar_operands(function);
    }
    // Generic MIR JSON has a narrow call transport. Reject lifecycle invoke
    // operations at that boundary before unrelated physical cleanup/type
    // rows obscure the designed refusal.
    if function.blocks.values().any(|block| {
        block
            .instructions
            .iter()
            .chain(block.terminator.iter())
            .any(|instruction| {
                matches!(instruction, MirInstruction::Invoke { operation, .. }
                if !matches!(operation, crate::mir::instruction::InvokeOperation::Call {
                    result: crate::mir::instruction::InvokeCallResultKind::I64, ..
                }) && spelled_operation(operation, transport).is_none())
            })
    }) {
        return Err(
            "[freeze:contract][mir-json/canonical-transport/instruction-outside-profile] unsupported terminator Invoke"
                .into(),
        );
    }
    Ok(())
}

/// Whether one original row of a canonical (non-seed) function is in the
/// profile; its Phi type is checked by `ty` where the row is written. v3
/// adds Text and Null constants, Boolean Not and the Array reads that give
/// a value.
pub(super) fn instruction(instruction: &MirInstruction, transport: TransportV1) -> Result<(), String> {
    match instruction {
        MirInstruction::Const { value: crate::mir::ConstValue::String(_), .. } if transport.boxes() => {}
        MirInstruction::Const { value: crate::mir::ConstValue::Null, .. }
        | MirInstruction::UnaryOp { op: crate::mir::UnaryOp::Not, .. } if transport.boxes() => {}
        MirInstruction::Const {
            value:
                crate::mir::ConstValue::Integer(_)
                | crate::mir::ConstValue::Bool(_)
                | crate::mir::ConstValue::Void,
            ..
        }
        | MirInstruction::Call(_)
        | MirInstruction::Copy { .. }
        | MirInstruction::Compare { .. }
        | MirInstruction::Return { .. }
        | MirInstruction::ReturnFault { .. }
        | MirInstruction::Branch { .. }
        | MirInstruction::Jump { .. }
        | MirInstruction::Invoke { .. }
        | MirInstruction::InvokeNormalResult { .. }
        | MirInstruction::FaultFrameEnter { .. } => {}
        MirInstruction::BinOp {
            op:
                crate::mir::BinaryOp::Add
                | crate::mir::BinaryOp::Sub
                | crate::mir::BinaryOp::Mul
                | crate::mir::BinaryOp::Div,
            ..
        } => {}
        MirInstruction::BinOp { op: crate::mir::BinaryOp::Mod, .. }
        | MirInstruction::StringLength { .. }
        | MirInstruction::ArrayRead { dst: Some(_), .. } if transport.boxes() => {}
        MirInstruction::Phi { .. } => {}
        _ => return Err(
            "[freeze:contract][mir-json/canonical-transport/instruction-outside-profile]"
                .into(),
        ),
    }
    Ok(())
}

pub(super) fn ty(value: &MirType, transport: TransportV1) -> Result<Value, String> {
    Ok(match value {
        MirType::Integer => json!("i64"),
        MirType::String if transport.strings() => json!("string"),
        MirType::Box(name) if transport.strings() => json!({"kind":"handle", "box_type":name}),
        MirType::Bool => json!("i1"),
        MirType::Void => json!("void"),
        MirType::Unknown => json!("unknown"),
        _ => {
            return Err(
                "[freeze:contract][mir-json/canonical-transport/type-outside-profile]".into(),
            )
        }
    })
}

fn span(value: crate::ast::Span) -> Value {
    json!({"start": value.start, "end": value.end, "line": value.line, "column": value.column})
}

fn seed_source_file(source: Option<&str>) -> Option<String> {
    use std::path::{Component, Path};
    let source = Path::new(source?);
    let project = hakorune_runtime::config::env::hako_root();
    let relative = if source.is_absolute() {
        project
            .as_deref()
            .and_then(|root| source.strip_prefix(root).ok())
    } else {
        Some(source)
    };
    relative
        .filter(|path| {
            path.components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        })
        .and_then(|path| {
            let parts = path
                .components()
                .filter_map(|part| match part {
                    Component::Normal(s) => s.to_str(),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (!parts.is_empty()).then(|| parts.join("/"))
        })
        .or_else(|| {
            source
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
        })
}

pub(super) fn function(function: &MirFunction, transport: TransportV1) -> Result<Value, String> {
    let params = function
        .signature
        .params
        .iter()
        .map(|value| ty(value, transport))
        .collect::<Result<Vec<_>, _>>()?;
    let locals = function
        .locals
        .iter()
        .map(|value| ty(value, transport))
        .collect::<Result<Vec<_>, _>>()?;
    let mut blocks = function.blocks.values().collect::<Vec<_>>();
    blocks.sort_by_key(|block| block.id);
    let mut spans = Vec::new();
    for block in blocks {
        let mut non_phi = false;
        for inst in &block.instructions {
            if matches!(inst, MirInstruction::Phi { .. }) {
                if non_phi {
                    return Err(
                        "[freeze:contract][mir-json/canonical-transport/nonleading-phi]".into(),
                    );
                }
            } else {
                non_phi = true;
            }
        }
        if block.instructions.len() != block.instruction_spans.len() {
            return Err("[freeze:contract][mir-json/canonical-transport/span-alignment]".into());
        }
        spans.push(json!({"block": block.id.as_u32(),
            "instructions": block.instruction_spans.iter().copied().map(span).collect::<Vec<_>>(),
            "terminator": block.terminator_span.map(span),
            "return_env": block.return_env.as_ref().map(|values| values.iter().map(|v| v.as_u32()).collect::<Vec<_>>()),
            "return_env_layout": block.return_env_layout.map(layout)}));
    }
    let mut row = json!({"signature": {"name": function.signature.name, "params": params,
            "return_type": ty(&function.signature.return_type, transport)?, "effects_bits": function.signature.effects.bits()},
        "entry_block": function.entry_block.as_u32(), "next_value_id": function.next_value_id,
        "locals": locals, "physical_param_carriers": function.metadata.physical_param_carrier_transport_tags_v1(),
        "source_file": if transport.seed() { seed_source_file(function.metadata.source_file.as_deref()) }
            else { function.metadata.source_file.clone() }, "line_number": null,
        "declared_params": super::parameter_contracts::declared_param_rows(&function.metadata), "block_spans": spans});
    // v3 keeps the source's return annotation, only when there is one: its
    // reader rebuilds the exit contract from it. Never written as null.
    if let (true, Some(declared)) = (transport.boxes(), function.metadata.declared_return_type_name.as_deref()) {
        row["declared_return_type_name"] = json!(declared);
    }
    Ok(row)
}

// These are original neutral MIR options, not reconstructed PHI arguments.
pub(super) fn layout(value: crate::mir::edge_args::JumpArgsLayout) -> &'static str {
    match value {
        crate::mir::edge_args::JumpArgsLayout::CarriersOnly => "carriers_only",
        crate::mir::edge_args::JumpArgsLayout::ExprResultPlusCarriers => {
            "expr_result_plus_carriers"
        }
    }
}
pub(super) fn edge(value: &Option<crate::mir::edge_args::EdgeArgs>) -> Value {
    value.as_ref().map(|args| json!({"layout":layout(args.layout),"values":args.values.iter().map(|v|v.as_u32()).collect::<Vec<_>>()})).unwrap_or(Value::Null)
}
