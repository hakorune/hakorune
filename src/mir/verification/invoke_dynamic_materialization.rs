//! Verify acquisition and lifetime of opaque carriers from completed SSA.
//! The Invoke's ordinary use and edge checks require that operands reach the acquisition.
use crate::mir::instruction::{DynamicMaterializationOperandV1 as Operand, InvokeNormalResultKind, InvokeOperation};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, MirInstruction, MirType, ValueId};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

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

type Failure = (BasicBlockId, &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Residence {
    Owned,
    Alias(ValueId),
    Loan(ValueId),
    Passive,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    values: BTreeMap<ValueId, Residence>,
    flags: BTreeMap<ValueId, bool>,
    faulted: bool,
}

impl State {
    fn root(&self, mut value: ValueId, read: bool) -> Option<ValueId> {
        for _ in 0..=self.values.len() {
            match self.values.get(&value)? {
                Residence::Owned => return Some(value),
                Residence::Passive if read => return Some(value),
                Residence::Alias(source) => value = *source,
                Residence::Loan(source) if read => value = *source,
                _ => return None,
            }
        }
        None
    }

    fn forget(&mut self, value: ValueId) {
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            if self.values.remove(&value).is_none() {
                continue;
            }
            pending.extend(self.values.iter().filter_map(|(&alias, residence)| {
                matches!(residence, Residence::Alias(base) | Residence::Loan(base) if *base == value)
                    .then_some(alias)
            }));
        }
    }
}

struct CarrierImage<'a, 'f> {
    function: &'a FunctionVerificationGeometry<'f>,
    produced: BTreeMap<BasicBlockId, (BasicBlockId, ValueId)>,
    carried: BTreeSet<ValueId>,
    paired: BTreeMap<ValueId, ValueId>,
    phis: BTreeMap<BasicBlockId, Vec<ValueId>>,
}

impl<'a, 'f> CarrierImage<'a, 'f> {
    fn build(function: &'a FunctionVerificationGeometry<'f>) -> Result<Self, Failure> {
        let mut image = Self {
            function,
            produced: BTreeMap::new(),
            carried: BTreeSet::new(),
            paired: BTreeMap::new(),
            phis: BTreeMap::new(),
        };
        let mut ends = Vec::new();
        for (&id, block) in &function.blocks {
            let Some(MirInstruction::Invoke {
                operation,
                normal_landing,
                ..
            }) = &block.terminator
            else {
                continue;
            };
            if let InvokeOperation::DynamicCarrierEnd { carrier } = operation {
                ends.push((id, *carrier));
            }
            if operation.normal_result_kind() == Some(InvokeNormalResultKind::DynamicCarrier) {
                let Some(&(1, landing, value)) = function.invoke_projections().get(&id) else {
                    return Err((id, "carrier/result-placement"));
                };
                if landing != *normal_landing {
                    return Err((id, "carrier/result-placement"));
                }
                image.produced.insert(id, (landing, value));
                image.carried.insert(value);
            }
        }
        if image.carried.is_empty() {
            return match ends.first() {
                Some(&(id, _)) => Err((id, "carrier/end-origin")),
                None => Ok(image),
            };
        }

        let mut transports = BTreeMap::<_, Vec<_>>::new();
        for &value in function.definitions().keys() {
            match function.definition(value) {
                Some((_, _, MirInstruction::Copy { src, .. })) => {
                    transports.entry(*src).or_default().push(value);
                }
                Some((_, _, MirInstruction::Phi { inputs, .. })) => {
                    for (_, input) in inputs {
                        transports.entry(*input).or_default().push(value);
                    }
                }
                _ => {}
            }
        }
        let mut pending: Vec<_> = image.carried.iter().copied().collect();
        while let Some(from) = pending.pop() {
            for &into in transports.get(&from).into_iter().flatten() {
                if image.carried.insert(into) {
                    pending.push(into);
                }
            }
        }
        for (id, value) in ends {
            if !image.carried.contains(&value) {
                return Err((id, "carrier/end-origin"));
            }
        }
        for &carrier in &image.carried {
            if let Some((block, _)) = image.phi(carrier) {
                image.phis.entry(block).or_default().push(carrier);
            }
        }
        image.index_pairs()?;
        Ok(image)
    }

