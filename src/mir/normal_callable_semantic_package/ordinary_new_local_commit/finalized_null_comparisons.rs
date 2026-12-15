//! Confirm every recorded null comparison against the final MIR.
use super::*;

impl FinalizedRootSourceHandoffV1 {
    /// Each NullCompare emitted where Resolve fixed the result must still be
    /// the same finished comparison: the evidence's operator, the literal
    /// null on the evidence's side, an I64 or Bool definition on the other
    /// and a used result. A mismatch is returned, never skipped. A computed
    /// I64 definition fits only as the finished append of the very scalar
    /// operation Resolve read, as the original and derived check lends it.
    pub(in crate::mir) fn proven_null_comparisons_v1(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<crate::mir::finalized_root_handoff::ProvenNullComparisonsV1, String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind as Kind;
        let mut proven = crate::mir::finalized_root_handoff::ProvenNullComparisonsV1::default();
        let emitted = self.ledger.null_comparison_emissions.borrow().clone();
        let mut indexes = std::collections::BTreeMap::new();
        let mut finished_operations = None;
        for (site, original) in emitted {
            // A site with fixed evidence emitted twice differently is a
            // conflict, never a site outside the check.
            let original = original.ok_or_else(|| freeze("null-comparison/emission-conflict"))?;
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
            let definitions = indexes.entry(symbol.clone())
                .or_insert_with(|| crate::mir::value_origin::build_value_def_map(function));
            let definition = |value| original_definition(function, definitions, value);
            if !matches!(definition(null),
                Some(MirInstruction::Const { value: crate::mir::ConstValue::Null, .. })) {
                return Err(freeze("null-comparison/null-operand"));
            }
            let other_fits = match (evidence.other().kind(), definition(other)) {
                (Kind::Integer, Some(MirInstruction::Const { value: crate::mir::ConstValue::Integer(_), .. }))
                | (Kind::Bool, Some(MirInstruction::Const { value: crate::mir::ConstValue::Bool(_), .. })) => true,
                (Kind::Integer, Some(MirInstruction::BinOp { dst, .. })) => {
                    use crate::mir::resolved_semantics::home_new_prefix::{
                        CurrentScalarProducerV1 as Producer, NonNullScalarOperandV1 as Operand,
                    };
                    let Operand::CurrentRead(read) = evidence.other() else {
                        return Err(freeze("null-comparison/non-null-operand"));
                    };
                    let Producer::Operation(operation) = read.producer() else {
                        return Err(freeze("null-comparison/non-null-operand"));
                    };
                    let finished = match &finished_operations {
                        Some(finished) => finished,
                        None => finished_operations.insert(self.finished_scalar_destinations_v1(module)?),
                    };
                    finished.iter().any(|(at, value, original)| {
                        std::ptr::eq(*at, function) && value == dst && Rc::ptr_eq(original, operation)
                    })
                }
                _ => false,
            };
            if !other_fits {
                return Err(freeze("null-comparison/non-null-operand"));
            }
            if !value_is_used(function, dst) {
                return Err(freeze("null-comparison/result-unused"));
            }
            proven.insert(symbol, dst, evidence.result())?;
        }
        Ok(proven)
    }
}

impl FinalizedRootSourceHandoffV1 {
    /// Every finished scalar operation destination, original or derived, with
    /// the Resolve operation it was checked against.
    fn finished_scalar_destinations_v1<'m>(
        &self,
        module: &'m crate::mir::MirModule,
    ) -> Result<
        Vec<(*const MirFunction, crate::mir::ValueId, Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1>)>,
        String,
    > {
        let mut finished = Vec::new();
        self.visit_finished_scalar_operations_v1(module, |function, binding, original| {
            let dst = binding.1.dst_value().ok_or_else(|| freeze("null-comparison/operation-destination"))?;
            finished.push((function as *const MirFunction, dst, Rc::clone(original.source())));
            Ok(())
        })?;
        Ok(finished)
    }
}

/// The definition a value has after following plain Copies, read from the
/// canonical definition index.
fn original_definition<'f>(
    function: &'f MirFunction,
    definitions: &crate::mir::value_origin::ValueDefMap,
    value: crate::mir::ValueId,
) -> Option<&'f MirInstruction> {
    let (origin, _) = crate::mir::value_origin::trace_value_origin(function, definitions, value);
    let &(block, index) = definitions.get(&origin)?;
    function.blocks.get(&block)?.instructions.get(index)
}

/// Whether any instruction or terminator of the function reads `value`.
fn value_is_used(function: &MirFunction, value: crate::mir::ValueId) -> bool {
    function.blocks.values().flat_map(|block| block.all_instructions())
        .any(|instruction| instruction.used_values().contains(&value))
}
