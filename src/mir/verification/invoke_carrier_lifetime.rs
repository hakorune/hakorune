//! Verify dynamic carrier ownership and loans on completed MIR.
use crate::mir::function::cfg::compute_reachable_rpo;
use crate::mir::instruction::{InvokeNormalResultKind, InvokeOperation};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{BasicBlockId, ConstValue, MirInstruction, ValueId};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet, HashMap};

type Failure = (BasicBlockId, &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    False,
    True,
    Either,
}

impl From<bool> for Flag {
    fn from(bit: bool) -> Self {
        if bit {
            Self::True
        } else {
            Self::False
        }
    }
}

type Supports = BTreeSet<ValueId>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Residence {
    Owned,
    Alias(Supports),
    Borrowed(Supports),
    // Owned on the true edge of the paired flag. None marks a dead loan on
    // the false edge. A dead loan must not discard the other edge's owner.
    Joined(Option<Supports>),
}

impl Residence {
    fn may_own(&self) -> bool {
        matches!(self, Self::Owned | Self::Joined(_))
    }
}

#[derive(Clone, Debug, Default)]
struct State {
    values: BTreeMap<ValueId, Residence>,
    flags: BTreeMap<ValueId, Flag>,
    faulted: bool,
}

impl State {
    fn root(&self, value: ValueId, read: bool) -> Option<ValueId> {
        let mut pending = vec![(value, false)];
        let mut visited = BTreeMap::new();
        let mut owner = None;
        while let Some((source, leaving)) = pending.pop() {
            if leaving {
                visited.insert(source, true);
                continue;
            }
            match visited.get(&source) {
                Some(true) => continue,
                Some(false) => return None,
                None => {}
            }
            let supports = match self.values.get(&source)? {
                Residence::Owned => {
                    if !read && owner.replace(source).is_some_and(|prior| prior != source) {
                        return None;
                    }
                    continue;
                }
                Residence::Alias(supports) => supports,
                Residence::Borrowed(supports) | Residence::Joined(Some(supports)) if read => {
                    supports
                }
                _ => return None,
            };
            visited.insert(source, false);
            pending.push((source, true));
            pending.extend(supports.iter().map(|&support| (support, false)));
        }
        if read {
            Some(value)
        } else {
            owner
        }
    }

