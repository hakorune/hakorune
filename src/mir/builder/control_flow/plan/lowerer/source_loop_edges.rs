//! Original source edges to checked Phi payloads, without Loop completion.
//! Only this graph verifier constructs the session's patch input capability.
use super::source_loop_driver::EmittedSourceLoopGraphV2;
use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use crate::mir::builder::{BindingValueObservationV2, MirBuilder};
use crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2 as Product;
use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
use crate::mir::resolved_semantics::{home_new_prefix::SourceLoopPortKindV1 as Port, BindingRefV1};
use crate::mir::{BasicBlockId, MirInstruction, ValueId};
use std::{collections::{BTreeMap, BTreeSet}, rc::Rc};

#[derive(Debug)]
pub(in crate::mir::builder) struct VerifiedSourceLoopEdgesV2 {
    product: Rc<Product>,
    entry_block: BasicBlockId,
    header: BasicBlockId,
    after: Option<BasicBlockId>,
    entries: BTreeMap<BindingRefV1, BindingValueObservationV2>,
    inputs: BTreeMap<(BasicBlockId, ValueId), Vec<(BasicBlockId, ValueId)>>,
    bridges: super::LoopPhiInputRowsV2,
}
impl VerifiedSourceLoopEdgesV2 {
    pub(in crate::mir::builder) fn entry_block(&self) -> BasicBlockId {
        self.entry_block
    }
    pub(in crate::mir::builder) fn product(&self) -> &Rc<Product> {
        &self.product
    }
    pub(in crate::mir::builder) fn scope(&self) -> (BasicBlockId, Option<BasicBlockId>) {
        (self.header, self.after)
    }
    pub(in crate::mir::builder) fn entry(
        &self,
        binding: BindingRefV1,
    ) -> Option<&BindingValueObservationV2> {
        self.entries.get(&binding)
    }
    pub(in crate::mir::builder) fn into_phi_inputs(
        mut self, destinations: Vec<(BasicBlockId, ValueId)>,
    ) -> Result<super::LoopPhiInputRowsV2, String> {
        let mut rows = Vec::with_capacity(destinations.len() + self.bridges.len());
        for (block, dst) in destinations {
            let mut incoming = self.inputs.remove(&(block, dst))
                .ok_or_else(|| reject("checked-destination"))?;
            incoming.sort_unstable_by_key(|(predecessor, _)| *predecessor);
            rows.push((block, dst, incoming));
        }
        if !self.inputs.is_empty() {
            return Err(reject("checked-destination-census"));
        }
        rows.append(&mut self.bridges);
        Ok(rows)
    }
}
impl EmittedSourceLoopGraphV2 {
    pub(super) fn verify_source_edges_v2(
        &self,
        builder: &MirBuilder,
        state: &CallableSemanticLoweringState,
        phis: &crate::mir::builder::normal_callable_loop_source_facts::SourceLoopPhiSessionV1,
    ) -> Result<VerifiedSourceLoopEdgesV2, String> {
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| reject("function"))?;
        let claims = state
            .ordinary_new_claim_ledger()
            .ok_or_else(|| reject("claims"))?;
        let context =
            crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
        let source = &self.product.source.source;
        let checked_product = claims.retained_source_loop_product_v2(source.owner(), source.site())?
            .ok_or_else(|| reject("original-product"))?;
        if !Rc::ptr_eq(checked_product, &self.product) {
            return Err(reject("original-product"));
        }
        if let Some(basis) = self.product.source.headers.values().next() {
            let (_, original) = context.source_loop_header_point_v2(basis)?;
            if !Rc::ptr_eq(&original, &self.product) {
                return Err(reject("original-product"));
            }
        }
        let after = self.after_block();
        if state.owner() != self.product.source.source.owner() || after == Some(self.header) {
            return Err(reject("source-scope"));
        }
        let original = self.product.source.incoming_rows().map_err(reject)?;
        let (condition_false, reaches_break) = self.product.source.normal_exit_ports_v1().map_err(reject)?;
        if after.is_some() != (condition_false || reaches_break) {
            return Err(reject("source-edge-census"));
        }
        let census = std::iter::once(Edge::LoopEntry)
            .chain(condition_false.then_some(Edge::ConditionFalse))
            .chain(self.product.source.ports.iter().map(|port| port.kind.edge_v1()))
            .collect::<Vec<_>>();
        if self.edges.len() != census.len()
            || census.iter().enumerate().any(|(index, edge)| {
                census[..index].contains(edge)
                    || self.edges.iter().filter(|row| &row.source == edge).count() != 1
            })
        {
            return Err(reject("source-edge-census"));
        }
        let mut bridges = Vec::new();
        let mut physical_edges = BTreeSet::new();
        for edge in &self.edges {
            let order = if edge.source == Edge::LoopEntry { self.product.source.split_static_entries.as_slice() } else { &[] };
            let mut predecessor = edge.from;
            for binding in order {
                let value = edge.values.iter().find(|row| row.binding == *binding).ok_or_else(|| reject("entry-text-binding"))?;
                let (block, phi) = value.entry_phi.as_ref().ok_or_else(|| reject("entry-text-phi"))?;
                let MirInstruction::Phi { dst, inputs, .. } = phi else {
                    return Err(reject("entry-text-phi"));
                };
                let incoming = (predecessor, value.localized.values().1);
                if inputs.as_slice() != [incoming]
                    || function.blocks.get(block).is_none_or(|body| body.instructions.as_slice() != std::slice::from_ref(phi))
                    || function.blocks.get(&predecessor).and_then(|body| body.terminator.as_ref())
                        != Some(&MirInstruction::Jump { target: *block, edge_args: None })
                {
                    return Err(reject("entry-text-chain"));
                }
                bridges.push((*block, *dst, vec![incoming]));
                predecessor = *block;
            }
            if predecessor != edge.predecessor || edge.values.iter().filter(|value| value.entry_phi.is_some()).count() != order.len() {
                return Err(reject("entry-text-census"));
            }
            let header = matches!(
                edge.source,
                Edge::LoopEntry | Edge::Backedge | Edge::Continue(_)
            );
            if Some(edge.target) != if header { Some(self.header) } else { after }
                || function
                    .blocks
                    .get(&edge.predecessor)
                    .and_then(|block| block.terminator.as_ref())
                    != Some(&MirInstruction::Jump {
                        target: edge.target,
                        edge_args: None,
                    })
                || edge.values.len() != original.len()
                || !physical_edges.insert((edge.target, edge.predecessor))
            {
                return Err(reject("actual-edge"));
            }
            match (&edge.source, &edge.cleanup) {
                (Edge::LoopEntry | Edge::ConditionFalse, None) => {}
                (Edge::Break(site) | Edge::Continue(site), Some(cleanup)) => {
                    let source = self
                        .product
                        .source
                        .ports
                        .get(cleanup.plan.port())
                        .ok_or_else(|| reject("cleanup-port"))?;
                    let same = match (&edge.source, &source.kind) {
                        (Edge::Break(_), Port::Break(original))
                        | (Edge::Continue(_), Port::Continue(original)) => original == site,
                        _ => false,
                    };
                    if !same
                        || !Rc::ptr_eq(cleanup.plan.product(), &self.product)
                        || cleanup.continuation != edge.predecessor
                    {
                        return Err(reject("cleanup-source"));
                    }
                }
                (Edge::Backedge, Some(cleanup))
                    if Rc::ptr_eq(cleanup.plan.product(), &self.product)
                        && cleanup.continuation == edge.predecessor
                        && self
                            .product
                            .source
                            .ports
                            .get(cleanup.plan.port())
                            .is_some_and(|port| matches!(port.kind, Port::Backedge)) => {}
                _ => return Err(reject("cleanup-role")),
            }
        }
        phis.verify_ownership_constants_v2(function)?;
        let mut inputs = BTreeMap::<_, Vec<_>>::new();
        let mut entries = BTreeMap::new();
        let shared = builder.function_state.canonical_control.clone();
        for source in original.iter() {
            let binding = source.basis.binding();
            if after.is_none() && !source.after_incoming().is_empty() {
                return Err(reject("source-after-census"));
            }
            for (block, source_rows) in std::iter::once((self.header, source.header_incoming()))
                .chain(after.map(|block| (block, source.after_incoming())))
            {
                let mut predecessors = std::collections::BTreeSet::new();
                for expected in source_rows {
                    let mut edges = self
                        .edges
                        .iter()
                        .filter(|edge| edge.source == expected.edge && edge.target == block);
                    let edge = edges.next().ok_or_else(|| reject("incoming-edge"))?;
                    if edges.next().is_some() {
                        return Err(reject("incoming-edge-duplicate"));
                    }
                    let mut values = edge.values.iter().filter(|row| row.binding == binding);
                    let value = values.next().ok_or_else(|| reject("incoming-binding"))?;
                    if values.next().is_some() {
                        return Err(reject("incoming-binding-duplicate"));
                    }
                    if value.original_value != expected.value {
                        return Err(reject("incoming-binding"));
                    }
                    crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::validate_loop_binding_v2(
                        binding, &expected.producer, &value.observation, context, function)?;
                    value.localized.verify(function)?;
                    if value.localized.values().0 != value.observation.binding_value().1 {
                        return Err(reject("localized-origin"));
                    }
                    if matches!(edge.source, Edge::LoopEntry)
                        && entries.insert(binding, value.observation.clone()).is_some()
                    {
                        return Err(reject("entry-duplicate"));
                    }
                    if !predecessors.insert(edge.predecessor) {
                        return Err(reject("predecessor-census"));
                    }
                    shared.borrow_mut().define(
                        binding,
                        edge.predecessor,
                        value.edge_value(),
                    )?;
                    let (dst, ownership) = phis.checked_phi_edge_v2(
                        binding, block, edge.predecessor, &edge.source, &expected.producer, &value.observation,
                    )?;
                    inputs.entry((block, dst)).or_default().push((edge.predecessor, value.edge_value()));
                    if let Some((dst, flag)) = ownership {
                        inputs.entry((block, dst)).or_default().push((edge.predecessor, flag));
                    }
                }
                if predecessors.is_empty() {
                    return Err(reject("predecessor-census"));
                }
            }
        }
        let entry_block = self
            .edges
            .iter()
            .find(|edge| matches!(edge.source, Edge::LoopEntry))
            .ok_or_else(|| reject("incoming-edge"))?
            .from;
        Ok(VerifiedSourceLoopEdgesV2 {
            product: Rc::clone(&self.product),
            entry_block,
            header: self.header,
            after,
            entries,
            inputs,
            bridges,
        })
    }
}
fn reject(reason: &str) -> String {
    format!("[freeze:contract][source-loop/phi-inputs/{reason}]")
}
