//! Verify scalar acquisition from the completed SSA definitions. The Invoke's
//! ordinary use and edge checks also require that the definition reaches it.
use crate::mir::instruction::{DynamicMaterializationOperandV1 as Operand, InvokeNormalResultKind, InvokeOperation};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, MirInstruction, MirType, ValueId};
use std::collections::{HashMap, HashSet};

pub(super) fn check(
    function: &FunctionVerificationGeometry<'_>,
    block: BasicBlockId,
    operation: &InvokeOperation,
) -> Option<super::VerificationError> {
    let InvokeOperation::DynamicMaterializeBorrowed { operand } = operation else {
        return None;
    };
    (!check_operand(function, *operand, false))
        .then(|| super::error(block, "dynamic-materialization-operand"))
}

pub(in crate::mir) fn check_borrowed_call_integer_v1(
    function: &FunctionVerificationGeometry<'_>,
    value: ValueId,
) -> bool {
    function.strict_edge_errors().is_empty() && check_operand(function, Operand::I64(value), true)
}

fn check_operand(function: &FunctionVerificationGeometry<'_>, operand: Operand, require_normal_placement: bool) -> bool {
    let expected = match operand {
        Operand::Tagged(_) => return true, // The borrowed-use verifier owns this loan.
        Operand::I64(_) => MirType::Integer,
        Operand::Bool(_) => MirType::Bool,
        Operand::StaticText(value) => {
            return function.definition_count(value) == 1
                && function.definition(value).is_some_and(|(_, _, definition)| {
                    if let MirInstruction::Const { value: ConstValue::String(_), .. } = definition {
                        true
                    } else {
                        false
                    }
                });
        }
        Operand::Null(value) => {
            return function.definition_count(value) == 1
                && super::null_compare::direct_null(function, value);
        }
    };
    // Copy and PHI cannot create a scalar. Every dependency must come from
    // a compatible producer, and closed cycles without a seed are invalid.
    let mut work = vec![operand.value()];
    let mut seen = HashSet::new();
    let mut parents = HashMap::<ValueId, Vec<ValueId>>::new();
    let mut seeds = Vec::new();
    while let Some(value) = work.pop() {
        if !seen.insert(value) {
            continue;
        }
        if function.definition_count(value) != 1 {
            return false;
        }
        if let Some(index) = function.params.iter().position(|param| *param == value) {
            if expected != MirType::Integer
                || crate::mir::type_contracts::parameter_entry::exact_i64_parameter_abi(
                    function, index,
                )
                .is_none()
            {
                return false;
            }
            seeds.push(value);
            continue;
        }
        let Some((block, _, definition)) = function.definition(value) else {
            return false;
        };
        if definition
            .scalar_read_result_v1()
            .is_some_and(|(_, kind)| kind == expected)
        {
            seeds.push(value);
            continue;
        }
        let dependencies = match definition {
            MirInstruction::Const {
                value: ConstValue::Integer(_),
                ..
            } if expected == MirType::Integer => vec![],
            MirInstruction::Const {
                value: ConstValue::Bool(_),
                ..
            }
            | MirInstruction::Compare { .. }
                if expected == MirType::Bool =>
            {
                vec![]
            }
            MirInstruction::InvokeNormalResult { invoke_block, .. } => match function
                .blocks
                .get(invoke_block)
                .and_then(|block| block.terminator.as_ref())
            {
                Some(MirInstruction::Invoke { operation, normal_landing, fault_landing, .. })
                    if (!require_normal_placement || (*normal_landing == block
                        && normal_landing != fault_landing
                        && function.actual_predecessors().get(&block).map(Vec::as_slice) == Some(&[*invoke_block])))
                    && ((expected == MirType::Integer
                        && operation.normal_result_kind() == Some(InvokeNormalResultKind::I64))
                        || (expected == MirType::Bool
                            && operation.normal_result_kind()
                                == Some(InvokeNormalResultKind::Bool))) =>
                {
                    vec![]
                }
                _ => return false,
            },
            MirInstruction::BinOp { op, lhs, rhs, .. }
                if (expected == MirType::Integer
                    && matches!(
                        op,
                        BinaryOp::Add
                            | BinaryOp::Sub
                            | BinaryOp::Mul
                            | BinaryOp::Div
                            | BinaryOp::Mod
                    ))
                    || (expected == MirType::Bool
                        && matches!(op, BinaryOp::And | BinaryOp::Or)) =>
            {
                vec![*lhs, *rhs]
            }
            MirInstruction::Copy { src, .. } => vec![*src],
            MirInstruction::Phi { inputs, .. } if !inputs.is_empty() => {
                inputs.iter().map(|(_, input)| *input).collect()
            }
            _ => return false,
        };
        if dependencies.is_empty() {
            seeds.push(value);
        }
        for input in dependencies {
            parents.entry(input).or_default().push(value);
            work.push(input);
        }
    }
    let mut grounded = HashSet::new();
    while let Some(value) = seeds.pop() {
        if grounded.insert(value) {
            seeds.extend(parents.get(&value).into_iter().flatten().copied());
        }
    }
    grounded.len() == seen.len()
}
