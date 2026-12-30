//! Function-local inventory of immutable original expression sources. Affine packet
//! movement does not change their identity; no physical proof is cached here.
use super::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    BorrowedReadFlowV1 as ReadFlow, BranchNormalScalarSourceV1 as Branch,
    BranchNormalTextSourceV1 as TextBranch, SourceLoopTextProducerV1 as TextProducer,
    CheckedExpressionReferenceV1 as Reference, CurrentScalarProducerV1 as Producer,
    DeclaredReadValueV1, ExpressionScalarOperationLoanV1 as Scalar, NullableResultReferenceV1,
};
use crate::mir::resolved_semantics::source_value_flow::SourceValueRefV1;
use crate::mir::resolved_semantics::{BindingRefV1, FunctionOwnerIdV1, SourceStmtSiteV1};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

type Key = (usize, SourceValueRefV1, BindingRefV1, SourceStmtSiteV1);
#[derive(Debug, Default)]
pub(super) struct FunctionSourceInventory {
    seen: BTreeSet<Key>,
    by_site: BTreeMap<SourceStmtSiteV1, Vec<Rc<Branch>>>,
    text_by_site: BTreeMap<SourceStmtSiteV1, Vec<Rc<TextBranch>>>,
    loop_text: BTreeMap<SourceStmtSiteV1, Vec<Rc<TextBranch>>>,
    read_flows: BTreeMap<SourceStmtSiteV1, Vec<Rc<ReadFlow>>>,
    scalars: BTreeMap<crate::mir::resolved_semantics::SourceExprSiteV1, Rc<Scalar>>,
    scalar_error: Option<String>,
    visitor_error: Option<String>,
    loop_branch_error: Option<String>,
}
impl FunctionSourceInventory {
    fn retain(&mut self, source: &Producer, owner: FunctionOwnerIdV1) {
        let mut pending = vec![source];
        while let Some(source) = pending.pop() {
            let Producer::BranchNormal(source) = source else {
                continue;
            };
            if !self.seen.insert(source.identity_v1()) {
                continue;
            }
            self.retain_branch_scalar(source, owner);
            pending.extend(source.incoming().iter().rev().map(|(_, _, source)| source));
        }
    }
    fn retain_text_branch(&mut self, source: &Rc<TextBranch>, owner: FunctionOwnerIdV1) {
        if source.binding().owner() != owner {
            return;
        }
        let rows = self.text_by_site.entry(source.site().clone()).or_default();
        if rows.iter().any(|old| old == source) {
            return;
        }
        rows.push(source.clone());
        for (_, _, producer) in source.incoming() {
            if let TextProducer::BranchNormal(source) = producer {
                self.retain_text_branch(source, owner);
            }
        }
    }
    fn retain_scalar(&mut self, source: &Rc<Scalar>, owner: FunctionOwnerIdV1, same_plan: bool) {
        if self.scalar_error.is_some() {
            return;
        }
        let prior = self.scalars.get(source.binary().site());
        if !same_plan
            || source.owner() != owner
            || prior.is_some_and(|prior| !Rc::ptr_eq(prior, source))
        {
            self.scalar_error = Some(super::scalar_operations::reject("source-membership"));
        } else if prior.is_none() {
            self.scalars
                .insert(source.binary().site().clone(), Rc::clone(source));
        }
    }
    fn build(ledger: &OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1) -> Self {
        let mut index = Self::default();
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as LoopProducer;
        let flow = ledger.completion_for_owner(owner).and_then(|row| row.cleanup().root_flow());
        // Read demand from each condition plan's original Resolve scan.
        let mut loops: Vec<_> = flow.into_iter().flat_map(|flow| flow.expression_plans())
            .filter_map(|plan| plan.loop_product_v2()).collect();
        loops.sort_by(|a, b| a.source.source.site().cmp(b.source.source.site()));
        for product in &loops {
            match product.direct_text_branch_sources_v2() {
                Ok(sources) => {
                    for source in &sources {
                        index.retain_text_branch(source, owner);
                    }
                    if !sources.is_empty() {
                        index.loop_text.insert(product.source.source.site().clone(), sources);
                    }
                }
                Err(issue) => { index.loop_branch_error.get_or_insert(issue); }
            }
        }
        if let Some(flow) = flow {
            for source in flow.retained_text_joins_v1() {
                index.retain_text_branch(source, owner);
            }
            for source in flow.scalar_operations() {
                index.retain_scalar(source, owner, true);
            }
        }
        index.visitor_error = ledger
            .visit_expression_evaluations_v1(owner, &mut |evaluation| {
                for reference in evaluation.references().values() {
                    if let Reference::NullableResult(NullableResultReferenceV1::DeclaredFrom(
                        DeclaredReadValueV1::Flow(read),
                    )) = reference
                    {
                        let source = read.source();
                        if source.binding().owner() == owner {
                            let rows = index
                                .read_flows
                                .entry(source.statement().clone())
                                .or_default();
                            if !rows.iter().any(|old| old == source) {
                                rows.push(Rc::clone(source));
                            }
                        }
                    }
                    if let Reference::LoopText(read) = reference {
                        if let TextProducer::BranchNormal(source) = read.producer() {
                            index.retain_text_branch(source, owner);
                        }
                    }
                    if let Reference::Scalar(read) = reference {
                        if let Some(read) = read.original_read() {
                            index.retain(read.producer(), owner);
                        }
                    }
                }
                for operation in evaluation.operations() {
                    if let Some(source) = operation.scalar_source_v1() {
                        index.retain_scalar(
                            source,
                            owner,
                            Rc::ptr_eq(source.plan(), evaluation.source()),
                        );
                    }
                }
                Ok(true)
            })
            .err();
        // Preserve the base's Phi order and numbering by visiting expression reads before loop Scalar demands.
        let returns = ledger.terminal_relations_for_owner(owner);
        for product in loops {
            for basis in product.source.headers.values() {
                if let LoopProducer::Scalar(Producer::BranchNormal(source)) = basis.entry_producer() {
                    index.retain_branch_scalar(&source, owner);
                }
            }
            match product.direct_scalar_branch_sources_v2(returns.iter().copied()) {
                Ok(sources) => for source in sources { index.retain_branch_scalar(&source, owner); },
                Err(issue) => { index.loop_branch_error.get_or_insert(issue); }
            }
        }
        index
    }