    fn forget(&mut self, value: ValueId) {
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            if self.values.remove(&value).is_none() {
                continue;
            }
            for (&alias, resident) in &mut self.values {
                match resident {
                    Residence::Alias(supports) | Residence::Borrowed(supports)
                        if supports.contains(&value) =>
                    {
                        pending.push(alias)
                    }
                    Residence::Joined(loan)
                        if loan.as_ref().is_some_and(|s| s.contains(&value)) =>
                    {
                        *loan = None;
                    }
                    _ => {}
                }
            }
        }
    }

    fn narrow(&mut self, flag: ValueId, bit: bool, paired: &BTreeMap<ValueId, ValueId>) {
        self.flags.insert(flag, Flag::from(bit));
        let mut dead = Vec::new();
        for (&carrier, resident) in &mut self.values {
            if let Residence::Joined(loan) = resident {
                if paired.get(&carrier) != Some(&flag) {
                    continue;
                }
                if bit {
                    *resident = Residence::Owned;
                } else if let Some(supports) = loan.take() {
                    *resident = Residence::Borrowed(supports);
                } else {
                    dead.push(carrier);
                }
            }
        }
        for carrier in dead {
            self.forget(carrier);
        }
    }

    fn join(
        &mut self,
        incoming: Self,
        paired: &BTreeMap<ValueId, ValueId>,
    ) -> Result<bool, &'static str> {
        use Residence::{Alias, Borrowed, Joined, Owned};
        let mut changed = incoming.faulted && !self.faulted;
        self.faulted |= incoming.faulted;
        self.flags.retain(|flag, saved| {
            let Some(next) = incoming.flags.get(flag) else {
                changed = true;
                return false;
            };
            if saved != next && *saved != Flag::Either {
                *saved = Flag::Either;
                changed = true;
            }
            true
        });
        for (&carrier, next) in &incoming.values {
            if !self.values.contains_key(&carrier) && next.may_own() {
                return Err("carrier/missing-end");
            }
        }
        let mut dead = Vec::new();
        for (&carrier, saved) in &mut self.values {
            let Some(next) = incoming.values.get(&carrier) else {
                if saved.may_own() {
                    return Err("carrier/missing-end");
                }
                dead.push(carrier);
                continue;
            };
            if saved == next {
                continue;
            }
            if !paired.contains_key(&carrier) && saved.may_own() != next.may_own() {
                return Err("carrier/missing-end");
            }
            let joined = match (&*saved, next) {
                (Alias(left), Alias(right)) => Alias(left.union(right).copied().collect()),
                (Borrowed(left), Borrowed(right))
                | (Alias(left), Borrowed(right))
                | (Borrowed(left), Alias(right)) => Borrowed(left.union(right).copied().collect()),
                (Owned, Borrowed(loan)) | (Borrowed(loan), Owned) => Joined(Some(loan.clone())),
                (Owned, Joined(loan)) | (Joined(loan), Owned) => Joined(loan.clone()),
                (Joined(None), Borrowed(_) | Joined(_))
                | (Borrowed(_) | Joined(_), Joined(None)) => Joined(None),
                (Joined(Some(left)), Joined(Some(right)))
                | (Borrowed(left), Joined(Some(right)))
                | (Joined(Some(left)), Borrowed(right)) => {
                    Joined(Some(left.union(right).copied().collect()))
                }
                _ => return Err("carrier/phi-ownership"),
            };
            changed |= *saved != joined;
            *saved = joined;
        }
        for carrier in dead {
            changed = true;
            self.forget(carrier);
        }
        Ok(changed)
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

    fn flag(&self, state: &State, value: ValueId) -> Option<Flag> {
        let value = self.uncopy(value);
        match self.function.definition(value) {
            Some((
                _,
                _,
                MirInstruction::Const {
                    value: ConstValue::Bool(bit),
                    ..
                },
            )) => Some(Flag::from(*bit)),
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
            let resident = state.values.get(&source).cloned();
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
                    let actual = match resident {
                        Residence::Owned => Flag::True,
                        Residence::Borrowed(_) => Flag::False,
                        Residence::Joined(_) => Flag::Either,
                        Residence::Alias(_) => return Err((into, "carrier/phi-ownership")),
                    };
                    if actual != bit || !moves.insert(source) {
                        return Err((into, "carrier/phi-ownership"));
                    }
                    resident
                } else if bit == Flag::True {
                    let owner = state
                        .root(source, false)
                        .ok_or((into, "carrier/phi-ownership"))?;
                    if !moves.insert(owner) {
                        return Err((into, "carrier/phi-duplicate"));
                    }
                    Residence::Owned
                } else if readable {
                    Residence::Borrowed(Supports::from([source]))
                } else {
                    Residence::Borrowed(Supports::new())
                }
            } else if readable {
                if source == *dst {
                    continue;
                }
                Residence::Alias(Supports::from([source]))
            } else {
                Residence::Borrowed(Supports::new())
            };
            results.push((*dst, result));
        }
        for source in moves {
            state.forget(source);
        }
        for (value, _) in &results {
            if state.values.get(value).is_some_and(Residence::may_own) {
                return Err((into, "carrier/phi-overwrites-owner"));
            }
            state.forget(*value);
        }
        state.values.extend(results.iter().cloned());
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
    analyze(function).map(|_| ())
}

fn analyze(function: &FunctionVerificationGeometry<'_>) -> Result<usize, Failure> {
    let image = CarrierImage::build(function)?;
    if image.carried.is_empty() {
        return Ok(0);
    }
    let entry = function.entry_block;
    // The edge transfer installs all PHIs before merging. Each block has one
    // saved entry state, which is widened by new predecessors and loop edges.
    let mut inputs = BTreeMap::from([(entry, State::default())]);
    // Process forward edges before their joins. The order is a scheduling
    // hint only; the transfer below still follows actual terminator edges.
    let ranks: HashMap<_, _> = compute_reachable_rpo(function)
        .into_iter()
        .enumerate()
        .map(|(rank, block)| (block, rank))
        .collect();
    let priority = |block| (ranks.get(&block).copied().unwrap_or(usize::MAX), block);
    let mut pending = BTreeSet::from([priority(entry)]);
    let mut visits = 0;
    while let Some((_, id)) = pending.pop_first() {
        visits += 1;
        let mut state = inputs[&id].clone();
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
        if successors.is_empty() && state.values.values().any(Residence::may_own) {
            return Err((id, "carrier/missing-end"));
        }
        for target in successors {
            let mut next = state.clone();
            if let Some(MirInstruction::Branch {
                condition,
                then_bb,
                else_bb,
                ..
            }) = &block.terminator
            {
                if then_bb != else_bb {
                    let bit = target == *then_bb;
                    match image.flag(&state, *condition) {
                        Some(Flag::Either) => {
                            next.narrow(image.uncopy(*condition), bit, &image.paired)
                        }
                        Some(known) if known != Flag::from(bit) => continue,
                        _ => {}
                    }
                }
            }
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
            let changed = match inputs.entry(target) {
                Entry::Vacant(slot) => {
                    slot.insert(next);
                    true
                }
                Entry::Occupied(mut slot) => slot
                    .get_mut()
                    .join(next, &image.paired)
                    .map_err(|reason| (target, reason))?,
            };
            if changed {
                pending.insert(priority(target));
            }
        }
    }
    Ok(visits)
}

#[cfg(test)]
#[path = "invoke_carrier_lifetime_tests.rs"]
pub(super) mod tests;
