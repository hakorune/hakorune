use super::{
    exact_numeric_type_for_value_fact, ExactNumericValueFact, ExactNumericValueFactSource,
};
use crate::mir::exact_numeric_unification::{
    unify_exact_numeric_inputs, ExactNumericMergeSite,
};
use crate::mir::{BasicBlockId, BinaryOp, MirFunction, MirInstruction, ValueId};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactNumericBinaryOpRouteFact {
    pub block: BasicBlockId,
    pub instruction_index: usize,
    pub dst: ValueId,
    pub op: BinaryOp,
    pub lhs: ValueId,
    pub rhs: ValueId,
    pub declared_type_name: String,
}

pub(super) fn try_publish_binary_op_arithmetic_fact(
    facts: &mut BTreeMap<ValueId, ExactNumericValueFact>,
    dst: ValueId,
    op: BinaryOp,
    lhs: ValueId,
    rhs: ValueId,
) -> bool {
    if !is_exact_numeric_arithmetic_op(op) {
        return false;
    }
    if facts.contains_key(&dst) {
        return false;
    }

    let incoming = [
        facts.get(&lhs).and_then(exact_numeric_type_for_value_fact),
        facts.get(&rhs).and_then(exact_numeric_type_for_value_fact),
    ];
    let Ok(Some(ty)) =
        unify_exact_numeric_inputs(ExactNumericMergeSite::BinaryOpArithmetic, &incoming)
    else {
        return false;
    };

    facts.insert(
        dst,
        ExactNumericValueFact {
            declared_type_name: ty.source_name,
            source: ExactNumericValueFactSource::BinaryOp { op, lhs, rhs },
        },
    );
    true
}

pub(super) fn collect_binary_op_route_facts(
    function: &MirFunction,
    facts: &BTreeMap<ValueId, ExactNumericValueFact>,
) -> Vec<ExactNumericBinaryOpRouteFact> {
    let mut route_facts = Vec::new();
    for block_id in function.block_ids() {
        let Some(block) = function.get_block(block_id) else {
            continue;
        };
        for (instruction_index, spanned) in block.all_spanned_instructions_enumerated() {
            let MirInstruction::BinOp { dst, op, lhs, rhs } = spanned.inst else {
                continue;
            };
            if !is_exact_numeric_arithmetic_op(*op) {
                continue;
            }
            let Some(fact) = facts.get(dst) else {
                continue;
            };
            if !matches!(
                &fact.source,
                ExactNumericValueFactSource::BinaryOp {
                    op: source_op,
                    lhs: source_lhs,
                    rhs: source_rhs,
                } if *source_op == *op && *source_lhs == *lhs && *source_rhs == *rhs
            ) {
                continue;
            }
            route_facts.push(ExactNumericBinaryOpRouteFact {
                block: block_id,
                instruction_index,
                dst: *dst,
                op: *op,
                lhs: *lhs,
                rhs: *rhs,
                declared_type_name: fact.declared_type_name.clone(),
            });
        }
    }
    route_facts
}

fn is_exact_numeric_arithmetic_op(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul)
}
