//! The resolved loop loans its original condition, carriers and ports.
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::{
    home_new_prefix::{
        CheckedExpressionEvaluationV1 as Evaluation, CheckedExpressionReferenceV1 as Reference,
        CurrentScalarProducerV1 as Producer, SourceLoopScanSummaryV1 as Summary,
        SourceLoopTextProducerV1 as TextProducer, SourceLoopValueProducerV1 as SourceProducer,
    },
    BindingRefV1,
};
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Value,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};
use std::rc::Rc;

pub(crate) struct VerifiedSourceLoopProductV2 {
    pub(crate) source: Summary,
}

impl std::fmt::Debug for VerifiedSourceLoopProductV2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifiedSourceLoopProductV2")
            .field("site", self.source.source.site())
            .finish_non_exhaustive()
    }
}

impl PartialEq for VerifiedSourceLoopProductV2 {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
impl Eq for VerifiedSourceLoopProductV2 {}

impl VerifiedSourceLoopProductV2 {
    pub(crate) fn direct_scalar_branch_sources_v2<'a>(
        &self,
        returns: impl IntoIterator<
            Item = &'a crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1,
        >,
    ) -> Result<
        Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>>,
        String,
    > {
        use crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1;
        let reads = returns.into_iter().filter_map(|relation| match relation {
            TerminalRelationV1::Scalar(row) if self.owns_branch_site(row.return_site()) => {
                row.original_read_v1().map(|read| read.producer())
            }
            _ => None,
        });
        let mut sources = demanded_branch_joins_from_reads_v2(&self.source, reads)?;
        sources.retain(|source| self.owns_branch_site(source.site()));
        Ok(sources)
    }

    fn owns_branch_site(&self, site: &crate::mir::resolved_semantics::SourceStmtSiteV1) -> bool {
        crate::mir::resolved_semantics::SourcePathSegmentV1::nearest_enclosing_loop(
            site.node().segments(),
        ) == Some(self.source.source.site().node().segments())
    }

    pub(crate) fn direct_text_branch_sources_v2(
        &self,
    ) -> Result<
        Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>>,
        String,
    > {
        let mut sources = demanded_text_branch_joins_v2(&self.source)?;
        sources.retain(|source| self.owns_branch_site(source.site()));
        Ok(sources)
    }

    pub(crate) fn contains_source_node_v2(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        node: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> bool {
        owner == self.source.source.owner()
            && crate::mir::resolved_semantics::SourcePathSegmentV1::is_within_loop(
                node.segments(),
                self.source.source.site().node().segments(),
            )
    }
}
fn demanded_branch_joins_from_reads_v2<'a>(
    source: &Summary,
    reads: impl IntoIterator<Item = &'a Producer>,
) -> Result<
    Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>>,
    String,
> {
    fn visit(
        producer: &Producer,
        output: &mut Vec<
            Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>,
        >,
    ) {
        if let Producer::BranchNormal(join) = producer {
            if output.iter().any(|old| old == join) {
                return;
            }
            output.push(Rc::clone(join));
            for (_, _, producer) in join.incoming() {
                visit(producer, output);
            }
        }
    }
    let mut output = Vec::new();
    for evaluation in std::iter::once(source.condition.evaluation()).chain(
        source
            .body_expressions
            .iter()
            .filter_map(|plan| plan.evaluation()),
    ) {
        for (&node, reference) in evaluation.references() {
            if let Reference::Scalar(read) = reference {
                if let Some(original) = read.original_read() {
                    if let Producer::BranchNormal(join) = original.producer() {
                        if join.binding() != reference.binding()
                            || evaluation.class(node) != Some(Leaf::Value(Value::I64))
                        {
                            return Err(reject("scalar-obligation"));
                        }
                    }
                    visit(original.producer(), &mut output);
                }
            }
        }
    }
    for read in reads {
        visit(read, &mut output);
    }
    for carrier in source.incoming_rows().map_err(reject)? {
        for incoming in carrier
            .header_incoming()
            .iter()
            .chain(carrier.after_incoming().iter())
        {
            if matches!(incoming.edge,
                crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1::LoopEntry
                    | crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1::ConditionFalse) {
                continue;
            }
            if let SourceProducer::Scalar(producer) = &incoming.producer {
                visit(producer, &mut output);
            }
        }
    }
    Ok(output)
}

