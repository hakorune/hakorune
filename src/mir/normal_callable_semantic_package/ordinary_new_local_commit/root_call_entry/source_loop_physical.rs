//! Whole source Loop evidence moves into its existing parent and role ledger.
//! A prepared completion owns the SAME Phi transaction, not a parallel seal.
use super::*;
use crate::mir::builder::{
    CompletedSourceLoopPhiPointsV2, EmittedSourceLoopGraphV2, MirBuilder,
    PreparedSourceLoopPhiCompletionV2, VerifiedLoopCondAfterPhysicalRoleV1,
};
use std::{cell::RefMut, collections::BTreeMap};
type Binding = (BasicBlockId, MirInstruction);
type Roles = BTreeMap<
    (
        FunctionOwnerIdV1,
        crate::mir::resolved_semantics::SourceStmtSiteV1,
    ),
    Rc<VerifiedLoopCondAfterPhysicalRoleV1>,
>;

#[derive(Debug)]
pub(in crate::mir) struct SourceLoopPhysicalProofV2 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) graph: EmittedSourceLoopGraphV2,
    points: CompletedSourceLoopPhiPointsV2,
    direct_writes: Vec<Binding>,
}
impl SourceLoopPhysicalProofV2 {
    pub(in crate::mir) fn product(&self) -> &Rc<Product> {
        &self.graph.product
    }
    pub(in crate::mir) fn header(&self) -> BasicBlockId {
        self.graph.header
    }
    pub(in crate::mir) fn result_binding(&self) -> Option<&(BasicBlockId, MirInstruction)> {
        self.graph.after.as_ref().map(|after| after.result.original())
    }
    pub(in crate::mir) fn after(&self) -> Option<BasicBlockId> {
        self.graph.after_block()
    }
    pub(in crate::mir) fn points(&self) -> &CompletedSourceLoopPhiPointsV2 {
        &self.points
    }
    pub(in crate::mir) fn source_feedback_edges_v2(
        &self,
    ) -> Result<impl Iterator<Item = (BasicBlockId, BasicBlockId)> + '_, String> {
        use crate::mir::resolved_semantics::{
            SourcePathSegmentV1, home_new_prefix::SourceLoopPortKindV1 as Port,
            source_value_flow::SourceValueEdgeV1 as Edge,
        };
        let source = &self.product().source;
        let mut seen = std::collections::BTreeSet::new();
        let edges = self.graph.edges.iter().filter(|edge| {
            matches!(edge.source, Edge::Backedge | Edge::Continue(_))
        });
        for edge in edges.clone() {
            let cleanup = edge.cleanup.as_ref().ok_or_else(|| freeze("source-loop/feedback-source"))?;
            let port = cleanup.plan.port();
            let original = source.ports.get(port).ok_or_else(|| freeze("source-loop/feedback-source"))?;
            let nearest = match &original.kind {
                Port::Continue(site) => SourcePathSegmentV1::nearest_enclosing_loop(site.node().segments())
                    == Some(source.source.site().node().segments()),
                Port::Backedge => true,
                Port::Break(_) => false,
            };
            if !nearest || original.kind.edge_v1() != edge.source
                || !Rc::ptr_eq(cleanup.plan.product(), self.product())
                || cleanup.continuation != edge.predecessor || !seen.insert(port)
            {
                return Err(freeze("source-loop/feedback-source"));
            }
        }
        if seen.len() != source.ports.iter().filter(|port| {
            matches!(port.kind, Port::Backedge | Port::Continue(_))
        }).count() {
            return Err(freeze("source-loop/feedback-census"));
        }
        Ok(edges.map(|edge| (edge.predecessor, edge.target)))
    }
    pub(in crate::mir) fn bindings(&self) -> &[Binding] {
        &self.direct_writes
    }
    /// Only the completed source Text carriers lend these incoming aliases.
    /// The same indexed PHIs and writer relations retain their source identity.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn visit_text_edges_v2(
        &self, ledger: &OrdinaryNewClaimLedgerV1,
        mut visit: impl FnMut(ValueId, &Binding, BasicBlockId, ValueId, &[Binding], &[Binding]) -> Result<(), String>,
    ) -> Result<(), String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
        let incoming = self.product().source.incoming_rows().map_err(freeze)?;
        for source in incoming.iter().filter(|row| matches!(row.basis.entry_producer(), Producer::Text(_))) {
            let binding = source.basis.binding();
            let header = self.points.text_phi_v2(binding, self.header())?;
            let slot = header.1.dst_value().ok_or_else(|| freeze("source-loop/phi-kind"))?;
            if self.after().is_none() && !source.after_incoming().is_empty() {
                return Err(freeze("source-loop/aggregate-correspondence"));
            }
            for (target, rows) in std::iter::once((self.header(), source.header_incoming()))
                .chain(self.after().map(|block| (block, source.after_incoming())))
            {
                let phi = self.points.text_phi_v2(binding, target)?;
                for expected in rows {
                    let mut edges = self.graph.edges.iter().filter(|edge| edge.source == expected.edge && edge.target == target);
                    let edge = edges.next().ok_or_else(|| freeze("source-loop/aggregate-correspondence"))?;
                    if edges.next().is_some() { return Err(freeze("source-loop/aggregate-correspondence")); }
                    let mut values = edge.values.iter().filter(|row| row.binding == binding);
                    let value = values.next().ok_or_else(|| freeze("source-loop/aggregate-correspondence"))?;
                    if values.next().is_some() { return Err(freeze("source-loop/aggregate-correspondence")); }
                    let payload = value.edge_value();
                    if !matches!(&phi.1, MirInstruction::Phi { inputs, .. }
                        if inputs.iter().filter(|(pred, incoming)| *pred == edge.predecessor && *incoming == payload).count() == 1) {
                        return Err(freeze("source-loop/phi-kind"));
                    }
                    let mut originals = value.dependencies.clone();
                    value.localized.append_observed_bindings_v1(&mut originals);
                    let mut completed = Vec::new();
                    for original in originals {
                        let original = value.localized
                            .resolve_observed_binding_v1(&original, true)?
                            .unwrap_or(original);
                        if !completed.contains(&original) { completed.push(original); }
                    }
                    if let Some(entry @ (_, MirInstruction::Phi { inputs, .. })) = &value.entry_phi {
                        let (predecessor, input) = inputs.first().ok_or_else(|| freeze("source-loop/entry-text-phi"))?;
                        visit(slot, entry, *predecessor, *input, &completed, &[])?;
                    }
                    let normal_ends = edge.cleanup.as_ref().map_or(&[][..], |cleanup| cleanup.normal_origins.as_slice());
                    visit(slot, phi, edge.predecessor, payload, &completed, normal_ends)?;
                }
            }
        }
        // A Text branch join inside the Loop body carries the same slot: its
        // inputs are the arms' exit values of the carrier it merges.
        let source = &self.product().source.source;
        ledger.with_loop_text_sources_v1(source.owner(), source.site(), |sources| {
            for source in sources {
                let point = ledger.branch_emissions.text_observation(source)?;
                let slot = self.points.text_phi_v2(source.binding(), self.header())?.1.dst_value()
                    .ok_or_else(|| freeze("source-loop/phi-kind"))?;
                let phi = point.relation().identity_phi_binding_v1()?;
                let MirInstruction::Phi { inputs, .. } = &phi.1 else { return Err(freeze("source-loop/phi-kind")); };
                for (predecessor, incoming) in inputs {
                    visit(slot, phi, *predecessor, *incoming, &[], &[])?;
                }
            }
            Ok(())
        })
    }
}

