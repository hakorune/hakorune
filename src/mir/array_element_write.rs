//! Canonical Array mutation vocabulary owner.
//!
//! This module classifies and validates write shape. It does not activate
//! Typed `Array<T>`, infer identity from representation facts, or implement
//! Array storage semantics.

use std::collections::{BTreeMap, BTreeSet};

use crate::mir::function::{
    ArrayElementWriteWitness, ArrayStateTerm, ArrayStateTermId, ArrayStateTermKind,
};
use crate::mir::{
    ArrayElementWriteKind, ArrayWriteProducerKind, ArrayWriteSiteId, MirFunction,
    MirInstruction, MirModule, ValueId,
};

pub(crate) const IDENTITY_DRIFT_TAG: &str = "[mir/array_write/identity_drift]";
pub(crate) const COVERED_SITE_DRIFT_TAG: &str = "[mir/array_write/covered_site_drift]";
pub(crate) const BACKEND_UNSUPPORTED_TAG: &str = "[mir/array_write/backend_unsupported]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArrayElementWriteBackendMode {
    NativeV1,
    ValidatedLegacyCallProjectionV1,
    Unsupported,
}

pub(crate) fn backend_mode(backend: &str) -> ArrayElementWriteBackendMode {
    match backend {
        "vm" | "mir-interpreter" => ArrayElementWriteBackendMode::NativeV1,
        "ny-llvmc-exe" | "ny-llvmc-obj" => ArrayElementWriteBackendMode::NativeV1,
        "llvmlite-obj" | "pyvm-harness" | "llvm-legacy-obj" | "llvm-mock-fallback" => {
            ArrayElementWriteBackendMode::ValidatedLegacyCallProjectionV1
        }
        _ => ArrayElementWriteBackendMode::Unsupported,
    }
}

pub(crate) fn enforce_backend_supported(module: &MirModule, backend: &str) -> Result<(), String> {
    let has_writes = module.functions.values().any(|function| {
        function
            .blocks
            .values()
            .flat_map(|block| block.instructions.iter())
            .any(|instruction| matches!(instruction, MirInstruction::ArrayElementWrite { .. }))
    });
    if has_writes && backend_mode(backend) == ArrayElementWriteBackendMode::Unsupported {
        Err(format!("{} backend={backend}", BACKEND_UNSUPPORTED_TAG))
    } else {
        Ok(())
    }
}

pub(crate) fn instruction(
    site_id: ArrayWriteSiteId,
    dst: Option<ValueId>,
    kind: ArrayElementWriteKind,
    producer: ArrayWriteProducerKind,
    receiver: ValueId,
    index: Option<ValueId>,
    value: ValueId,
) -> Result<MirInstruction, String> {
    kind.validate_shape(index)?;
    Ok(MirInstruction::ArrayElementWrite {
        site_id,
        dst,
        kind,
        producer,
        receiver,
        index,
        value,
    })
}

pub(crate) fn refresh_function_array_write_witnesses(
    function: &mut MirFunction,
) -> Result<(), String> {
    let (witnesses, terms) = rebuild(function)?;
    function.metadata.array_element_write_witnesses = witnesses;
    function.metadata.array_state_terms = terms;
    Ok(())
}

pub(crate) fn validate_function_array_write_witnesses(
    function: &MirFunction,
) -> Result<(), String> {
    let (witnesses, terms) = rebuild(function)?;
    if witnesses != function.metadata.array_element_write_witnesses
        || terms != function.metadata.array_state_terms
    {
        return Err(format!(
            "{} function={} rebuilt_witnesses={} carried_witnesses={}",
            IDENTITY_DRIFT_TAG,
            function.signature.name,
            witnesses.len(),
            function.metadata.array_element_write_witnesses.len()
        ));
    }
    validate_planner_references(function)
}

fn validate_planner_references(function: &MirFunction) -> Result<(), String> {
    for route in &function.metadata.generic_method_routes {
        let Some(site_id) = route.array_write_site_id() else {
            continue;
        };
        let instruction = function
            .blocks
            .get(&route.block())
            .and_then(|block| block.instructions.get(route.instruction_index()));
        let Some(MirInstruction::ArrayElementWrite {
            site_id: actual,
            receiver,
            index,
            ..
        }) = instruction
        else {
            return Err(format!("{} site={}", COVERED_SITE_DRIFT_TAG, site_id.0));
        };
        if *actual != site_id || *receiver != route.receiver_value() || *index != route.key_value()
        {
            return Err(format!("{} site={}", COVERED_SITE_DRIFT_TAG, site_id.0));
        }
    }
    for route in &function.metadata.array_rmw_window_routes {
        validate_covered_site(
            function,
            route.block(),
            route.set_instruction_index(),
            route.array_write_site_id(),
        )?;
    }
    for route in &function.metadata.array_text_edit_routes {
        validate_covered_site(
            function,
            route.block(),
            route.set_instruction_index(),
            route.array_write_site_id(),
        )?;
    }
    Ok(())
}

fn validate_covered_site(
    function: &MirFunction,
    block: crate::mir::BasicBlockId,
    instruction_index: usize,
    expected: ArrayWriteSiteId,
) -> Result<(), String> {
    match function
        .blocks
        .get(&block)
        .and_then(|block| block.instructions.get(instruction_index))
    {
        Some(MirInstruction::ArrayElementWrite { site_id, .. }) if *site_id == expected => Ok(()),
        _ => Err(format!("{} site={}", COVERED_SITE_DRIFT_TAG, expected.0)),
    }
}

