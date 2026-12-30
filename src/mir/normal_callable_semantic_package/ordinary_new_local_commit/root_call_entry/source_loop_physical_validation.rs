//! Finished loop edges use the original port and carrier evidence.
use super::*;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::{self, FinishedBindings};
use crate::mir::resolved_semantics::home_new_prefix::{
    CurrentScalarProducerV1 as Producer, SourceLoopDynamicProducerV1 as DynamicProducer,
    SourceLoopValueProducerV1 as LoopProducer,
};

impl EmittedSourceLoopGraphV2 {
    pub(in crate::mir) fn validate_boundary_v2(&self, function: &MirFunction) -> Result<(), String> {
        use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
        let exact = |(block, terminal): &(BasicBlockId, MirInstruction)| {
            function.blocks.get(block).and_then(|body| body.terminator.as_ref()) == Some(terminal)
        };
        if !exact(&self.condition) || !function.blocks.contains_key(&self.body) {
            return Err(freeze("source-loop/condition-branch"));
        }
        let (has_false_edge, reaches_break) = self.product.source.normal_exit_ports_v1().map_err(freeze)?;
        let false_edges = self.edges.iter().filter(|edge| edge.source == Edge::ConditionFalse);
        let after = self.after_block();
        if after.is_some() != (has_false_edge || reaches_break)
            || false_edges.clone().count() != usize::from(has_false_edge)
        {
            return Err(freeze("source-loop/edge-census"));
        }
        match (&self.condition, false_edges.into_iter().next()) {
            ((_, MirInstruction::Branch { then_bb, else_bb, .. }), Some(false_edge))
                if *then_bb == self.body && *else_bb == false_edge.from
                    && false_edge.cleanup.is_none() => {}
            ((block, MirInstruction::Jump { target, .. }), None)
                if *block == self.header && *target == self.body => {}
            _ => return Err(freeze("source-loop/condition-branch")),
        }
        let mut backedges = self.edges.iter().filter(|edge| edge.source == Edge::Backedge);
        match (self.normal_end, backedges.next()) {
            (Some(end), Some(edge)) if edge.cleanup.as_ref().is_some_and(|cleanup| cleanup.from == end) => {}
            (None, None) => {}
            _ => return Err(freeze("source-loop/body-backedge")),
        }
        if backedges.next().is_some() {
            return Err(freeze("source-loop/backedge-census"));
        }
        for edge in &self.edges {
            if !edge.jumps.iter().all(exact)
                || edge.cleanup.as_ref().is_some_and(|cleanup| cleanup.continuation != edge.predecessor)
            {
                return Err(freeze("source-loop/actual-predecessor"));
            }
        }
        Ok(())
    }
}