/// Borrow the exact Text branch joins demanded by original local Text reads
/// and carrier incoming edges. A Text Phi is never inferred from MIR types.
pub(super) fn demanded_text_branch_joins_v2(
    source: &Summary,
) -> Result<
    Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>>,
    String,
> {
    fn visit(
        producer: &TextProducer,
        output: &mut Vec<
            Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>,
        >,
    ) {
        if let TextProducer::BranchNormal(join) = producer {
            if output.iter().any(|old| old == join) {
                return;
            }
            output.push(Rc::clone(join));
            for (_, _, producer) in join.incoming() {
                visit(producer, output);
            }
        }
    }
    let mut output = Vec::new();
    for evaluation in std::iter::once(source.condition.evaluation()).chain(
        source
            .body_expressions
            .iter()
            .filter_map(|plan| plan.evaluation()),
    ) {
        for (&node, reference) in evaluation.references() {
            if let Reference::LoopText(read) = reference {
                if let TextProducer::BranchNormal(join) = read.producer() {
                    if join.binding() != reference.binding()
                        || evaluation.class(node) != Some(Leaf::Value(Value::String))
                    {
                        return Err(reject("text-branch-obligation"));
                    }
                }
                visit(read.producer(), &mut output);
            }
        }
    }
    for carrier in source.incoming_rows().map_err(reject)? {
        for incoming in carrier
            .header_incoming()
            .iter()
            .chain(carrier.after_incoming().iter())
        {
            if matches!(incoming.edge,
                crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1::LoopEntry
                    | crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1::ConditionFalse) {
                continue;
            }
            if let SourceProducer::Text(producer) = &incoming.producer {
                visit(producer, &mut output);
            }
        }
    }
    Ok(output)
}

impl Summary {
    pub(crate) fn port_dynamic_carrier_fault_producers_v2(
        &self,
        port: usize,
    ) -> Result<
        Vec<(
            BindingRefV1,
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1,
        )>,
        String,
    > {
        use crate::mir::resolved_semantics::home_new_prefix::{
            SourceLoopDynamicProducerV1 as Dynamic, SourceLoopValueProducerV1 as Producer,
        };
        let port = self
            .ports
            .get(port)
            .ok_or_else(|| reject("execution-normal-port"))?;
        if port.normal_ends().is_empty() {
            return Ok(Vec::new());
        }
        let edge = port.kind.edge_v1();
        let incoming = self.incoming_rows().map_err(reject)?;
        incoming
            .iter()
            .filter(|carrier| self.rebinds_dynamic_carrier_v2(carrier.basis.binding()))
            .map(|carrier| {
                let mut rows = carrier.incoming_at_v1(&edge);
                let row = rows
                    .next()
                    .ok_or_else(|| reject("execution-carrier-edge-missing"))?;
                if rows.next().is_some() {
                    return Err(reject("execution-carrier-edge-duplicate"));
                }
                // An unchanged source alias still denotes the current Header
                // on this physical edge, as in the original port verifier.
                let producer = if row.producer == *carrier.basis.entry_producer() {
                    Producer::Dynamic(Dynamic::Header(Rc::clone(&carrier.basis)))
                } else {
                    row.producer.clone()
                };
                Ok((carrier.basis.binding(), producer))
            })
            .collect()
    }
}

pub(super) fn reject(reason: &str) -> String {
    format!("[freeze:contract][source-loop/v2/{reason}]")
}
pub(crate) fn produce_source_loop_product_v2(
    input: ResolvedOwnerLoweringInputV1<'_>,
    pending: crate::mir::resolved_semantics::home_new_prefix::PendingSourceLoopScanV1,
) -> Result<VerifiedSourceLoopProductV2, String> {
    let source = pending.seal().map_err(|reason| reject(reason.label()))?;
    source
        .validate_original_loop_v2(input)
        .map_err(|reason| reject(reason.label()))?;
    Ok(VerifiedSourceLoopProductV2 { source })
}