    fn retain_branch_scalar(&mut self, source: &Rc<Branch>, owner: FunctionOwnerIdV1) {
        if source.binding().owner() != owner { return; }
        let rows = self.by_site.entry(source.site().clone()).or_default();
        if !rows.iter().any(|old| old == source) {
            rows.push(Rc::clone(source));
        }
    }

    fn scalar_rows(
        &self,
    ) -> Result<&BTreeMap<crate::mir::resolved_semantics::SourceExprSiteV1, Rc<Scalar>>, String>
    {
        match self.scalar_error.as_ref().or(self.visitor_error.as_ref()) {
            Some(error) => Err(error.clone()),
            None => Ok(&self.scalars),
        }
    }
    fn at(&self, site: &SourceStmtSiteV1) -> Vec<Rc<Branch>> {
        self.by_site.get(site).cloned().unwrap_or_default()
    }
}
impl OrdinaryNewClaimLedgerV1 {
    fn with_source_inventory_v1<R>(
        &self,
        owner: FunctionOwnerIdV1,
        query: impl FnOnce(&FunctionSourceInventory) -> R,
    ) -> R {
        // Script issues its root completion immediately before lowering.
        // A probe before registration must never leave an incomplete cache entry.
        if self.completion_source_for_owner_v1(owner).is_none() {
            return query(&FunctionSourceInventory::build(self, owner));
        }
        let mut inventories = self.source_inventories.borrow_mut();
        query(inventories.entry(owner)
            .or_insert_with(|| FunctionSourceInventory::build(self, owner)))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn with_loop_text_sources_v1<R>(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
        query: impl FnOnce(&[Rc<TextBranch>]) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_source_inventory_v1(owner, |inventory| {
            if let Some(error) = &inventory.loop_branch_error {
                return Err(error.clone());
            }
            query(inventory.loop_text.get(site).map_or(&[], Vec::as_slice))
        })
    }

    pub(super) fn scalar_operation_sources_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Vec<Rc<Scalar>>, String> {
        self.with_source_inventory_v1(owner, |index| {
            index
                .scalar_rows()
                .map(|rows| rows.values().cloned().collect())
        })
    }
    /// The same inventory, read by tests outside the co-seal module.
    #[cfg(test)]
    pub(in crate::mir) fn scalar_operation_sources_for_test_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Vec<Rc<Scalar>>, String> {
        self.scalar_operation_sources_v1(owner)
    }
    pub(in crate::mir) fn has_scalar_operation_source_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<bool, String> {
        self.with_source_inventory_v1(owner, |index| {
            index.scalar_rows().map(|rows| !rows.is_empty())
        })
    }
    pub(in crate::mir) fn prepare_scalar_operation_source_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
        operator: Option<crate::mir::BinaryOp>,
    ) -> Result<Option<Rc<Scalar>>, String> {
        use super::scalar_operations::{reject, source_operator};
        if site.owner() != owner {
            return Err(reject("owner"));
        }
        self.with_source_inventory_v1(owner, |index| {
            let Some(row) = index.scalar_rows()?.get(site.site()) else {
                return Ok(None);
            };
            if Some(source_operator(row)?) != operator {
                return Err(reject("operator"));
            }
            Ok(Some(Rc::clone(row)))
        })
    }
    /// Borrow graph facts from retained uses, not a new per-If registry.
    pub(in crate::mir) fn branch_read_flow_sources_v1(
        &self,
        owner: FunctionOwnerIdV1,
        statement: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    ) -> Result<Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BorrowedReadFlowV1>>, String>
    {
        use crate::mir::resolved_semantics::home_new_prefix::DeclaredReadValueV1;
        let mut output =
            self.with_source_inventory_v1(owner, |index| match &index.visitor_error {
                Some(error) => Err(error.clone()),
                None => Ok(index.read_flows.get(statement).cloned().unwrap_or_default()),
            })?;
        let mut retain = |read: &DeclaredReadValueV1| {
            let DeclaredReadValueV1::Flow(read) = read else {
                return;
            };
            let source = read.source();
            if source.binding().owner() == owner
                && source.statement() == statement
                && !output.iter().any(|old| old == source)
            {
                output.push(Rc::clone(source));
            }
        };
        for row in self.local_field_reads.rows().values() {
            if let Some(read) = row
                .source()
                .received_root_source_v1()
                .and_then(|source| source.borrowed_read_v1())
            {
                retain(read);
            }
        }
        for actuals in self
            .borrowed_formal_actuals
            .values()
            .filter_map(|row| row.as_ref().ok())
        {
            for read in actuals.declared_read_argument_sources_v1() {
                retain(read);
            }
            if let Some(receiver) = actuals.declared_receiver_read_v1() {
                retain(receiver.read());
            }
        }
        Ok(output)
    }