impl SourceLoopPhysicalProofV2 {
    /// Lend only producers already required by this same completed proof.
    /// DCE liveness is not a second source/ownership decision.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn source_dependency_bindings_v2(
        &self, _ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<Vec<Binding>, String> {
        let mut output = Vec::new();
        // These exact join producers are consumed again by validate_v2 below,
        // including an After value with no later source read. Lend the same
        // requirements to finishing liveness instead of allowing DCE to remove
        // a producer while the independent proof still requires it.
        for (block, phis) in self.points.phis() {
            output.extend(phis.iter().map(|phi| (*block, phi.clone())));
        }
        for edge in &self.graph.edges {
            for value in &edge.values {
                let mut dependencies = value.dependencies.clone();
                value.localized.append_observed_bindings_v1(&mut dependencies);
                for dependency in dependencies {
                    let mut current = dependency;
                    for relation in std::iter::once(&value.localized).chain(&value.joins) {
                        if let Some(resolved) =
                            relation.resolve_observed_binding_v1(&current, true)?
                        {
                            current = resolved;
                        }
                    }
                    output.push(current);
                }
            }
        }
        for relation in self.graph.edges.iter().filter_map(|edge| edge.cleanup.as_ref())
            .flat_map(|cleanup| cleanup.operations.iter())
            .flat_map(|operation| operation.operands.iter())
        {
            let mut dependencies = Vec::new();
            relation.append_observed_bindings_v1(&mut dependencies);
            for dependency in dependencies {
                output.push(
                    relation
                        .resolve_observed_binding_v1(&dependency, true)?
                        .unwrap_or(dependency),
                );
            }
        }
        Ok(output)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_v2(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        observed: &[Binding],
        coordinates: Option<&FinishedBindings>,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        context.require_source_loop_parent_v2(&self.graph.product, true)?;
        let expected = match coordinates {
            Some(projection) => projection.bindings(&self.direct_writes)?,
            None => self.direct_writes.clone(),
        };
        if observed != expected {
            return Err(freeze("source-loop/aggregate-correspondence"));
        }
        if finishing.is_none() {
            self.graph.validate_boundary_v2(function)?;
            for row in &self.direct_writes {
                if !physical_boundary::check_binding(function, None, row.0, &row.1)? {
                    return Err(freeze("source-loop/original-write"));
                }
            }
        }
        if let (true, Some(projection)) = (context.is_finalized(), finishing) {
            for row in &self.direct_writes {
                match &row.1 {
                    MirInstruction::Jump { edge_args, .. }
                        if crate::mir::EdgeArgs::absent_or_empty_carriers(edge_args) =>
                    {
                        projection.structural_jump_binding(function, row, true)?;
                    }
                    MirInstruction::KeepAlive { .. } => {
                        projection.validate_metadata_correspondence_v2(function, row, true)?;
                    }
                    _ if row.1.dst_value().is_some() => {
                        projection.relation_binding(function, row)?;
                    }
                    _ => {
                        projection.required_effect_binding(function, row)?;
                    }
                }
            }
        }
        let mut phi_rows = Vec::new();
        let mut blocks = Vec::new();
        for (id, phis) in self.points.phis() {
            if phis.is_empty() {
                let actual = if let Some(projection) = finishing {
                    projection.destination(*id).ok_or_else(|| freeze("source-loop/phi-removed"))?
                } else { *id };
                blocks.push(actual);
            }

            for phi in phis.iter() {
                let row = match finishing {
                    Some(projection) => projection
                        .relation_binding(function, &(*id, phi.clone()))?
                        .ok_or_else(|| freeze("source-loop/phi-removed"))?,
                    None => (*id, phi.clone()),
                };
                let MirInstruction::Phi { dst, inputs, .. } = row.1 else {
                    return Err(freeze("source-loop/phi-kind"));
                };
                phi_rows.push((row.0, dst, inputs));
            }
        }
        crate::mir::builder::capture_exact_loop_phis_v2(function, &blocks, &phi_rows)?;
        for edge in &self.graph.edges {
            if let Some(cleanup) = &edge.cleanup {
                cleanup
                    .plan
                    .validate_emitted_v2(cleanup, context, function, finishing)?;
            }
            let jump = (
                edge.predecessor,
                MirInstruction::Jump {
                    target: edge.target,
                    edge_args: None,
                },
            );
            if let Some(projection) = finishing {
                projection.structural_jump_binding(function, &jump, context.is_finalized())?;
            }
            let original = self
                .graph
                .product
                .source
                .incoming
                .as_ref()
                .map_err(|_| freeze("source-loop/source-incoming"))?;
            for value in &edge.values {
                let source = original
                    .iter()
                    .find(|row| row.basis.binding() == value.binding)
                    .and_then(|row| {
                        row.header_incoming()
                            .iter()
                            .chain(row.after_incoming().iter())
                            .find(|row| row.edge == edge.source)
                    })
                    .ok_or_else(|| freeze("source-loop/source-carrier"))?;
                if value.original_value != source.value
                    || value.localized.values().0 != value.observation.binding_value().1
                {
                    return Err(freeze("source-loop/incoming-observation"));
                }
                value.localized.require_completed_v1()?;
                context
                    .ledger()
                    .verify_relation_geometry_v1(&value.localized, function, finishing)?;
                for dependency in &value.dependencies {
                    let mut resolved = match &source.producer {
                        LoopProducer::Scalar(producer @ (Producer::LoopHeader(_) | Producer::LoopAfter { .. })) =>
                            value.observation.loan_scalar_join_v1(producer)?.relation()
                                .resolve_observed_binding_v1(dependency, true)?.unwrap_or_else(|| dependency.clone()),
                        LoopProducer::Text(producer @ (crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1::Header(_)
                            | crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1::After { .. })) =>
                            value.observation.loan_text_join_v1(producer)?.relation()
                                .resolve_observed_binding_v1(dependency, true)?.unwrap_or_else(|| dependency.clone()),
                        LoopProducer::Dynamic(producer @ (DynamicProducer::Header(_)
                            | DynamicProducer::After { .. } | DynamicProducer::BranchNormal(_))) =>
                            value.observation.loan_dynamic_join_v1(producer)?.relation()
                                .resolve_observed_binding_v1(dependency, true)?.unwrap_or_else(|| dependency.clone()),
                        _ => dependency.clone(),
                    };
                    if resolved == *dependency {
                        for join in &value.joins {
                            if let Some(row) = join.resolve_observed_binding_v1(dependency, true)? {
                                resolved = row;
                                break;
                            }
                        }
                    }
                    match finishing {
                        Some(projection) => {
                            projection.relation_binding(function, &resolved)?;
                        }
                        None if !physical_boundary::check_binding(
                            function,
                            None,
                            resolved.0,
                            &resolved.1,
                        )? =>
                        {
                            return Err(freeze("source-loop/source-dependency"));
                        }
                        None => {}
                    }
                }
            }
        }
        Ok(())
    }
}

impl EmittedSourceLoopProjectionV2 {
    pub(in crate::mir) fn visit_i64_origins_v1(
        &self,
        visit: &mut crate::mir::normal_callable_semantic_package::I64OriginVisitorV1<'_>,
    ) -> Result<(), String> {
        for child in self.children.borrow().iter() {
            child.visit_i64_origins_v1(visit)?;
        }
        self.completion.get().ok_or_else(|| freeze("source-loop/physical-closure-pending"))?;
        Ok(())
    }
}
