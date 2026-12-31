//! Immutable exact Integer field-read source, retained by the existing result facts.
//! The wholebox census remains the sole store authority; no physical read permission.
use super::*;
use crate::mir::resolved_value_profile::expression_plan::{ExpressionSourcePlanV1, ExpressionPlanRootV1, ExpressionNodeSourceV1};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CheckedFieldArrayReadSourceV1 {
    read: Rc<super::super::super::super::CheckedFieldArrayAccessSourceV1>,
    return_sites: Box<[OwnedExprSiteV1]>,
    return_plans: Box<[Rc<ExpressionSourcePlanV1>]>,
    local_origin: Option<(BindingRefV1, SourceBindingSiteV1)>,
}
impl CheckedFieldArrayReadSourceV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn covers_original_plan_v1(&self, plan: &Rc<ExpressionSourcePlanV1>) -> bool {
        self.return_plans.iter().filter(|held| Rc::ptr_eq(held, plan)).count() == 1
            && plan.nodes().first().is_some_and(|node|
                self.return_sites.contains(&OwnedExprSiteV1::new(plan.owner(), node.site().clone())))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn matches_original_return_v1(
        &self, original: &original::OriginalReturnSourceLoanV1, returns: &[OwnedExprSiteV1],
    ) -> bool {
        self.return_sites.iter().all(|site| returns.contains(site)
            && self.return_plans.iter().filter(|plan| plan.owner() == site.owner()
                && plan.nodes().first().is_some_and(|node| node.site() == site.site())).count() == 1)
            && self.return_plans.iter().all(|held| held.nodes().first().is_some_and(|node|
                self.return_sites.iter().filter(|site| site.owner() == held.owner() && site.site() == node.site()).count() == 1
                    && original.plan(node.site()).is_some_and(|plan| Rc::ptr_eq(plan, held))))
    }

    fn retain_original_plan_v1(&mut self, input: ResolvedOwnerLoweringInputV1<'_>,
        site: &SourceExprSiteV1, original: &original::OriginalReturnSourceLoanV1,
    ) -> Result<(), String> {
        use crate::mir::resolved_value_profile::expression_children::{ExpressionChildrenV1, ExpressionChildReachV1};
        use crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1;
        use crate::mir::resolved_semantics::SourcePathSegmentV1;
        let plan = original.plan(site).ok_or_else(|| freeze("borrowed-result/array-return-plan-missing"))?;
        if plan.owner() != input.owner() || !self.read.matches_original_call_v1(input)
            || !matches!(plan.root(), ExpressionPlanRootV1::Statement { role: StatementExpressionRoleV1::ReturnValue, value, .. } if value == site)
            || plan.nodes().first().is_none_or(|node| node.site() != site)
        { return Err(freeze("borrowed-result/array-return-plan-identity")); }
        let root = &plan.nodes()[0];
        if let Some((binding, declaration)) = &self.local_origin {
            if plan.nodes().len() != 1 || !matches!(root.source(), ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(actual)) if actual == binding)
                || super::super::super::super::field_array_read_source::local_initializer(input, *binding)
                    .is_none_or(|(actual, call)| &actual != declaration || &call != self.call().site())
            { return Err(freeze("borrowed-result/array-return-local-plan")); }
        } else {
            if site != self.call().site() || !matches!(root.source(), ExpressionNodeSourceV1::MethodCall) {
                return Err(freeze("borrowed-result/array-return-call-plan"));
            }
            let ExpressionChildrenV1::Known(children) = root.children() else { return Err(freeze("borrowed-result/array-return-call-children")); };
            if children.len() != 1 + usize::from(self.index().is_some())
                || children.first().is_none_or(|child| child.role != SourcePathSegmentV1::Receiver || &child.site != self.receiver().site() || child.reach != ExpressionChildReachV1::Always)
                || self.index().is_some_and(|index| children.get(1).is_none_or(|child|
                    child.role != SourcePathSegmentV1::Argument(0) || &child.site != index.site() || child.reach != ExpressionChildReachV1::Always))
            { return Err(freeze("borrowed-result/array-return-call-children")); }
            let Some((receiver, fields)) = plan.field_path_v1(self.receiver().site()) else { return Err(freeze("borrowed-result/array-return-field-plan")); };
            if fields.len() != 1 || input.core().binding(receiver).is_none_or(|row| row.kind() != crate::mir::resolved_semantics::BindingKindV1::Receiver)
                || !matches!(plan.nodes()[fields[0]].source(), ExpressionNodeSourceV1::Shape(BodyExpressionShapeV1::FieldAccess { field, .. }) if field.as_ref() == self.field_name())
            { return Err(freeze("borrowed-result/array-return-field-plan")); }
            plan.ordered_postorder_v1().map_err(|_| freeze("borrowed-result/array-return-plan-range"))?;
        }
        self.return_plans = Box::new([Rc::clone(plan)]);
        Ok(())
    }
    pub(crate) fn read(&self) -> &Rc<super::super::super::super::CheckedFieldArrayAccessSourceV1> { &self.read }
    #[cfg(test)]
    pub(crate) fn return_sites(&self) -> &[OwnedExprSiteV1] { &self.return_sites }
}
impl std::ops::Deref for CheckedFieldArrayReadSourceV1 {
    type Target = super::super::super::super::CheckedFieldArrayAccessSourceV1;
    fn deref(&self) -> &Self::Target { &self.read }
}
impl CheckedFieldArrayReadSourceV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn recheck_census(
        &self, owner: FunctionOwnerIdV1, returns: &[OwnedExprSiteV1],
        census: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    ) -> Result<(), String> {
        self.read.recheck_census(owner, census)?;
        if self.return_sites.iter().any(|site| site.owner() != owner)
            || self.return_sites.is_empty() || self.return_sites.iter().any(|site| !returns.contains(site))
        {
            return Err(freeze("borrowed-result/array-read-source-drift"));
        }
        Ok(())
    }
}

