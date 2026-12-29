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
            if source.binding().owner() == owner {
                self.by_site
                    .entry(source.site().clone())
                    .or_default()
                    .push(Rc::clone(source));
            }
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
        for product in ledger.selected_source_loop_recipes_v2(owner) {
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
        if let Some(flow) = ledger
            .completion_for_owner(owner)
            .and_then(|row| row.cleanup().root_flow())
        {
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
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as LoopProducer;
        for product in ledger.selected_source_loop_recipes_v2(owner) {
            for basis in product.source.headers.values() {
                if let LoopProducer::Scalar(Producer::BranchNormal(source)) = basis.entry_producer() {
                    index.retain_loop_scalar(&source, owner);
                }
            }
            match product.direct_scalar_branch_sources_v2() {
                Ok(sources) => for source in sources { index.retain_loop_scalar(&source, owner); },
                Err(issue) => { index.loop_branch_error.get_or_insert(issue); }
            }
        }
        index
    }

    fn retain_loop_scalar(&mut self, source: &Rc<Branch>, owner: FunctionOwnerIdV1) {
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
