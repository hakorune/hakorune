//! The one proof that a value is an i64, read from the function alone: a
//! value table row proves nothing, and a tagged formal or its copy is never
//! an integer.
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
use crate::mir::value_origin::{build_value_def_map, ValueOriginQueryContext};
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, MirFunction, MirInstruction as MI, MirType, ValueId};
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;
use std::collections::{BTreeMap, BTreeSet};

use super::{shape::error, DecodedFunction, Definitions};

/// How far a proof may reach.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IntegerProofV1 {
    /// A constant, an i64 formal on the existing i64 lane (or with no list),
    /// or a copy of one: what a field write or a Birth actual may carry.
    Direct,
    /// Also arithmetic, PHIs with proven inputs, an i64 call result and an
    /// Array count: what a declared `i64` return may give back.
    Derived,
}

pub(super) struct IntegersV1<'a> {
    function: &'a MirFunction,
    carriers: Option<&'a [Lane]>,
    defining: BTreeMap<ValueId, (BasicBlockId, usize, &'a MI)>,
    call_formals: Option<&'a BTreeSet<ValueId>>,
    positive_mod_rhs: BTreeSet<ValueId>,
}

impl<'a> IntegersV1<'a> {
    pub(super) fn of(function: &'a MirFunction, carriers: Option<&'a [Lane]>) -> Self {
        let mut defining = BTreeMap::new();
        let mut positive_mod_rhs = BTreeSet::new();
        for (&block_id, block) in &function.blocks {
            for (index, row) in block.all_instructions().enumerate() {
                if let Some(dst) = row.dst_value() {
                    defining.insert(dst, (block_id, index, row));
                }
                if let MI::BinOp { op: BinaryOp::Mod, rhs, .. } = row {
                    positive_mod_rhs.insert(*rhs);
                }
            }
        }
        if !positive_mod_rhs.is_empty() {
            let definitions = build_value_def_map(function);
            let mut origins = ValueOriginQueryContext::new(function, &definitions);
            positive_mod_rhs.retain(|rhs| {
                matches!(
                    defining.get(&origins.origin(*rhs)),
                    Some((_, _, MI::Const { value: ConstValue::Integer(value), .. })) if *value > 0
                )
            });
        }
        Self { function, carriers, defining, call_formals: None, positive_mod_rhs }
    }

    /// Check remainder rows even when their results are unused.
    fn verify_modulo(&self) -> Result<(), String> {
        for &(_, _, row) in self.defining.values() {
            let MI::BinOp { op: BinaryOp::Mod, dst, .. } = row else {
                continue;
            };
            if !self.proves(*dst, IntegerProofV1::Derived) {
                return Err(error("binary-outside-profile"));
            }
            if self.function.metadata.value_types.get(dst).is_some_and(|ty|
                *ty != MirType::Unknown && *ty != MirType::Integer)
            {
                return Err(error("producer-type-drift"));
            }
        }
        Ok(())
    }

    pub(super) fn proves(&self, value: ValueId, proof: IntegerProofV1) -> bool {
        let mut pending = vec![value];
        let mut visited = BTreeSet::new();
        let mut users = BTreeMap::<ValueId, Vec<ValueId>>::new();
        let mut grounded = Vec::new();
        while let Some(current) = pending.pop() {
            if !visited.insert(current) {
                continue;
            }
            let Some(inputs) = self.inputs(current, proof) else {
                return false;
            };
            if inputs.is_empty() {
                grounded.push(current);
            }
            for input in inputs {
                users.entry(input).or_default().push(current);
                pending.push(input);
            }
        }

        // All dependencies have admissible producers. Check that each also
        // reaches a real base, so an initialized recurrence is allowed but
        // a closed cycle cannot prove itself, even beside a proven operand.
        // The independent MIR verifier checks where each input is available.
        while let Some(current) = grounded.pop() {
            if visited.remove(&current) {
                if let Some(dependents) = users.remove(&current) {
                    grounded.extend(dependents);
                }
            }
        }
        visited.is_empty()
    }