pub(in crate::mir) struct PreparedSourceLoopPhysicalCompletionV2<'phi, 'ledger> {
    parent: Rc<EmittedSourceLoopProjectionV2>,
    roles: RefMut<'ledger, Roles>,
    marker: PreparedSourceLoopPhiCompletionV2<'phi>,
    graph: EmittedSourceLoopGraphV2,
    direct_writes: Vec<Binding>,
}
impl PreparedSourceLoopPhysicalCompletionV2<'_, '_> {
    pub(in crate::mir) fn commit(
        mut self,
        builder: &mut MirBuilder,
    ) -> Result<Rc<VerifiedLoopCondAfterPhysicalRoleV1>, String> {
        // All source/frame/cleanup/census and both slot checks precede this
        // consuming commit. PhiTxn rechecks its actual rows before moving points.
        let points = self.marker.commit(builder)?;
        self.parent.require_header_values_v2(&points)?;
        let proof = Rc::new(SourceLoopPhysicalProofV2 {
            graph: self.graph,
            points,
            direct_writes: self.direct_writes,
        });
        let role = Rc::new(VerifiedLoopCondAfterPhysicalRoleV1::from_source_v2(proof));
        let key = (role.owner(), role.site().clone());
        let previous = self.roles.insert(key, Rc::clone(&role));
        assert!(previous.is_none(), "exclusive source Loop role preparation");
        self.parent
            .completion
            .set(Rc::clone(&role))
            .expect("exclusive source Loop parent preparation");
        Ok(role)
    }
}
impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn prepare_source_loop_physical_v2<'phi>(
        &self,
        graph: EmittedSourceLoopGraphV2,
        marker: PreparedSourceLoopPhiCompletionV2<'phi>,
        function: &MirFunction,
    ) -> Result<PreparedSourceLoopPhysicalCompletionV2<'phi, '_>, String> {
        marker.require_source_v2(&graph.product, graph.header, graph.after_block())?;
        let owner = graph.product.source.source.owner();
        let parent = CallValidationContextV1::Lowering(self).with_local_call_group_tree_v2(
            owner,
            |groups| {
                let mut found = groups
                    .iter()
                    .filter_map(|group| group.source_loop_rc())
                    .filter(|packet| Rc::ptr_eq(packet.product(), &graph.product));
                let parent = found
                    .next()
                    .cloned()
                    .ok_or_else(|| freeze("source-loop/parent-missing"))?;
                if found.next().is_some() || parent.completion.get().is_some() {
                    return Err(freeze("source-loop/parent-duplicate"));
                }
                Ok(parent)
            },
        )?;
        let context = CallValidationContextV1::Lowering(self);
        graph.validate_boundary_v2(function)?;
        parent.validate_children_v2(context, function, None, true)?;
        for edge in &graph.edges {
            if let Some(cleanup) = &edge.cleanup {
                cleanup
                    .plan
                    .validate_emitted_v2(cleanup, context, function, None)?;
            }
        }
        let direct_writes = direct_writes_v2(&graph, marker.phis());
        let roles = self.loop_cond_after_roles.borrow_mut();
        let site = graph.product.source.source.site().clone();
        if self.completion_for_owner(owner).is_none() || roles.contains_key(&(owner, site)) {
            return Err(freeze("source-loop/role-duplicate-or-owner"));
        }
        Ok(PreparedSourceLoopPhysicalCompletionV2 {
            parent,
            roles,
            marker,
            graph,
            direct_writes,
        })
    }
}

#[path = "source_loop_physical_validation.rs"]
mod validation;
fn direct_writes_v2(
    graph: &EmittedSourceLoopGraphV2, phis: &BTreeMap<BasicBlockId, Box<[MirInstruction]>>,
) -> Vec<Binding> {
    let mut writes = graph.carrier_constants.clone();
    writes.extend(phis.iter().flat_map(|(block, rows)| rows.iter().map(|row| (*block, row.clone()))));
    writes.push(graph.condition.clone());
    if let Some(after) = &graph.after {
        writes.push(after.result.original().clone());
    }
    for edge in &graph.edges {
        writes.extend(edge.jumps.iter().cloned());
        if let Some(cleanup) = &edge.cleanup {
            writes.extend(cleanup.bindings.iter()
                .filter(|(_, row)| !matches!(row, MirInstruction::FaultFrameEnter { .. })).cloned());
        }
        for value in &edge.values {
            if value.localized.values().0 != value.localized.values().1 {
                value.localized.append_materialization_chain_v1(&mut writes);
            }
            writes.extend(value.entry_phi.iter().cloned());
        }
    }
    writes
}
