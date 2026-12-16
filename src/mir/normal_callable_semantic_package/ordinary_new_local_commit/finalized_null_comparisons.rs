//! Confirm every recorded null comparison against the final MIR.
use super::*;
use crate::mir::verification::geometry::FunctionVerificationGeometry;

impl FinalizedRootSourceHandoffV1 {
    /// Each NullCompare emitted where Resolve fixed the result must still be
    /// the same finished comparison: the evidence's operator, the literal
    /// null on the evidence's side, an I64 or Bool definition on the other
    /// and a used result. A mismatch is returned, never skipped. A read whose
    /// producer is a computed Local initializer fits only through plain
    /// Copies to that initializer's own finished root result, reaching the
    /// comparison; a constant never stands in for it.
    pub(in crate::mir) fn proven_null_comparisons_v1(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<crate::mir::finalized_root_handoff::ProvenNullComparisonsV1, String> {
        use crate::mir::resolved_semantics::home_new_prefix::{
            CurrentScalarProducerV1 as Producer, NonNullScalarOperandV1 as Operand,
            SourceScalarKind as Kind,
        };
        let mut proven = crate::mir::finalized_root_handoff::ProvenNullComparisonsV1::default();
        let emitted = self.ledger.null_comparison_emissions.borrow().clone();
        let mut geometries = std::collections::BTreeMap::new();
        let mut finished_operations = None;
        for (site, original) in emitted {
            // A site with fixed evidence emitted twice differently is a
            // conflict, never a site outside the check.
            let original = original.ok_or_else(|| freeze("null-comparison/emission-conflict"))?;
            let evidence = self.ledger.null_comparison_evidence_v1(&site)
                .ok_or_else(|| freeze("null-comparison/evidence-missing"))?;
            let (symbol, compare) = self.ledger.with_finished_projection(site.owner(), |symbol, projection| {
                Ok((symbol.to_owned(), projection.required_binding(&original, || freeze("null-comparison/producer-removed"))?))
            })?;
            let function = module.functions.get(&symbol)
                .ok_or_else(|| freeze("null-comparison/function-missing"))?;
            let MirInstruction::NullCompare { dst, op, lhs, rhs } = compare.1 else {
                return Err(freeze("null-comparison/instruction-drift"));
            };
            if op != evidence.operator() {
                return Err(freeze("null-comparison/operator-drift"));
            }
            let (null, other) = if evidence.null_on_left() { (lhs, rhs) } else { (rhs, lhs) };
            let geometry = geometries
                .entry(symbol.clone())
                .or_insert_with(|| FunctionVerificationGeometry::new(function));
            let definition = |value| original_definition(geometry, value);
            if !matches!(definition(null),
                Some(MirInstruction::Const { value: crate::mir::ConstValue::Null, .. })) {
                return Err(freeze("null-comparison/null-operand"));
            }
            let computed = match evidence.other() {
                Operand::CurrentRead(read) if evidence.other().kind() == Kind::Integer => match read.producer() {
                    Producer::Initializer(frame)
                        if frame.source().nodes().first().is_some_and(|node| node.binary().is_some()) =>
                    {
                        Some((read, frame))
                    }
                    _ => None,
                },
                _ => None,
            };
            // The comparison itself must still be one exact finished
            // instruction of its block, on every branch below.
            let at = super::find_finished_producer(&symbol, &compare, function)?;
            let other_fits = match computed {
                Some((read, frame)) => {
                    let root = self.finished_initializer_root_v1(site.owner(), read, frame, geometry)?;
                    let reaches = computed_root_chain_at(geometry, other, at, &root.binding);
                    let scalar_fits = match &root.scalar {
                        None => true,
                        Some(scalar) => {
                            let finished = match &finished_operations {
                                Some(finished) => finished,
                                None => finished_operations.insert(self.finished_scalar_destinations_v1(module)?),
                            };
                            let value = root.binding.1.dst_value();
                            finished.iter().any(|(at, finished, original)| {
                                std::ptr::eq(*at, function)
                                    && Some(*finished) == value
                                    && Rc::ptr_eq(original, scalar)
                            })
                        }
                    };
                    reaches && scalar_fits
                }
                None => matches!(
                    (evidence.other().kind(), definition(other)),
                    (Kind::Integer, Some(MirInstruction::Const { value: crate::mir::ConstValue::Integer(_), .. }))
                        | (Kind::Bool, Some(MirInstruction::Const { value: crate::mir::ConstValue::Bool(_), .. }))
                ),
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

/// The finished root result of one Local initializer evaluation, with the
/// root operation's retained scalar source when it has one (Sub, Div, Mod).
struct FinishedInitializerRootV1 {
    binding: (crate::mir::BasicBlockId, MirInstruction),
    scalar: Option<Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1>>,
}

impl FinalizedRootSourceHandoffV1 {
    /// The read's own computed I64 initializer. The read's flow resolves to
    /// the initializer site, which is the plan's root and its initializer's
    /// own site; the frame belongs to that initializer's binding, which may
    /// differ from the read binding. The one original packet lends the root
    /// result, and the finished projection must keep that exact instruction.
    fn finished_initializer_root_v1(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        read: &crate::mir::resolved_semantics::home_new_prefix::CurrentScalarReadV1,
        frame: &Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedInitializerExpressionFrameV1>,
        geometry: &FunctionVerificationGeometry<'_>,
    ) -> Result<FinishedInitializerRootV1, String> {
        let reject = || freeze("null-comparison/non-null-operand");
        let source = frame.source();
        let root_site = source.nodes().first().map(|node| node.site());
        let initializer = source.root().initializer().ok_or_else(reject)?;
        if !frame.is_i64()
            || source.owner() != owner
            || read.binding().owner() != owner
            || frame.binding() != initializer.binding()
            || initializer.initializer_site() != root_site
            || read.origin_expression_v1() != root_site
        {
            return Err(reject());
        }
        let operation = frame.evaluation().operations().iter()
            .find(|operation| operation.node() == 0 && Rc::ptr_eq(operation.source(), source))
            .ok_or_else(reject)?;
        let operator = operation.integer_operator_v1().ok_or_else(reject)?;
        let original = CallValidationContextV1::Finalized(self).with_original_initializer_v1(frame, |packet| {
            let value = packet.value();
            let mut rows = packet.original.iter().filter(|(_, row)| row.dst_value() == Some(value));
            match (rows.next(), rows.next()) {
                (Some(row), None) => Ok(row.clone()),
                _ => Err(reject()),
            }
        })?;
        let binding = self
            .ledger
            .with_finished_projection(owner, |_, projection| {
                projection.relation_binding_with_geometry(geometry, &original)
            })?
            .ok_or_else(|| freeze("null-comparison/producer-removed"))?;
        if !matches!(&binding.1, MirInstruction::BinOp { op, .. } if *op == operator) {
            return Err(reject());
        }
        Ok(FinishedInitializerRootV1 {
            binding,
            scalar: operation.scalar_source_v1().cloned(),
        })
    }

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
/// function's canonical definition index.
fn original_definition<'f>(
    geometry: &FunctionVerificationGeometry<'f>,
    value: crate::mir::ValueId,
) -> Option<&'f MirInstruction> {
    let (origin, _) = crate::mir::value_origin::trace_value_origin(geometry, geometry.definitions(), value);
    geometry.definition(origin).map(|(_, _, row)| row)
}

/// The compared value reaches the expected root through plain Copies only:
/// every step is uniquely defined, precedes its use in the same block or
/// dominates it, and the chain ends at exactly the root instruction.
fn computed_root_chain_at(
    geometry: &FunctionVerificationGeometry<'_>,
    value: crate::mir::ValueId,
    (mut use_block, mut use_index): (crate::mir::BasicBlockId, usize),
    root: &(crate::mir::BasicBlockId, MirInstruction),
) -> bool {
    let (origin, path) = crate::mir::value_origin::trace_value_origin(geometry, geometry.definitions(), value);
    let mut seen = std::collections::BTreeSet::new();
    for (offset, value) in path.iter().copied().enumerate() {
        if geometry.ambiguous(value) || geometry.instruction_definition_count(value) != 1 || !seen.insert(value) {
            return false;
        }
        let Some((block, index, definition)) = geometry.definition(value) else {
            return false;
        };
        let ordered = if block == use_block {
            index < use_index
        } else {
            let tree = geometry.dominators();
            tree.is_reachable(block) && tree.is_reachable(use_block) && tree.dominates(block, use_block)
        };
        if !ordered {
            return false;
        }
        if offset + 1 == path.len() {
            return value == origin && (block, definition) == (root.0, &root.1);
        }
        match definition {
            MirInstruction::Copy { src, .. } if path.get(offset + 1) == Some(src) => {
                use_block = block;
                use_index = index;
            }
            _ => return false,
        }
    }
    false
}

/// Whether any instruction or terminator of the function reads `value`.
fn value_is_used(function: &MirFunction, value: crate::mir::ValueId) -> bool {
    function.blocks.values().flat_map(|block| block.all_instructions())
        .any(|instruction| instruction.used_values().contains(&value))
}

#[cfg(test)]
#[path = "finalized_null_comparisons_tests.rs"]
mod tests;