    pub(in crate::mir) fn branch_text_sources_v1(
        &self, owner: FunctionOwnerIdV1, site: &SourceStmtSiteV1,
    ) -> Result<Vec<Rc<TextBranch>>, String> {
        self.with_source_inventory_v1(owner, |index| match &index.loop_branch_error {
            Some(error) => Err(error.clone()),
            None => Ok(index.text_by_site.get(site).cloned().unwrap_or_default()),
        })
    }

    pub(in crate::mir) fn branch_scalar_sources_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Result<Vec<Rc<Branch>>, String> {
        self.with_source_inventory_v1(owner, |index| match index.visitor_error.as_ref().or(index.loop_branch_error.as_ref()) {
            Some(error) => Err(error.clone()),
            None => Ok(index.at(site)),
        })
    }
}

/// Check each qualified If from its original condition plan, so a missing
/// observer cannot take itself out of the census.
pub(super) fn validate_completed_if_merges_v1(
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    function: &crate::mir::MirFunction,
) -> Result<(), String> {
    use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
    use crate::mir::resolved_semantics::{SourcePathSegmentV1 as Step, SourcePathV1};
    use crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::IfCondition;

    let Some(flow) = ledger.completion_for_owner(owner).and_then(|row| row.cleanup().root_flow()) else {
        return Ok(());
    };
    let records = ledger.branch_emissions.0.borrow();
    let context = CallValidationContextV1::Lowering(ledger);
    let refuse = || "[freeze:contract][if-form/merge-census]".to_owned();
    for plan in flow.expression_plans() {
        let IfCondition { statement, bundle, .. } = plan.source().root() else { continue };
        if plan.condition_frame().is_none() || flow.statement_prefix_issue(statement).is_some() {
            continue;
        }
        let arm_reaches_join = |arm| {
            let body = SourcePathV1::from_node(statement.node()).child(arm).node();
            matches!(flow.lexical_body_ends().get(&body), Some(Ok(_)))
        };
        let normal = [arm_reaches_join(Step::IfThenBody),
            bundle.else_pair().is_none() || arm_reaches_join(Step::IfElseBody)];
        let row = records.get(&(statement.node().clone(), owner)).ok_or_else(refuse)?;
        let merge = row.if_merge.as_ref().ok_or_else(refuse)?;

        let scalar = ledger.branch_scalar_sources_v1(owner, statement)?;
        let text = ledger.branch_text_sources_v1(owner, statement)?;
        let dynamic = flow.branch_dynamic_sources_v1(statement);
        if scalar.len() != merge.scalars.len()
            || scalar.iter().any(|source| merge.scalars.iter().filter(|point| point.source() == source).count() != 1)
            || text.len() != row.text.len()
            || text.iter().any(|source| row.text.get(&source.binding()).is_none_or(|point| point.source() != source))
            || dynamic.len() != row.dynamic.len()
            || dynamic.iter().any(|source| row.dynamic.get(&source.binding()).is_none_or(|point| !Rc::ptr_eq(point.source(), source)))
        {
            return Err(refuse());
        }
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1::Acquire;
        let arms = merge.condition.arms();
        let arm_sites = [
            (arms.0, Step::IfThenBody, Step::IfThen as fn(u32) -> Step),
            (arms.1, Step::IfElseBody, Step::IfElse),
        ];
        for (arm, (entry, body, child)) in arm_sites.into_iter().enumerate() {
            let mut acquisitions = dynamic.iter()
                .filter(|source| matches!(source.incoming()[arm].2, Acquire { .. }))
                .peekable();
            if acquisitions.peek().is_none() {
                continue;
            }
            if !normal[arm] {
                return Err(refuse());
            }
            let path = SourcePathV1::from_node(statement.node());
            let body = path.child(body).node();
            // Start at the ordinary statement boundary, including a lexical
            // cleanup between that boundary and the first acquisition.
            let start = (path.child(child(0)).node(), owner);
            let end = (path.child(child(u32::MAX)).node(), owner);
            let body_end = records.range(start..=end).rev().find_map(|((site, function), row)| {
                (*function == owner && site.segments().len() == body.segments().len())
                    .then_some(row.statement_end).flatten()
            }).map_or(entry, |(block, _)| block);
            let cleanups = ledger.lexical_cleanup.borrow();
            let cleanup = cleanups.get(&owner).into_iter().flatten().find(|row| row.plan.exit == body);
            let mut next = match cleanup {
                Some(row) if row.from == body_end => row.continuation,
                None if !flow.lexical_body_ends().contains_key(&body) => body_end,
                _ => return Err(refuse()),
            };
            let mut earlier = Vec::new();
            for source in acquisitions {
                let point = &row.dynamic[&source.binding()];
                let acquisition = point.acquisition_at(arm).ok_or_else(refuse)?;
                let crate::mir::MirInstruction::Invoke { normal_landing, .. } = acquisition.pair[0].1 else {
                    return Err(refuse());
                };
                if acquisition.pair[0].0 != next || acquisition.earlier != earlier {
                    return Err(refuse());
                }
                next = normal_landing;
                earlier.push(acquisition.pair[1].1.dst_value().ok_or_else(refuse)?);
            }
            if !merge.jumps.iter().any(|(block, _)| *block == next)
                || dynamic.iter().any(|source| row.dynamic[&source.binding()].normal_exits()[arm] != next)
            {
                return Err(refuse());
            }
        }
        row.validate_merge_v1(context, function, merge, normal)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::normal_callable_semantic_package::{brand_catalog_tests, PackagePhysicalSelectionV1};

    #[test]
    fn scalar_join_is_registered_once_in_either_demand_order() {
        let package = brand_catalog_tests::issue_with_brand_catalog_selection(
            "static box Main { main() {
                local i = 0
                local acc = 0
                loop(i < 4) {
                    local d = 0
                    if i == 2 { d = 10 } else { d = 1 }
                    acc = acc + d
                    i = i + 1
                }
                return acc
            } }",
            PackagePhysicalSelectionV1::ClosedAppExecutable,
        ).unwrap();
        let main = package.declaration_catalog().source_backed_app_main().unwrap();
        let owner = package.batch().declarations()
            .find(|row| row.identity().same_as(main.parser_identity())).unwrap().owner();
        let ledger = &package.ordinary_new_claim_ledger;
        brand_catalog_tests::lower_app_main_for_test(&mut crate::mir::MirBuilder::new(), &package, None)
            .unwrap();
        let flow = ledger.completion_for_owner(owner).unwrap().cleanup().root_flow().unwrap();
        let source = flow.expression_plans().iter().find_map(|plan| plan.loop_product_v2())
            .unwrap().direct_scalar_branch_sources_v2(ledger.terminal_relations_for_owner(owner)).unwrap().pop().unwrap();
        let producer = Producer::BranchNormal(Rc::clone(&source));
        for expression_first in [true, false] {
            let mut index = FunctionSourceInventory::default();
            if expression_first {
                index.retain(&producer, owner);
                index.retain_branch_scalar(&source, owner);
            } else {
                index.retain_branch_scalar(&source, owner);
                index.retain(&producer, owner);
            }
            assert_eq!(index.at(source.site()), [Rc::clone(&source)]);
        }
    }
}
