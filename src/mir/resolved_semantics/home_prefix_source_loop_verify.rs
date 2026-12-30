//! Corroborate the original loop condition, carrier joins and transfers.
use super::*;
use crate::mir::resolved_semantics::{
    home_new_prefix::CheckedArgumentExpressionFrameV1, CallableSemanticSourceLedgerView,
    VerifiedResolvedMethodCallSourceV1,
};
use crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1;

fn verified_argument_site<'call>(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    call: &'call Arc<VerifiedResolvedMethodCallSourceV1>,
    ordinal: u32,
    source: &Rc<ExpressionSourcePlanV1>,
    frame: &CheckedArgumentExpressionFrameV1,
) -> Option<&'call SourceExprSiteV1> {
    let argument = call.arguments().get(ordinal as usize)?;
    (call.owner() == ledger.owner()
        && argument.ordinal() == ordinal
        && source
            .nodes()
            .first()
            .is_some_and(|root| root.site() == argument.site())
        && Rc::ptr_eq(frame.source(), source)
        && Rc::ptr_eq(frame.source_loan().plan(), source)
        && frame.evaluation().reference_coverage_is_exact()
        && ledger
            .method_call_source_v1(call.site())
            .is_some_and(|original| Arc::ptr_eq(original, call)))
    .then_some(argument.site())
}

impl ports::SourceLoopScanSummaryV1 {
    /// Co-seal the SAME source control, expression inventory and exit snapshots
    /// before Recipe assembly. Success alone still grants no Home After.
    pub(crate) fn validate_original_loop_v2(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
    ) -> Result<(), ports::SourceLoopRefusalV1> {
        use ports::SourceLoopPortKindV1 as Port;
        use ports::SourceLoopRefusalV1 as Refusal;
        if let Some(issue) = ports::first_path_issue(&self.ports, self.refused.as_ref()) {
            return Err(issue);
        }
        if self
            .source
            .condition_source_v1(input)
            .is_none_or(|source| !Rc::ptr_eq(source, self.condition.source()))
        {
            return Err(Refusal::Check("source Loop condition identity"));
        }
        let incoming = self.incoming.as_ref().map_err(Clone::clone)?;
        let flow = input
            .core()
            .expression_source()
            .value_flow()
            .ok_or("source Loop value flow missing")?;
        if incoming.len() != self.headers.len() {
            return Err(Refusal::Check("source Loop carrier census mismatch"));
        }
        // The issuer seals the complete edge/producer rows against this
        // immutable flow. Corroborate the enclosing carrier and join identity
        // before lending those rows to Recipe and the physical writer.
        for ((&binding, basis), row) in self.headers.iter().zip(incoming.iter()) {
            if !Rc::ptr_eq(basis, &row.basis)
                || !Rc::ptr_eq(&basis.source, &self.source)
                || !Arc::ptr_eq(&basis.flow, flow)
                || flow
                    .loop_join(self.source.site(), binding, Join::LoopAfter)
                    .map(|(after, _)| after)
                    != row.after
            {
                return Err(Refusal::Check("source Loop predecessor census mismatch"));
            }
        }
        let argument_ledger = input
            .forest()
            .callable_source_ledger(input.owner())
            .map_err(|_| "source Loop condition argument ledger")?;
        let condition_statement = self.condition.source().root().statement();
        let mut expected_condition_arguments = BTreeSet::new();
        for observation in self.condition.calls() {
            let original = argument_ledger
                .method_call_source_v1(observation.site().site())
                .ok_or("source Loop condition call source missing")?;
            if observation.owner() != input.owner()
                || original.owner() != input.owner()
                || !observation.is_expression_value()
                || !observation.result_source().is_some()
            {
                return Err(Refusal::Check("source Loop condition call identity"));
            }
            for argument in observation.arguments() {
                let crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Expression {
                    ordinal, site,
                } = argument else { continue; };
                let key = (observation.site().site().clone(), *ordinal);
                if !expected_condition_arguments.insert(key.clone()) {
                    return Err(Refusal::Check("source Loop condition argument duplicate"));
                }
                let mut matching = self.body_expressions.iter().filter_map(|plan| {
                    let frame = plan.argument_frame()?;
                    let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument {
                        call, ordinal: found_ordinal, statement,
                    } = frame.source().root() else { return None; };
                    (statement == condition_statement
                        && call.site() == observation.site().site()
                        && *found_ordinal == *ordinal
                        && verified_argument_site(&argument_ledger, call,
                            *found_ordinal, frame.source(), frame) == Some(site)
                        && frame.prior_homes() == self.condition.prior_homes())
                    .then_some(frame)
                });
                let Some(_) = matching.next() else {
                    return Err(Refusal::Check(
                        "source Loop condition argument frame missing",
                    ));
                };
                if matching.next().is_some() {
                    return Err(Refusal::Check("source Loop condition argument duplicate"));
                }
            }
        }
        let mut retained_condition_arguments = BTreeSet::new();
        for plan in self
            .body_expressions
            .iter()
            .filter(|plan| plan.argument_frame().is_some())
        {
            let frame = plan
                .argument_frame()
                .ok_or("source Loop condition argument frame")?;
            let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument {
                call, ordinal, statement,
            } = frame.source().root() else { continue; };
            if statement != condition_statement
                || !self.condition.source().nodes().iter().any(|node| {
                    node.site() == call.site()
                        && matches!(node.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall)
                })
            {
                continue;
            }
            let key = (call.site().clone(), *ordinal);
            if !expected_condition_arguments.contains(&key)
                || !retained_condition_arguments.insert(key)
            {
                return Err(Refusal::Check("source Loop condition argument identity"));
            }
        }
        if retained_condition_arguments != expected_condition_arguments {
            return Err(Refusal::Check("source Loop condition argument coverage"));
        }
        let region = input
            .core()
            .loop_region_bundle(self.source.site())
            .map_err(|_| "source Loop region identity")?
            .loop_pair()
            .region();
        use crate::mir::resolved_semantics::{
            ResolvedControlTransferV1 as Transfer, ResolvedExitSiteV1,
        };
        let original: BTreeSet<_> = input
            .core()
            .resolved_exits()
            .filter(|(_, record)| record.is_reachable())
            .filter_map(|(site, record)| {
                let ResolvedExitSiteV1::Statement(site) = site else {
                    return None;
                };
                match record.transfer() {
                    Transfer::Break { target_loop } if target_loop == region => {
                        Some(Edge::Break(site.clone()))
                    }
                    Transfer::Continue { target_loop } if target_loop == region => {
                        Some(Edge::Continue(site.clone()))
                    }
                    _ => None,
                }
            })
            .collect();
        let emitted: Vec<_> = self
            .ports
            .iter()
            .map(|port| port.kind.edge_v1())
            .filter(|edge| !matches!(edge, Edge::Backedge))
            .collect();
        if emitted.len() != original.len()
            || emitted.into_iter().collect::<BTreeSet<_>>() != original
        {
            return Err(Refusal::Check("source Loop Exit port census"));
        }
        Ok(())
    }
}