    /// A base has no inputs. Every input of a derived producer must be proven.
    fn inputs(&self, value: ValueId, proof: IntegerProofV1) -> Option<Vec<ValueId>> {
        let Some(&(block, index, row)) = self.defining.get(&value) else {
            if let Some(formals) = self.call_formals {
                return formals.contains(&value).then(Vec::new);
            }
            return self.function.params.iter().zip(&self.function.signature.params).enumerate().any(
                |(at, (formal, ty))| {
                    *formal == value
                        && *ty == MirType::Integer
                        && self.carriers.is_none_or(|lanes| lanes.get(at) == Some(&Lane::ExistingCallableI64))
                },
            ).then(Vec::new);
        };
        let inputs = match row {
            MI::Const { value: ConstValue::Integer(_), .. } => return Some(Vec::new()),
            MI::Copy { src, .. } => vec![*src],
            MI::BinOp {
                op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div, lhs, rhs, ..
            } if proof == IntegerProofV1::Derived => vec![*lhs, *rhs],
            MI::BinOp { op: BinaryOp::Mod, lhs, rhs, .. }
                if proof == IntegerProofV1::Derived && self.positive_mod_rhs.contains(rhs) =>
            {
                vec![*lhs, *rhs]
            }
            MI::Phi { inputs, .. } if proof == IntegerProofV1::Derived => {
                // Entry has an implicit incoming path with no PHI operand.
                return (block != self.function.entry_block && !inputs.is_empty())
                    .then(|| inputs.iter().map(|(_, value)| *value).collect());
            }
            // An Array count: the row fixes its i64 result.
            row @ MI::ArrayRead { .. } if proof == IntegerProofV1::Derived => return
                crate::mir::public_seed_profile::direct_scalar_result(row)
                    .is_some_and(|(_, ty)| ty == MirType::Integer).then(Vec::new),
            MI::InvokeNormalResult { invoke_block, .. } if proof == IntegerProofV1::Derived => return matches!(
                self.function.blocks.get(invoke_block).and_then(|block| block.terminator.as_ref()),
                Some(MI::Invoke { operation: InvokeOperation::Call { result: InvokeCallResultKind::I64, .. }, .. })
            ).then(Vec::new),
            _ => return None,
        };
        // Ordinary operands must already exist in this block. A back edge
        // supplies the previous iteration only through a PHI.
        (proof == IntegerProofV1::Direct || inputs.iter().all(|input| self.defining.get(input).is_none_or(
            |&(def_block, def_index, _)| def_block != block || def_index < index,
        ))).then_some(inputs)
    }
}

/// Check v3 remainder rows and ordinary call results from decoded producers.
/// The existing Bool call lane is checked by correspondence.
pub(super) fn verify_integer_operations(
    functions: &[DecodedFunction],
    definitions: &Definitions<'_>,
) -> Result<(), String> {
    let by_name: BTreeMap<_, _> = functions.iter()
        .map(|decoded| (decoded.function.signature.name.as_str(), decoded))
        .collect();
    for caller in functions {
        check_caller(caller, definitions, &by_name)
            .map_err(|reason| format!("{reason} function={}", caller.function.signature.name))?;
    }
    Ok(())
}

fn check_caller(
    caller: &DecodedFunction,
    definitions: &Definitions<'_>,
    functions: &BTreeMap<&str, &DecodedFunction>,
) -> Result<(), String> {
    let caller_integers = IntegersV1::of(&caller.function, caller.carriers.as_deref());
    caller_integers.verify_modulo()?;
    let calls = caller.function.blocks.values().flat_map(|block| &block.instructions)
        .filter_map(|row| match row { MI::Call(call) => Some(call), _ => None });
    for call in calls {
        let target = super::instruction::static_call_key(call)
            .and_then(|key| definitions.get(&key))
            .and_then(|wire| wire["name"].as_str())
            .and_then(|name| functions.get(name))
            .ok_or_else(|| error("foreign-invoke-target"))?;
        if target.function.signature.return_type == MirType::Bool {
            continue;
        }
        if !proves_call_result(target, &caller_integers, &call.args) {
            return Err(error("invoke-result-type"));
        }
        let dst = call.dst.ok_or_else(|| error("missing-call-result"))?;
        if caller.function.metadata.value_types.get(&dst).is_some_and(|ty|
            *ty != MirType::Unknown && *ty != MirType::Integer)
        {
            return Err(error("producer-type-drift"));
        }
    }
    Ok(())
}

fn proves_call_result(
    target: &DecodedFunction,
    caller: &IntegersV1<'_>,
    args: &[ValueId],
) -> bool {
    let function = &target.function;
    let carriers = target.carriers.as_deref();
    let backed = function.params.iter().zip(&function.signature.params).zip(args)
        .enumerate()
        .filter_map(|(index, ((&formal, ty), &actual))| {
            let i64_lane = carriers.map_or(*ty == MirType::Integer, |rows|
                rows.get(index) == Some(&Lane::ExistingCallableI64));
            (i64_lane && matches!(ty, MirType::Integer | MirType::Unknown)
                && caller.proves(actual, IntegerProofV1::Derived)).then_some(formal)
        })
        .collect::<BTreeSet<_>>();
    let mut integers = IntegersV1::of(function, carriers);
    integers.call_formals = Some(&backed);
    let reachable = crate::mir::function::cfg::compute_reachable_blocks(function);
    let mut returns = function.blocks.iter().filter_map(|(block, body)| match &body.terminator {
        Some(MI::Return { value }) if reachable.contains(block) => Some(*value),
        _ => None,
    });
    let Some(first) = returns.next() else { return false; };
    std::iter::once(first).chain(returns)
        .all(|value| value.is_some_and(|id| integers.proves(id, IntegerProofV1::Derived)))
}
