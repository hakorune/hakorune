//! Same-definition queries over one completed, immutable MIR function.
//! Source sites and producer loans are deliberately not evidence here.
use super::{cfg, geometry::FunctionVerificationGeometry, invoke};
use crate::mir::function::LocalContractWriteKind;
use crate::mir::instruction::{
    DynamicMaterializationOperandV1 as Operand, InvokeNormalResultKind, InvokeOperation,
};
use crate::mir::type_contracts::local_slot::{is_exact_numeric_local_type, local_slot_contract};
use crate::mir::verification_types::VerificationError;
#[cfg(test)]
use crate::mir::{BasicBlockId, MirFunction};
use crate::mir::{BinaryOp, ConstValue, MirInstruction, MirModule, MirType, ValueId};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mir) enum SameI64Definition {
    Same,
    /// The value does not depend solely on the expected single base. This is
    /// dependency identity, not a claim of unequal runtime integer values.
    Different,
    Unresolved,
}

/// No proof escapes this immutable function epoch. Construct fresh geometry:
/// facts cached by an issuer while it was still writing the CFG are not valid.
/// `expected` names an actual base definition, not a source position.
#[cfg(test)]
pub(in crate::mir) fn same_i64_definition(
    function: &MirFunction,
    module: Option<&MirModule>,
    value: ValueId,
    expected: ValueId,
) -> Result<SameI64Definition, Vec<VerificationError>> {
    let geometry = FunctionVerificationGeometry::new(function);
    FinishedI64OriginsV1::new(&geometry, module).same_definition(value, expected)
}

/// A borrowed immutable function/module epoch. Only structural validation is
/// shared; a query's answer still depends on its own expected definition.
/// Validation is lazy so a function with no origin obligations gains no gate.
pub(in crate::mir) struct FinishedI64OriginsV1<'geometry, 'module> {
    geometry: &'geometry FunctionVerificationGeometry<'module>,
    module: Option<&'module MirModule>,
    checked: std::cell::OnceCell<Result<(), Vec<VerificationError>>>,
}
impl<'geometry, 'module> FinishedI64OriginsV1<'geometry, 'module> {
    pub(in crate::mir) fn new(
        geometry: &'geometry FunctionVerificationGeometry<'module>,
        module: Option<&'module MirModule>,
    ) -> Self {
        Self {
            geometry,
            module,
            checked: std::cell::OnceCell::new(),
        }
    }
    pub(in crate::mir) fn geometry(&self) -> &FunctionVerificationGeometry<'module> {
        self.geometry
    }
    pub(in crate::mir) fn same_definition(
        &self,
        value: ValueId,
        expected: ValueId,
    ) -> Result<SameI64Definition, Vec<VerificationError>> {
        self.checked.get_or_init(|| self.check_function()).clone()?;
        let query = OriginQuery {
            geometry: self.geometry,
            module: self.module,
            expected,
        };
        if !query.is_base(expected) {
            return Ok(SameI64Definition::Unresolved);
        }
        query.origin(value)
    }
    pub(super) fn check_function(&self) -> Result<(), Vec<VerificationError>> {
        let geometry = self.geometry;
        let function = geometry.as_function();
        if !function.blocks.contains_key(&function.entry_block) {
            return Err(vec![VerificationError::ControlFlowError {
                block: function.entry_block,
                reason: "Missing function entry block".into(),
            }]);
        }
        // Guard the existing CFG helper's invariant before it reads terminators.
        for (block, body) in &function.blocks {
            if !cfg::terminators_in_place(body) {
                return Err(vec![VerificationError::ControlFlowError {
                    block: *block,
                    reason: "Invalid terminator placement".into(),
                }]);
            }
        }
        cfg::check_control_flow(function)?;
        let mut errors = geometry.ssa_errors().to_vec();
        errors.extend_from_slice(geometry.dominance_errors());
        if !errors.is_empty() {
            return Err(errors);
        }
        cfg::check_phi_predecessors_with(function, geometry.predecessors(), geometry.reachable())?;
        if let Some(module) = self.module {
            invoke::check_function_structure_in_module(module, geometry)?;
            invoke::check_counted_function(module, geometry, super::ModuleVerifyLaneV1::Report)?;
        } else {
            invoke::check_function_with_geometry(geometry)?;
        }
        if !geometry.strict_edge_errors().is_empty() {
            return Err(geometry.strict_edge_errors().to_vec());
        }
        Ok(())
    }
}

struct OriginQuery<'a, 'f> {
    geometry: &'a FunctionVerificationGeometry<'f>,
    module: Option<&'a MirModule>,
    expected: ValueId,
}
impl OriginQuery<'_, '_> {
    fn is_base(&self, value: ValueId) -> bool {
        let function = self.geometry.as_function();
        if function
            .metadata
            .value_types
            .get(&value)
            .is_some_and(|kind| *kind != MirType::Integer)
        {
            return false;
        }
        if self.geometry.definition_count(value) != 1 {
            return false;
        }
        if let Some(index) = function.params.iter().position(|old| *old == value) {
            return crate::mir::type_contracts::parameter_entry::exact_i64_parameter_abi(
                function, index,
            )
            .is_some();
        }
        let Some((block, _, instruction)) = self.geometry.definition(value) else {
            return false;
        };
        if !self.geometry.reachable().contains(&block) {
            return false;
        }
        match instruction {
            MirInstruction::Const {
                value: crate::mir::ConstValue::Integer(_),
                ..
            } => true,
            MirInstruction::Call(call) => self.i64_call(call),
            MirInstruction::InvokeNormalResult { invoke_block, .. } => {
                use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
                matches!(self.geometry.blocks.get(invoke_block).and_then(|body| body.terminator.as_ref()),
                    Some(MirInstruction::Invoke {
                        operation: InvokeOperation::Call { call, result: InvokeCallResultKind::I64 },
                        normal_landing, ..
                    }) if *normal_landing == block && self.i64_call(call))
            }
            _ => false,
        }
    }

