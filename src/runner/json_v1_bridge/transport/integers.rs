//! The one proof that a value is an i64, read from the function alone: a
//! value table row proves nothing, and a tagged formal or its copy is never
//! an integer.
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, MirFunction, MirInstruction as MI, MirType, ValueId};
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;
use std::collections::{BTreeMap, BTreeSet};

/// How far a proof may reach.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IntegerProofV1 {
    /// A constant, an i64 formal on the existing i64 lane (or with no list),
    /// or a copy of one: what a field write or a Birth actual may carry.
    Direct,
    /// Also arithmetic, PHIs with proven inputs, and an i64 call result:
    /// what a declared `i64` return may give back.
    Derived,
}

pub(super) struct IntegersV1<'a> {
    function: &'a MirFunction,
    carriers: Option<&'a [Lane]>,
    defining: BTreeMap<ValueId, (BasicBlockId, usize, &'a MI)>,
}

impl<'a> IntegersV1<'a> {
    pub(super) fn of(function: &'a MirFunction, carriers: Option<&'a [Lane]>) -> Self {
        let mut defining = BTreeMap::new();
        for (&block_id, block) in &function.blocks {
            for (index, row) in block.all_instructions().enumerate() {
                if let Some(dst) = row.dst_value() {
                    defining.insert(dst, (block_id, index, row));
                }
            }
        }
        Self { function, carriers, defining }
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
            MI::Phi { inputs, .. } if proof == IntegerProofV1::Derived => {
                // Entry has an implicit incoming path with no PHI operand.
                return (block != self.function.entry_block && !inputs.is_empty())
                    .then(|| inputs.iter().map(|(_, value)| *value).collect());
            }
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