fn rebuild(
    function: &MirFunction,
) -> Result<(Vec<ArrayElementWriteWitness>, Vec<ArrayStateTerm>), String> {
    let definitions = value_definitions(function);
    let mut writes = function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            MirInstruction::ArrayElementWrite { site_id, kind, producer, receiver, index, value, .. } =>
                Some((*site_id, *kind, *producer, *receiver, *index, crate::mir::instruction::ArrayElementWriteValueV1::Scalar(*value))),
            MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::ArrayElementWrite {
                site_id, kind, producer, receiver, index, value,
            }, .. } => Some((*site_id, *kind, *producer, *receiver, *index, value.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    writes.sort_by_key(|write| write.0);

    let mut seen_sites = BTreeSet::new();
    let mut term_by_value = BTreeMap::new();
    let mut terms = Vec::new();
    let mut claim_values = function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            MirInstruction::ArrayStateContractClaim { array, .. }
            | MirInstruction::Invoke {
                operation:
                    crate::mir::instruction::InvokeOperation::ArrayStateContractClaim { array, .. },
                ..
            } => Some(*array),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    claim_values.extend(
        function
            .metadata
            .typed_array_contract_sources
            .iter()
            .filter_map(|source| match source.boundary_value {
                crate::mir::function::TypedArrayBoundaryValue::Value(value) => Some(value),
                crate::mir::function::TypedArrayBoundaryValue::FinalReturn => None,
            }),
    );
    for value in claim_values {
        let term_id = ArrayStateTermId(terms.len() as u32);
        terms.push(ArrayStateTerm {
            term_id,
            value,
            kind: classify_state_term(value, &definitions, function),
        });
        term_by_value.insert(value, term_id);
    }
    let mut witnesses = Vec::with_capacity(writes.len());
    for (site_id, kind, producer, receiver, index, value) in writes {
        if !seen_sites.insert(site_id) {
            return Err(format!(
                "{} duplicate_site={}",
                IDENTITY_DRIFT_TAG, site_id.0
            ));
        }
        kind.validate_shape(index)?;
        if !value.valid_for(kind, producer, index) { return Err(format!("{IDENTITY_DRIFT_TAG} operand-domain")); }
        let state_term = if let Some(term_id) = term_by_value.get(&receiver) {
            *term_id
        } else {
            let term_id = ArrayStateTermId(terms.len() as u32);
            terms.push(ArrayStateTerm {
                term_id,
                value: receiver,
                kind: classify_state_term(receiver, &definitions, function),
            });
            term_by_value.insert(receiver, term_id);
            term_id
        };
        witnesses.push(ArrayElementWriteWitness {
            site_id,
            kind,
            producer,
            receiver,
            index,
            value,
            state_term,
        });
    }
    Ok((witnesses, terms))
}

fn value_definitions(function: &MirFunction) -> BTreeMap<ValueId, &MirInstruction> {
    function
        .blocks
        .values()
        .flat_map(|block| block.instructions.iter())
        .filter_map(|instruction| instruction.dst_value().map(|dst| (dst, instruction)))
        .collect()
}

fn classify_state_term(
    value: ValueId,
    definitions: &BTreeMap<ValueId, &MirInstruction>,
    function: &MirFunction,
) -> ArrayStateTermKind {
    match definitions.get(&value).copied() {
        Some(MirInstruction::InvokeNormalResult { dst, invoke_block })
            if function.blocks.get(invoke_block).is_some_and(|origin| {
                matches!(&origin.terminator, Some(MirInstruction::Invoke {
                    operation: crate::mir::instruction::InvokeOperation::IntrinsicArrayNew,
                    normal_landing, ..
                }) if function.blocks.get(normal_landing).is_some_and(|landing| {
                    landing.instructions.iter().any(|inst| matches!(inst,
                        MirInstruction::InvokeNormalResult { dst: actual, invoke_block: site }
                        if actual == dst && site == invoke_block))
                }))
            }) =>
        {
            ArrayStateTermKind::Fresh {
                allocation_site: *dst,
            }
        }
        Some(MirInstruction::NewBox {
            dst,
            target: crate::mir::ConstructionTarget::IntrinsicArray,
            ..
        }) => ArrayStateTermKind::Fresh {
            allocation_site: *dst,
        },

        Some(MirInstruction::NewBox {
            dst,
            target: crate::mir::ConstructionTarget::Named(box_type),
            ..
        }) if box_type == "ArrayBox" => ArrayStateTermKind::Fresh {
            allocation_site: *dst,
        },
        Some(MirInstruction::Copy { src, .. })
        | Some(MirInstruction::LocalContractWrite { src, .. }) => {
            ArrayStateTermKind::SameAs { source: *src }
        }
        Some(MirInstruction::Phi { inputs, .. }) => ArrayStateTermKind::Select {
            inputs: inputs.iter().map(|(_, value)| *value).collect(),
        },
        Some(MirInstruction::Select {
            then_val, else_val, ..
        }) => ArrayStateTermKind::Select {
            inputs: vec![*then_val, *else_val],
        },
        _ => ArrayStateTermKind::DynamicBoundary { value },
    }
}