    fn i64_call(&self, call: &crate::mir::definitions::MirCall) -> bool {
        self.module
            .and_then(|module| invoke::cataloged_i64_call_result(module, call))
            .is_some()
    }

    /// A temporary value-dependency closure, not another CFG or proof ledger.
    /// Every forwarding node must reach a real base; a closed cycle has none.
    fn origin(&self, value: ValueId) -> Result<SameI64Definition, Vec<VerificationError>> {
        let mut pending = vec![value];
        let mut nodes = HashSet::new();
        let mut reverse = HashMap::<ValueId, Vec<ValueId>>::new();
        let mut bases = Vec::new();
        let mut different = false;
        while let Some(current) = pending.pop() {
            if !nodes.insert(current) {
                continue;
            }
            if self
                .geometry
                .metadata
                .value_types
                .get(&current)
                .is_some_and(|kind| *kind != MirType::Integer)
            {
                return Ok(SameI64Definition::Unresolved);
            }
            if self.is_base(current) {
                different |= current != self.expected;
                bases.push(current);
                continue;
            }
            let Some((block, _, row)) = self.geometry.definition(current) else {
                return Ok(SameI64Definition::Unresolved);
            };
            if !self.geometry.reachable().contains(&block) {
                return Ok(SameI64Definition::Unresolved);
            }
            let inputs = match row {
                MirInstruction::Copy { src, .. } => vec![*src],
                // A checked initialization publishes its source unchanged.
                // Reassignments use the reaching-write proof.
                MirInstruction::LocalContractWrite {
                    src,
                    local_slot_id,
                    write_kind: LocalContractWriteKind::Init,
                    ..
                } if local_slot_contract(self.geometry.as_function(), *local_slot_id)
                    .is_some_and(|contract| {
                        is_exact_numeric_local_type(Some(&contract.declared_type_name))
                    }) =>
                {
                    vec![*src]
                }
                MirInstruction::Phi {
                    inputs, type_hint, ..
                } => {
                    if type_hint
                        .as_ref()
                        .is_some_and(|kind| *kind != MirType::Integer)
                        || inputs
                            .iter()
                            .any(|(pred, _)| !self.geometry.reachable().contains(pred))
                    {
                        return Ok(SameI64Definition::Unresolved);
                    }
                    inputs.iter().map(|(_, source)| *source).collect()
                }
                _ => return Ok(SameI64Definition::Unresolved),
            };
            for input in inputs {
                reverse.entry(input).or_default().push(current);
                pending.push(input);
            }
        }
        Ok(
            if !all_dependencies_grounded(nodes.len(), &reverse, bases) {
                SameI64Definition::Unresolved
            } else if different {
                SameI64Definition::Different
            } else {
                SameI64Definition::Same
            },
        )
    }
}

pub(super) fn direct_null(function: &FunctionVerificationGeometry<'_>, value: ValueId) -> bool {
    matches!(
        function.definition(value),
        Some((
            _,
            _,
            MirInstruction::Const {
                value: ConstValue::Null,
                ..
            }
        ))
    )
}

pub(super) fn valid_dynamic_materialization(
    function: &FunctionVerificationGeometry<'_>,
    operation: &InvokeOperation,
) -> bool {
    match operation {
        InvokeOperation::DynamicMaterializeBorrowed { operand } => {
            check_materialization_operand(function, *operand, false)
        }
        _ => true,
    }
}

pub(in crate::mir) fn check_borrowed_call_integer_v1(
    function: &FunctionVerificationGeometry<'_>,
    value: ValueId,
) -> bool {
    function.strict_edge_errors().is_empty()
        && check_materialization_operand(function, Operand::I64(value), true)
}

fn check_materialization_operand(
    function: &FunctionVerificationGeometry<'_>,
    operand: Operand,
    require_normal_placement: bool,
) -> bool {
    let expected = match operand {
        Operand::Tagged(_) => return true, // The borrowed-use verifier owns this loan.
        Operand::I64(_) => MirType::Integer,
        Operand::Bool(_) => MirType::Bool,
        Operand::StaticText(value) => {
            return function.definition_count(value) == 1
                && function
                    .definition(value)
                    .is_some_and(|(_, _, definition)| {
                        if let MirInstruction::Const {
                            value: ConstValue::String(_),
                            ..
                        } = definition
                        {
                            true
                        } else {
                            false
                        }
                    });
        }
        Operand::Null(value) => {
            return function.definition_count(value) == 1 && direct_null(function, value);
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
                Some(MirInstruction::Invoke {
                    operation,
                    normal_landing,
                    fault_landing,
                    ..
                }) if (!require_normal_placement
                    || (*normal_landing == block
                        && normal_landing != fault_landing
                        && function
                            .actual_predecessors()
                            .get(&block)
                            .map(Vec::as_slice)
                            == Some(&[*invoke_block])))
                    && ((expected == MirType::Integer
                        && operation.normal_result_kind()
                            == Some(InvokeNormalResultKind::I64))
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
    all_dependencies_grounded(seen.len(), &parents, seeds)
}

fn all_dependencies_grounded(
    count: usize,
    reverse: &HashMap<ValueId, Vec<ValueId>>,
    mut bases: Vec<ValueId>,
) -> bool {
    let mut grounded = HashSet::new();
    while let Some(current) = bases.pop() {
        if grounded.insert(current) {
            bases.extend(reverse.get(&current).into_iter().flatten().copied());
        }
    }
    grounded.len() == count
}

#[cfg(test)]
#[path = "scalar_origin_tests.rs"]
mod tests;