/// One physical read may ground several original Return expressions.
/// Normalize by exact call while retaining every Return relation.
pub(super) fn normalize_reads(
    reads: Vec<Rc<CheckedFieldArrayReadSourceV1>>,
) -> Result<Box<[Rc<CheckedFieldArrayReadSourceV1>]>, String> {
    let mut unique = BTreeMap::<OwnedExprSiteV1, Rc<CheckedFieldArrayReadSourceV1>>::new();
    for read in reads {
        match unique.entry(read.call().clone()) {
            std::collections::btree_map::Entry::Vacant(slot) => { slot.insert(read); }
            std::collections::btree_map::Entry::Occupied(mut slot) => {
                let mut comparable = read.as_ref().clone();
                comparable.return_sites = slot.get().return_sites.clone();
                comparable.return_plans = slot.get().return_plans.clone();
                if &comparable != slot.get().as_ref() {
                    return Err(freeze("borrowed-result/array-read-source-conflict"));
                }
                let current = Rc::make_mut(slot.get_mut());
                let mut sites = current.return_sites.to_vec();
                for site in read.return_sites.iter() {
                    if sites.contains(site) {
                        return Err(freeze("borrowed-result/array-read-return-duplicate"));
                    }
                    sites.push(site.clone());
                }
                current.return_sites = sites.into_boxed_slice();
                let mut plans = current.return_plans.to_vec();
                plans.extend(read.return_plans.iter().cloned());
                current.return_plans = plans.into_boxed_slice();
            }
        }
    }
    Ok(unique.into_values().collect())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn capture_field_array_read(
    input: ResolvedOwnerLoweringInputV1<'_>,
    contract: &OwnedCallableParameterContractDeclarationV1,
    site: &SourceExprSiteV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    proven_fields: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    original: Option<&super::super::super::borrowed_formal_source::OriginalBorrowedFormalSourceV1>,
    writers: &super::super::super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    original_return: Option<&original::OriginalReturnSourceLoanV1>,
) -> Result<Option<Rc<CheckedFieldArrayReadSourceV1>>, String> {
    let function = input.core();
    // The return source is either the `get` itself or a local bound by a
    // single, never-rebound initializer — the same shape `capture_call`
    // demands of a local source.
    let mut local_origin = None;
    let call_site = if function.method_calls().any(|(actual, _)| actual == site) {
        site.clone()
    } else {
        let Some(ResolvedLexicalRefV1::Local(binding)) = function.variable_ref(site) else {
            return Ok(None);
        };
        let Some((declaration, call)) = super::super::super::super::field_array_read_source::local_initializer(input, binding)
            else { return Ok(None) };
        local_origin = Some((binding, declaration));
        call
    };
    let Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(caller)) =
        selected.key_for_batch_slot(contract.batch_slot) else { return Ok(None) };
    let held = original.map(|original| original.original_new_array_get_v1(
        &OwnedExprSiteV1::new(input.owner(), call_site.clone()))).transpose()?.flatten();
    let read = match held {
        Some(read) => Some(read),
        None => match super::super::super::super::field_array_read_source::capture_exact_get(
            input, caller, &call_site, selected, batch, constructors, proven_fields)? {
            Some(read) => Some(read),
            None => super::super::super::super::field_array_read_source::capture_exact_count(
                input, caller, &call_site, selected, batch, constructors, writers)?,
        },
    };
    let Some(read) = read else { return Ok(None) };
    let mut source = CheckedFieldArrayReadSourceV1 {
        read, return_sites: Box::new([OwnedExprSiteV1::new(input.owner(), site.clone())]),
        return_plans: Box::new([]), local_origin,
    };
    if let Some(original) = original_return { source.retain_original_plan_v1(input, site, original)?; }
    Ok(Some(Rc::new(source)))
}

