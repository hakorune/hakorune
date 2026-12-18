//! The one proof that a value is an i64, read from the function alone: a
//! value table row proves nothing, and a tagged formal or its copy is never
//! an integer.
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
use crate::mir::{BinaryOp, ConstValue, MirFunction, MirInstruction as MI, MirType, ValueId};
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;
use std::collections::BTreeMap;

/// How far a proof may reach.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IntegerProofV1 {
    /// A constant, an i64 formal on the existing i64 lane (or with no list),
    /// or a copy of one: what a field write or a Birth actual may carry.
    Direct,
    /// Also the arithmetic of proven integers and an i64 call result: what a
    /// declared `i64` return may give back.
    Derived,
}

pub(super) struct IntegersV1<'a> {
    function: &'a MirFunction,
    carriers: Option<&'a [Lane]>,
    defining: BTreeMap<ValueId, &'a MI>,
}

impl<'a> IntegersV1<'a> {
    pub(super) fn of(function: &'a MirFunction, carriers: Option<&'a [Lane]>) -> Self {
        let mut defining = BTreeMap::new();
        for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
            if let Some(dst) = row.dst_value() {
                defining.insert(dst, row);
            }
        }
        Self { function, carriers, defining }
    }

    pub(super) fn proves(&self, value: ValueId, proof: IntegerProofV1) -> bool {
        self.proves_within(value, proof, self.defining.len() + 1)
    }

    fn proves_within(&self, value: ValueId, proof: IntegerProofV1, fuel: usize) -> bool {
        if fuel == 0 {
            return false;
        }
        match self.defining.get(&value) {
            Some(MI::Const { value: ConstValue::Integer(_), .. }) => true,
            Some(MI::Copy { src, .. }) => self.proves_within(*src, proof, fuel - 1),
            Some(MI::BinOp { op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div, lhs, rhs, .. })
                if proof == IntegerProofV1::Derived =>
            {
                self.proves_within(*lhs, proof, fuel - 1) && self.proves_within(*rhs, proof, fuel - 1)
            }
            Some(MI::InvokeNormalResult { invoke_block, .. }) if proof == IntegerProofV1::Derived => matches!(
                self.function.blocks.get(invoke_block).and_then(|block| block.terminator.as_ref()),
                Some(MI::Invoke { operation: InvokeOperation::Call { result: InvokeCallResultKind::I64, .. }, .. })
            ),
            Some(_) => false,
            None => self.function.params.iter().zip(&self.function.signature.params).enumerate().any(
                |(at, (formal, ty))| {
                    *formal == value
                        && *ty == MirType::Integer
                        && self.carriers.is_none_or(|lanes| lanes.get(at) == Some(&Lane::ExistingCallableI64))
                },
            ),
        }
    }
}
