//! Confirm every recorded null comparison against the final MIR.
use super::*;

impl FinalizedRootSourceHandoffV1 {
    /// Each NullCompare emitted where Resolve fixed the result must still be
    /// the same finished comparison: the evidence's operator, the literal
    /// null on the evidence's side, an I64 or Bool definition on the other
    /// and a used result. A mismatch is returned, never skipped.
    pub(in crate::mir) fn proven_null_comparisons_v1(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<crate::mir::finalized_root_handoff::ProvenNullComparisonsV1, String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind as Kind;
        let mut proven = crate::mir::finalized_root_handoff::ProvenNullComparisonsV1::default();
        let emitted = self.ledger.null_comparison_emissions.borrow().clone();
        for (site, original) in emitted {
            let Some(original) = original else { continue };
            let evidence = self.ledger.null_comparison_evidence_v1(&site)
                .ok_or_else(|| freeze("null-comparison/evidence-missing"))?;
            let (symbol, (_, finished)) = self.ledger.with_finished_projection(site.owner(), |symbol, projection| {
                Ok((symbol.to_owned(), projection.required_binding(&original, || freeze("null-comparison/producer-removed"))?))
            })?;
            let function = module.functions.get(&symbol)
                .ok_or_else(|| freeze("null-comparison/function-missing"))?;
            let MirInstruction::NullCompare { dst, op, lhs, rhs } = finished else {
                return Err(freeze("null-comparison/instruction-drift"));
            };
            if op != evidence.operator() {
                return Err(freeze("null-comparison/operator-drift"));
            }
            let (null, other) = if evidence.null_on_left() { (lhs, rhs) } else { (rhs, lhs) };
            let definition = |value| original_definition(function, value);
            if !matches!(definition(null),
                Some(MirInstruction::Const { value: crate::mir::ConstValue::Null, .. })) {
                return Err(freeze("null-comparison/null-operand"));
            }
            let other_fits = match (evidence.other().kind(), definition(other)) {
                (Kind::Integer, Some(MirInstruction::Const { value: crate::mir::ConstValue::Integer(_), .. }))
                | (Kind::Bool, Some(MirInstruction::Const { value: crate::mir::ConstValue::Bool(_), .. })) => true,
                _ => false,
            };
            if !other_fits {
                return Err(freeze("null-comparison/non-null-operand"));
            }
            if !function.blocks.values().flat_map(|block| block.all_instructions())
                .any(|instruction| instruction.used_values().contains(&dst)) {
                return Err(freeze("null-comparison/result-unused"));
            }
            proven.insert(symbol, dst, evidence.result())?;
        }
        Ok(proven)
    }
}

/// The definition a value has after following plain Copies.
fn original_definition(function: &MirFunction, mut value: crate::mir::ValueId) -> Option<&MirInstruction> {
    for _ in 0..=function.blocks.len() * 64 {
        let definition = function.blocks.values().flat_map(|block| block.all_instructions())
            .find(|instruction| instruction.dst_value() == Some(value))?;
        match definition {
            MirInstruction::Copy { src, .. } => value = *src,
            other => return Some(other),
        }
    }
    None
}
