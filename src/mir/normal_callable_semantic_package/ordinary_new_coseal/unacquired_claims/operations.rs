//! The operations of Lower's unacquired claim table: the questions readers
//! ask, Resolve's exclusive late updates, and the one take of each claim.
use super::*;

impl UnacquiredNewClaimsV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn issue(
        local: Box<[OrdinaryNewAdmissionClaimV1]>,
        result: Box<[OrdinaryNewResultClaimV1]>,
    ) -> Self {
        Self {
            local: RefCell::new(
                local
                    .into_vec()
                    .into_iter()
                    .map(|claim| (claim.core().site().clone(), claim))
                    .collect(),
            ),
            result: RefCell::new(
                result
                    .into_vec()
                    .into_iter()
                    .map(|claim| (claim.core.site.clone(), claim))
                    .collect(),
            ),
        }
    }

    /// R's argument loans before the seal: per claim, local first, `loans`
    /// reads the core and `attach` writes its argument rows.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn install_argument_loans_v1<L, E>(
        &mut self,
        mut loans: impl FnMut(&OrdinaryNewClaimCoreV1) -> Result<Option<L>, E>,
        mut attach: impl FnMut(&mut [OrdinaryNewTrivialArgumentV1], L),
    ) -> Result<(), E> {
        for core in self.cores_mut() {
            if let Some(loan) = loans(core)? {
                if let Ok(rows) = &mut core.original_mut().argument_rows {
                    attach(rows, loan);
                }
            }
        }
        Ok(())
    }

    /// R's late construction plan before the seal, for every claim `matches`
    /// accepts, local first.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn install_construction_plan_v1<E>(
        &mut self,
        mut matches: impl FnMut(&OrdinaryNewClaimCoreV1) -> Result<bool, E>,
        plan: &super::super::super::instance_construction::ConstructionPlanV1,
    ) -> Result<(), E> {
        for core in self.cores_mut() {
            if matches(core)? {
                core.original_mut().construction = Ok(plan.clone());
            }
        }
        Ok(())
    }

    fn cores_mut(&mut self) -> impl Iterator<Item = &mut OrdinaryNewClaimCoreV1> {
        self.local
            .get_mut()
            .values_mut()
            .map(|claim| &mut claim.core)
            .chain(
                self.result
                    .get_mut()
                    .values_mut()
                    .map(|claim| &mut claim.core),
            )
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn is_empty(
        &self,
    ) -> bool {
        self.local.borrow().is_empty() && self.result.borrow().is_empty()
    }

    /// Whether the local claim at `site` still awaits its take.
    pub(in crate::mir) fn has_local_v1(&self, site: &OwnedExprSiteV1) -> bool {
        self.local.borrow().contains_key(site)
    }

    /// Whether the return-position claim at `site` still awaits its take.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn has_result_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> bool {
        self.result.borrow().contains_key(site)
    }

    /// Whether any unacquired claim belongs to `owner`: an original New
    /// requires lifecycle context even while its execution premise is
    /// unavailable. Keep that failure in the claim for its consumer; neither
    /// membership nor this question grants construction permission.
    pub(in crate::mir::normal_callable_semantic_package) fn has_owner_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        self.local
            .borrow()
            .keys()
            .chain(self.result.borrow().keys())
            .any(|site| site.owner() == owner)
    }

    /// Every unacquired claim core, local claims first and then return-position
    /// claims; each appears once and nothing is merged.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn visit_cores_v1<
        E,
    >(
        &self,
        mut visit: impl FnMut(&OrdinaryNewClaimCoreV1) -> Result<(), E>,
    ) -> Result<(), E> {
        for claim in self.local.borrow().values() {
            visit(&claim.core)?;
        }
        for claim in self.result.borrow().values() {
            visit(&claim.core)?;
        }
        Ok(())
    }

    /// Every unacquired return-position claim, in site order.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn visit_results_v1(
        &self,
        visit: impl FnMut(&OrdinaryNewResultClaimV1),
    ) {
        self.result.borrow().values().for_each(visit);
    }

    /// The first unacquired local claim (in site order) that `pick` accepts.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn with_first_local_v1<
        T,
    >(
        &self,
        mut pick: impl FnMut(&OrdinaryNewAdmissionClaimV1) -> bool,
        read: impl FnOnce(Option<&OrdinaryNewAdmissionClaimV1>) -> T,
    ) -> T {
        read(self.local.borrow().values().find(|claim| pick(claim)))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn with_local_v1<
        T,
    >(
        &self,
        site: &OwnedExprSiteV1,
        read: impl FnOnce(Option<&OrdinaryNewAdmissionClaimV1>) -> T,
    ) -> T {
        read(self.local.borrow().get(site))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn with_result_v1<
        T,
    >(
        &self,
        site: &OwnedExprSiteV1,
        read: impl FnOnce(Option<&OrdinaryNewResultClaimV1>) -> T,
    ) -> T {
        read(self.result.borrow().get(site))
    }

    /// The one take of the local claim at `site`. `None` when no row awaits;
    /// otherwise `accept` checks the row and records its pending commit, and
    /// only then is the row removed. A refused take keeps the row.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn take_local_v1<
        E,
    >(
        &self,
        site: &OwnedExprSiteV1,
        accept: impl FnOnce(&OrdinaryNewAdmissionClaimV1) -> Result<(), E>,
    ) -> Option<Result<OrdinaryNewAdmissionClaimV1, E>> {
        take(&self.local, site, accept)
    }

    /// The one take of the return-position claim at `site`, as `take_local_v1`.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn take_result_v1<
        E,
    >(
        &self,
        site: &OwnedExprSiteV1,
        accept: impl FnOnce(&OrdinaryNewResultClaimV1) -> Result<(), E>,
    ) -> Option<Result<OrdinaryNewResultClaimV1, E>> {
        take(&self.result, site, accept)
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn local_for_test(
        &self,
    ) -> std::cell::Ref<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewAdmissionClaimV1>> {
        self.local.borrow()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn result_for_test(
        &self,
    ) -> std::cell::Ref<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewResultClaimV1>> {
        self.result.borrow()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn result_mut_for_test(
        &self,
    ) -> std::cell::RefMut<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewResultClaimV1>> {
        self.result.borrow_mut()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn local_mut_for_test(
        &self,
    ) -> std::cell::RefMut<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewAdmissionClaimV1>> {
        self.local.borrow_mut()
    }
}

fn take<C, E>(
    rows: &RefCell<BTreeMap<OwnedExprSiteV1, C>>,
    site: &OwnedExprSiteV1,
    accept: impl FnOnce(&C) -> Result<(), E>,
) -> Option<Result<C, E>> {
    let available = rows.borrow();
    let claim = available.get(site)?;
    if let Err(error) = accept(claim) {
        return Some(Err(error));
    }
    drop(available);
    Some(Ok(rows
        .borrow_mut()
        .remove(site)
        .expect("claim remained present after the checked lookup")))
}