// Home observation consumes only original source evidence, before Completion exists.
impl BorrowedI64ResultSourceV1 {
    /// The Core `length`/`keys` loans when this Return expression is exactly
    /// `me.<map>.keys().length()`.
    pub(in crate::mir::normal_callable_semantic_package) fn field_keys_count_at_v1(&self, site: &OwnedExprSiteV1)
        -> Option<(&crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1, &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1)> {
        self.expressions.iter().filter(|expression| expression.plan().owner() == site.owner()
            && expression.plan().nodes().first().is_some_and(|node| node.site() == site.site()))
            .find_map(|expression| expression.field_keys_count_v1())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn field_keys_count_sites_v1(&self)
        -> impl Iterator<Item = OwnedExprSiteV1> + '_ {
        self.expressions.iter().filter(|expression| expression.field_keys_count_v1().is_some())
            .filter_map(|expression| expression.plan().nodes().first()
                .map(|node| OwnedExprSiteV1::new(expression.plan().owner(), node.site().clone())))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn checked_field_array_return_v1(
        &self, input: ResolvedOwnerLoweringInputV1<'_>, site: &OwnedExprSiteV1,
        exit: &crate::mir::resolved_semantics::SourceStmtSiteV1,
        census: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    ) -> Result<bool, String> {
        let mut reads = self.field_array_reads.iter().filter(|read| read.return_sites.contains(site));
        let read = reads.next();
        if reads.next().is_some() { return Err(freeze("borrowed-result/array-return-duplicate")); }
        // A Core `keys().length()` Return retains its own expression source.
        if read.is_none() && self.field_keys_count_at_v1(site).is_none() { return Ok(false) }
        self.require_source_i64_v1()?;
        let expected = crate::mir::resolved_semantics::SourcePathV1::from_node(exit.node())
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Value).expr();
        if site.owner() != input.owner() || &expected != site.site()
            || !input.body_shape().and_then(|shape|
                super::super::super::super::verified_value_return_sites(input, shape))
                .is_some_and(|sites| sites.contains(site.site()))
        { return Err(freeze("borrowed-result/array-return-identity")); }
        if let Some(read) = read { read.recheck_census(input.owner(), &self.returns, census)?; }
        Ok(true)
    }
}