    fn uncopy(&self, mut value: ValueId) -> ValueId {
        for _ in 0..=self.function.definitions().len() {
            match self.function.definition(value) {
                Some((_, _, MirInstruction::Copy { src, .. })) => value = *src,
                _ => return value,
            }
        }
        ValueId::INVALID
    }

    fn phi(&self, value: ValueId) -> Option<(BasicBlockId, &[(BasicBlockId, ValueId)])> {
        match self.function.definition(value)? {
            (block, _, MirInstruction::Phi { inputs, .. }) => Some((block, inputs)),
            _ => None,
        }
    }

    fn input(&self, phi: ValueId, predecessor: BasicBlockId) -> Option<ValueId> {
        self.phi(phi)?
            .1
            .iter()
            .find_map(|(source, value)| (*source == predecessor).then(|| self.uncopy(*value)))
    }

    fn index_pairs(&mut self) -> Result<(), Failure> {
        let mut pending = Vec::new();
        for block in self.function.blocks.values() {
            let Some(MirInstruction::Branch {
                condition,
                then_bb,
                else_bb,
                ..
            }) = &block.terminator
            else {
                continue;
            };
            let Some(then) = self.function.blocks.get(then_bb) else {
                continue;
            };
            let Some(MirInstruction::Invoke {
                operation: InvokeOperation::DynamicCarrierEnd { carrier },
                normal_landing,
                ..
            }) = &then.terminator
            else {
                continue;
            };
            if then_bb == else_bb || !then.instructions.is_empty() {
                continue;
            }
            let mut target = *normal_landing;
            for _ in 0..self.function.blocks.len() {
                if target == *else_bb {
                    pending.push((self.uncopy(*carrier), self.uncopy(*condition)));
                    break;
                }
                let Some(landing) = self.function.blocks.get(&target) else {
                    break;
                };
                let Some(MirInstruction::Jump {
                    target: next,
                    edge_args: None,
                }) = &landing.terminator
                else {
                    break;
                };
                if !landing.instructions.is_empty() {
                    break;
                }
                target = *next;
            }
        }
        while let Some((carrier, flag)) = pending.pop() {
            let (Some((block, edges)), Some((flag_block, _))) = (self.phi(carrier), self.phi(flag))
            else {
                continue;
            };
            if block != flag_block || !self.carried.contains(&carrier) {
                return Err((block, "carrier/flag-origin"));
            }
            if let Some(old) = self.paired.get(&carrier) {
                if *old != flag {
                    return Err((block, "carrier/flag-conflict"));
                }
                continue;
            }
            let incoming: Vec<_> = edges.iter().map(|(pred, value)| (*pred, *value)).collect();
            self.paired.insert(carrier, flag);
            for (pred, source) in incoming {
                let input = self.input(flag, pred).ok_or((block, "carrier/flag-edge"))?;
                if self.phi(input).is_some() {
                    let source = self.uncopy(source);
                    if self.phi(source).is_none() {
                        return Err((block, "carrier/flag-origin"));
                    }
                    pending.push((source, input));
                }
            }
        }
        Ok(())
    }

    fn flag(&self, state: &State, value: ValueId) -> Option<bool> {
        let value = self.uncopy(value);
        match self.function.definition(value) {
            Some((
                _,
                _,
                MirInstruction::Const {
                    value: ConstValue::Bool(bit),
                    ..
                },
            )) => Some(*bit),
            _ => state.flags.get(&value).copied(),
        }
    }

    fn passive(&self, value: ValueId) -> bool {
        matches!(
            self.function.definition(value),
            Some((
                _,
                _,
                MirInstruction::Const {
                    value: ConstValue::Null | ConstValue::String(_),
                    ..
                }
            ))
        )
    }

    /// Resolve every input against the same predecessor before clearing any slot.
    fn edge(
        &self,
        from: BasicBlockId,
        into: BasicBlockId,
        state: &mut State,
    ) -> Result<(), Failure> {
        let Some(phis) = self.phis.get(&into) else {
            return Ok(());
        };
        let mut moves = BTreeSet::new();
        let mut results = Vec::new();
        let mut flags = Vec::new();
        for dst in phis {
            let source = self.input(*dst, from).ok_or((into, "carrier/phi-edge"))?;
            let resident = state.values.get(&source).copied();
            let readable = state.root(source, true).is_some();
            if !readable && !self.passive(source) {
                return Err((into, "carrier/phi-not-live"));
            }
            let result = if let Some(&flag) = self.paired.get(dst) {
                let input = self.input(flag, from).ok_or((into, "carrier/flag-edge"))?;
                let bit = self
                    .flag(state, input)
                    .ok_or((into, "carrier/flag-value"))?;
                flags.push((flag, bit));
                if self.phi(input).is_some() {
                    if self.paired.get(&source) != Some(&input) {
                        return Err((into, "carrier/flag-origin"));
                    }
                    let resident = resident.ok_or((into, "carrier/phi-not-live"))?;
                    if (resident == Residence::Owned) != bit || !moves.insert(source) {
                        return Err((into, "carrier/phi-ownership"));
                    }
                    resident
                } else if bit {
                    let owner = state
                        .root(source, false)
                        .ok_or((into, "carrier/phi-ownership"))?;
                    if !moves.insert(owner) {
                        return Err((into, "carrier/phi-duplicate"));
                    }
                    Residence::Owned
                } else if readable {
                    Residence::Loan(source)
                } else {
                    Residence::Passive
                }
            } else if readable {
                if source == *dst {
                    continue;
                }
                Residence::Alias(source)
            } else {
                Residence::Passive
            };
            results.push((*dst, result));
        }
        for source in moves {
            state.forget(source);
        }
        for &(value, _) in &results {
            if state.values.get(&value) == Some(&Residence::Owned) {
                return Err((into, "carrier/phi-overwrites-owner"));
            }
            state.forget(value);
        }
        state.values.extend(results.iter().copied());
        state.flags.extend(flags);
        if results
            .into_iter()
            .any(|(value, _)| state.root(value, true).is_none())
        {
            return Err((into, "carrier/phi-loan-support"));
        }
        Ok(())
    }
}

/// Follow the owned carrier obligations independently of source cleanup order.
pub(super) fn check_carrier_lifetime(
    function: &FunctionVerificationGeometry<'_>,
) -> Result<(), Failure> {
    let image = CarrierImage::build(function)?;
    if image.carried.is_empty() {
        return Ok(());
    }
    let mut pending = VecDeque::from([(function.entry_block, State::default())]);
    let mut seen = BTreeSet::new();
    while let Some((id, mut state)) = pending.pop_front() {
        if !seen.insert((id, state.clone())) {
            continue;
        }
        let block = function.blocks.get(&id).ok_or((id, "carrier/block"))?;
        for row in block.all_instructions() {
            if matches!(
                row,
                MirInstruction::Phi { .. } | MirInstruction::KeepAlive { .. }
            ) {
                continue;
            }
            for used in row.used_values() {
                if image.carried.contains(&used) && state.root(image.uncopy(used), true).is_none() {
                    return Err((id, "carrier/use-not-live"));
                }
            }
            let end = match row {
                MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicCarrierEnd { carrier },
                    ..
                } => Some(*carrier),
                MirInstruction::Return { value: Some(value) } if image.carried.contains(value) => {
                    if state.faulted {
                        return Err((id, "carrier/return-on-fault"));
                    }
                    // Return hands over the actual owned operand. The signature and
                    // calling convention have their separate ABI checks.
                    Some(*value)
                }
                _ => None,
            };
            if let Some(value) = end {
                let owner = state
                    .root(image.uncopy(value), false)
                    .ok_or((id, "carrier/end-owner"))?;
                state.forget(owner);
            }
        }
        let successors = block.successors_from_terminator();
        if successors.is_empty()
            && state
                .values
                .values()
                .any(|value| *value == Residence::Owned)
        {
            return Err((id, "carrier/missing-end"));
        }
        for target in successors {
            if let Some(MirInstruction::Branch {
                condition,
                then_bb,
                else_bb,
                ..
            }) = &block.terminator
            {
                if then_bb != else_bb
                    && image
                        .flag(&state, *condition)
                        .is_some_and(|bit| bit != (target == *then_bb))
                {
                    continue;
                }
            }
            let mut next = state.clone();
            next.faulted |= matches!(&block.terminator,
                Some(MirInstruction::Invoke { fault_landing, .. }) if *fault_landing == target);
            if let Some(&(landing, value)) = image
                .produced
                .get(&id)
                .filter(|(landing, _)| *landing == target)
            {
                if next.values.insert(value, Residence::Owned).is_some() {
                    return Err((landing, "carrier/acquire-overwrites-owner"));
                }
            }
            image.edge(id, target, &mut next)?;
            pending.push_back((target, next));
        }
    }
    Ok(())
}
