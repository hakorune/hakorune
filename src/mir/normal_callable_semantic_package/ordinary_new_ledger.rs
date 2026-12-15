//! Construction, affine takes and root identity access for the New ledger.
use super::*;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::CallRouteTableV1;

use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;

trait NewClaimTakeV1 {
    const MISSING: Option<OrdinaryNewClaimTakeErrorV1>;
    const RESULT_SITE: bool;
    fn core(&self) -> &OrdinaryNewClaimCoreV1;
    fn prior_homes(
        &self,
        site: &OwnedExprSiteV1,
        occupied: bool,
    ) -> Result<&[LiveHomeV1], OrdinaryNewClaimTakeErrorV1>;
    fn pending(
        &self,
        site: &OwnedExprSiteV1,
        birth_target: Option<CanonicalSameModuleCallableKeyV1>,
        birth_abi: Option<BirthAbiHandoffV1>,
    ) -> local_commit::LocalCommitV1;
}

impl NewClaimTakeV1 for OrdinaryNewAdmissionClaimV1 {
    const MISSING: Option<OrdinaryNewClaimTakeErrorV1> = Some(OrdinaryNewClaimTakeErrorV1::Unavailable);

    const RESULT_SITE: bool = false;

    fn core(&self) -> &OrdinaryNewClaimCoreV1 {
        &self.core
    }

    fn prior_homes(
        &self,
        site: &OwnedExprSiteV1,
        _occupied: bool,
    ) -> Result<&[LiveHomeV1], OrdinaryNewClaimTakeErrorV1> {
        let Ok(prefix) = &self.home_prefix else {
            return Ok(&[]);
        };
        if prefix.destination() != self.destination || prefix.required_unwind() != site {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        Ok(prefix.prior_homes())
    }

    fn pending(
        &self,
        _site: &OwnedExprSiteV1,
        birth_target: Option<CanonicalSameModuleCallableKeyV1>,
        birth_abi: Option<BirthAbiHandoffV1>,
    ) -> local_commit::LocalCommitV1 {
        local_commit::LocalCommitV1::Ordinary(local_commit::NewLocalCommitV1::pending(
            self.destination,
            self.declaration.clone(),
            self.home_prefix.clone(),
            self.core.box_source().clone(),
            self.core.construction.clone(),
            self.core.construction_source.clone(),
            self.core.allocation_execution.clone(),
            self.core.object,
            self.core.destruction,
            birth_target,
            birth_abi,
            self.core.argument_rows.clone(),
            self.core.children.clone(),
        ))
    }
}

impl NewClaimTakeV1 for OrdinaryNewResultClaimV1 {
    const MISSING: Option<OrdinaryNewClaimTakeErrorV1> = None;

    const RESULT_SITE: bool = true;

    fn core(&self) -> &OrdinaryNewClaimCoreV1 {
        &self.core
    }

    fn prior_homes(
        &self,
        site: &OwnedExprSiteV1,
        occupied: bool,
    ) -> Result<&[LiveHomeV1], OrdinaryNewClaimTakeErrorV1> {
        if occupied {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        let Ok(prefix) = &self.home_prefix else {
            return Ok(&[]);
        };
        if prefix.required_unwind() != site {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        Ok(prefix.prior_homes())
    }

    fn pending(
        &self,
        site: &OwnedExprSiteV1,
        birth_target: Option<CanonicalSameModuleCallableKeyV1>,
        birth_abi: Option<BirthAbiHandoffV1>,
    ) -> local_commit::LocalCommitV1 {
        local_commit::LocalCommitV1::Result(local_commit::NewResultCommitV1::pending(
            site.clone(),
            self.core.arity(),
            self.home_prefix.clone(),
            self.core.box_source().clone(),
            self.core.construction.clone(),
            self.core.object,
            self.core.destruction,
            birth_target,
            birth_abi,
            self.core.argument_rows.clone(),
            self.core.children.clone(),
        ))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn require_borrowed_formal_ingress_v1(
        &self,
        missing: impl FnOnce() -> String,
    ) -> Result<&lexical_instance_call::PreparedBorrowedFormalIngressV1, String> {
        self.borrowed_formal_source
            .as_ref()
            .ok_or_else(missing)?
            .as_ref()
            .map_err(Clone::clone)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn borrowed_formal_ingress_v1(
        &self,
    ) -> Option<&lexical_instance_call::PreparedBorrowedFormalIngressV1> {
        self.borrowed_formal_source.as_ref()?.as_ref().ok()
    }

    /// An original New requires lifecycle context even while its execution
    /// premise is unavailable. Keep that failure in the claim for its consumer;
    /// neither membership nor this query grants construction permission.
    pub(in crate::mir::normal_callable_semantic_package) fn requires_new_context_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        self.claims
            .borrow()
            .keys()
            .chain(self.result_claims.borrow().keys())
            .any(|site| site.owner() == owner)
    }


    // Catch an unrepresentable declared Text parameter before lowering asks
    // for a Text ABI frame. Use only calls selected for Dynamic execution.
    pub(in crate::mir::normal_callable_semantic_package) fn unpublishable_dynamic_text_parameter_v1<'a>(
        &self,
        selected: &'a super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1,
        contracts: &super::super::model::OwnedCallableParameterContractsV1,
    ) -> Option<&'a hakorune_mir_defs::CanonicalSameModuleCallableKeyV1> {
        use crate::mir::builder::SelectedNormalCallableKeyV1;
        use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;

        let selectors: BTreeSet<_> = self
            .borrowed_formal_actuals
            .values()
            .filter_map(|row| row.as_ref().ok()?.selected_dynamic_member_v1())
            .collect();
        selected.declared_instance_keys().iter().find(|key| {
            if !selectors.contains(&(key.name(), key.arity())) {
                return false;
            }
            let selected_key = SelectedNormalCallableKeyV1::Cataloged((*key).clone());
            selected.batch_slot(&selected_key).is_some_and(|slot| {
                contracts.iter().any(|contract| {
                    contract.batch_slot == slot && contract.parameters.iter().any(|parameter| {
                        matches!(parameter.kind, CallableParameterContractKindV1::ExactText(_))
                            && parameter.dynamic_dispatch_wire_kind_v1().is_none()
                    })
                })
            })
        })
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn original_parameter_contracts_v1(
        &self,
    ) -> &Rc<super::super::model::OwnedCallableParameterContractsV1> {
        &self.original_parameter_contracts
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn requires_map_lifecycle_consumer(
        &self,
    ) -> bool {
        fn carries_map(
            flow: &crate::mir::resolved_semantics::home_new_prefix::RootHomeFlow,
        ) -> bool {
            !flow.maps().is_empty()
                || flow.local_calls().iter().any(|call| {
                    call.result()
                    == crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Map
                })
        }
        let indexed = self.completion_index.values().any(|row| {
            row.as_ref()
                .ok()
                .and_then(|completion| completion.cleanup().root_flow())
                .is_some_and(carries_map)
        });
        indexed
            || self
                .root_completion
                .as_ref()
                .and_then(|row| row.as_ref().ok())
                .and_then(|completion| completion.cleanup().root_flow())
                .is_some_and(carries_map)
    }
    #[cfg(test)]
    #[track_caller]
    pub(in crate::mir::normal_callable_semantic_package) fn ingress_for_test(
        &self,
    ) -> &lexical_instance_call::PreparedBorrowedFormalIngressV1 {
        self.expect_ingress_for_test("borrowed formal source selected", "borrowed formal ingress prepared")
    }

    #[cfg(test)]
    #[track_caller]
    pub(in crate::mir::normal_callable_semantic_package) fn expect_ingress_for_test(
        &self,
        selected: &str,
        prepared: &str,
    ) -> &lexical_instance_call::PreparedBorrowedFormalIngressV1 {
        self.borrowed_formal_source
            .as_ref()
            .expect(selected)
            .as_ref()
            .expect(prepared)
    }

    #[cfg(test)]
    #[track_caller]
    pub(in crate::mir::normal_callable_semantic_package) fn ingress_mut_for_test(
        &mut self,
    ) -> &mut lexical_instance_call::PreparedBorrowedFormalIngressV1 {
        self.borrowed_formal_source
            .as_mut()
            .expect("borrowed formal source selected")
            .as_mut()
            .expect("borrowed formal ingress prepared")
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn root_completion_for_test(
        &self,
    ) -> &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1 {
        self.root_completion
            .as_ref()
            .expect("selected root")
            .as_ref()
            .expect("verified completion")
            .as_ref()
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn pending_claims_for_test(
        &self,
    ) -> std::cell::Ref<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewAdmissionClaimV1>> {
        self.claims.borrow()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn pending_result_claims_for_test(
        &self,
    ) -> std::cell::Ref<'_, BTreeMap<OwnedExprSiteV1, OrdinaryNewResultClaimV1>> {
        self.result_claims.borrow()
    }

    /// The sealed `ArrayBox` element-integer census for one box — the
    /// canonical fields whose whole-Box write inventory proved integer
    /// stores. Missing/empty means unproven; consumers see no row at all.
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn array_i64_fields_for_test(
        &self,
        box_name: &str,
    ) -> usize {
        self.array_i64_fields.get(box_name).map_or(0, BTreeSet::len)
    }

    /// The per-owner borrowed-return source proofs folded to their i64
    /// outcome: `Ok(())` is a sealed i64 return source, `Err` is the
    /// named unavailability the proof recorded. Owners outside the armed
    /// call graph carry no row at all.
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn borrowed_i64_results_for_test(
        &self,
    ) -> Vec<(
        crate::mir::resolved_semantics::FunctionOwnerIdV1,
        Result<(), String>,
    )> {
        self.borrowed_i64_results
            .iter()
            .map(|(owner, row)| {
                (
                    *owner,
                    row.as_ref()
                        .map_err(Clone::clone)
                        .and_then(|proof| proof.require_source_i64_v1()),
                )
            })
            .collect()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn local_commit_complete_for_test(
        &self,
        site: &OwnedExprSiteV1,
    ) -> bool {
        self.local_commits
            .borrow()
            .get(site)
            .is_some_and(|row| row.is_complete())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn issue(
        claims: Box<[OrdinaryNewAdmissionClaimV1]>,
        result_claims: Box<[OrdinaryNewResultClaimV1]>,
        ordinary_box_names: Box<[Box<str>]>,
        original_parameter_contracts: Rc<super::super::model::OwnedCallableParameterContractsV1>,
    ) -> Self {
        Self {
            claims: RefCell::new(
                claims
                    .into_vec()
                    .into_iter()
                    .map(|claim| (claim.core().site().clone(), claim))
                    .collect(),
            ),
            result_claims: RefCell::new(
                result_claims
                    .into_vec()
                    .into_iter()
                    .map(|claim| (claim.core.site.clone(), claim))
                    .collect(),
            ),
            ordinary_box_names,
            original_object_sources: None,
            original_parameter_contracts,
            original_instance_input_issuance: std::cell::OnceCell::new(),
            array_holder_lifecycles: RefCell::new(BTreeMap::new()),
            external_home_ends: Default::default(),
            external_call_emissions: Default::default(),
            local_commits: RefCell::new(BTreeMap::new()),
            root_validation: RefCell::new(local_commit::RootNewValidation::Unregistered),
            main_arguments: RefCell::new(None),
            child_physical_validation: RefCell::new(BTreeMap::new()),
            exit_ownership_rows: RefCell::new(BTreeMap::new()),
            root_exits: RefCell::new(BTreeMap::new()),
            branch_text_phis: RefCell::new(BTreeMap::new()),
            branch_dynamic_phis: RefCell::new(BTreeMap::new()),
            lexical_cleanup: RefCell::new(BTreeMap::new()),
            loop_return_text_ends: RefCell::new(BTreeMap::new()),
            loop_call_text_ends: RefCell::new(BTreeMap::new()),
            root_local_call_bindings: RefCell::new(BTreeMap::new()),
            loop_cond_after_roles: RefCell::new(BTreeMap::new()),
            lifecycle_local_call_sites: RefCell::new(CallRouteTableV1::default()),
            map_read_bindings: RefCell::new(BTreeMap::new()),
            root_instance_calls: RefCell::new(BTreeMap::new()),
            lexical_source_targets: None,
            source_dynamic_member_calls: None,
            borrowed_formal_source: None,
            selected_loop_products: BTreeMap::new(),
            borrowed_static_source_sites: None,
            borrowed_formal_actuals: BTreeMap::new(),
            borrowed_i64_results: lexical_instance_call::BorrowedResultCohortV1::default(),
            borrowed_entry_values: RefCell::new(BTreeMap::new()),
            physical_validation_scope: RefCell::new(None),
            branch_source_scope: RefCell::new(None),
            scalar_operation_appends: RefCell::new(BTreeMap::new()),
            null_comparison_emissions: RefCell::new(BTreeMap::new()),
            scalar_operation_consumers: RefCell::new(BTreeMap::new()),
            lexical_instance_calls: RefCell::new(BTreeMap::new()),
            root_instance_call_expected: RefCell::new(BTreeSet::new()),
            argument_field_reads: RefCell::new(BTreeMap::new()),
            local_field_reads: RefCell::new(BTreeMap::new()),
            birth_abi_handoffs: RefCell::new(BTreeMap::new()),
            birth_site_index: RefCell::new(BTreeMap::new()),
            provider_births: RefCell::new(Vec::new()),
            field_write_claims: field_write_claim::OrdinaryNewFieldWriteClaimsV1::default(),
            owned_field_children: BTreeMap::new(),
            callable_result_classes: result_class_claim::OrdinaryNewResultClassClaimsV1::new(),
            array_i64_fields: BTreeMap::new(),
            receiver_call_observations: BTreeMap::new(),
            terminal_relation: Rc::new(BTreeMap::new()),
            terminal_relation_index: BTreeMap::new(),
            normal_return_dispositions: None,
            terminal_scalar_literal_value: RefCell::new(BTreeMap::new()),
            terminal_scalar_literal_values: RefCell::new(BTreeMap::new()),
            root_completion: None,
            completion_index: BTreeMap::new(),
            main_arguments_source: None,
            app_main_identity: None,
            app_main_catalog_key: None,
        }
    }

    pub(crate) fn retain_source_dynamic_member_calls_v1(
        &mut self,
        calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    ) -> Result<(), &'static str> {
        if self.source_dynamic_member_calls.is_some() {
            return Err("Dynamic source-call catalog already retained");
        }
        let mut seen = BTreeSet::new();
        if calls
            .iter()
            .any(|call| !seen.insert((call.owner(), call.call_site().clone())))
        {
            return Err("duplicate Dynamic source-call site");
        }
        self.source_dynamic_member_calls = Some(calls.to_vec().into_boxed_slice());
        Ok(())
    }

    pub(in crate::mir) fn source_dynamic_member_call_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Result<
        Option<crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1>,
        &'static str,
    > {
        let Some(calls) = self.source_dynamic_member_calls.as_deref() else {
            return Ok(None);
        };
        let mut matches = calls
            .iter()
            .filter(|call| call.owner() == owner && call.call_site() == site);
        let Some(call) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err("duplicate Dynamic source-call owner/site");
        }
        Ok(Some(call.clone()))
    }

    pub(crate) fn try_take(
        &self,
        site: &OwnedExprSiteV1,
        class: &str,
        arity: usize,
    ) -> Result<Option<OrdinaryNewAdmissionClaimV1>, OrdinaryNewClaimTakeErrorV1> {
        self.take_claim(site, class, arity, &self.claims)
    }

    /// Whether the callee's result-position claim either still awaits
    /// take or already committed — the co-seal coverage arm for a
    /// `Construction` call result uses it as the transfer proof. The
    /// claim row itself stays affine; this peek consumes nothing.
    pub(crate) fn result_transfer_proven(&self, site: &OwnedExprSiteV1) -> bool {
        self.result_claims.borrow().contains_key(site) || self.has_result_new_commit(site)
    }

    pub(crate) fn has_pending_local_new_v1(&self, site: &OwnedExprSiteV1) -> bool {
        self.claims.borrow().contains_key(site)
    }

    pub(crate) fn has_local_new_commit_v1(&self, site: &OwnedExprSiteV1) -> bool {
        matches!(self.local_commits.borrow().get(site), Some(local_commit::LocalCommitV1::Ordinary(_)))
    }

    pub(crate) fn binding_write_destination_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Option<(BindingRefV1, SourceExprSiteV1)> {
        if let Some(claim) = self.claims.borrow().get(site) {
            let target = claim.home_prefix.as_ref().ok()?.replacement()?.target.clone();
            return Some((claim.destination, target));
        }
        let write = self.plugin_call_v1(site.owner(), site.site())?.0.write.as_ref()?;
        Some((write.binding, write.target.clone()?))
    }

    /// Whether a taken return-position commit row exists at this exact
    /// site. Used by the caller's completion-forwarding gate — a `Value`
    /// segment is shared by assignment/print/nowait children that hold no
    /// claim, so shape alone cannot decide.
    pub(crate) fn has_result_new_commit(&self, site: &OwnedExprSiteV1) -> bool {
        matches!(
            self.local_commits.borrow().get(site),
            Some(local_commit::LocalCommitV1::Result(_))
        )
    }

    /// Affine take of a return-position claim. Absence is `Ok(None)` —
    /// non-return `new` positions and uncovered classes stay outside this
    /// lane and keep their existing terminal.
    pub(crate) fn try_take_result(
        &self,
        site: &OwnedExprSiteV1,
        class: &str,
        arity: usize,
    ) -> Result<Option<OrdinaryNewResultClaimV1>, OrdinaryNewClaimTakeErrorV1> {
        self.take_claim(site, class, arity, &self.result_claims)
    }

    fn take_claim<C: NewClaimTakeV1>(
        &self,
        site: &OwnedExprSiteV1,
        class: &str,
        arity: usize,
        claims: &RefCell<BTreeMap<OwnedExprSiteV1, C>>,
    ) -> Result<Option<C>, OrdinaryNewClaimTakeErrorV1> {
        if !self
            .ordinary_box_names
            .iter()
            .any(|name| name.as_ref() == class)
        {
            return Ok(None);
        }
        let available = claims.borrow();
        let Some(claim) = available.get(site) else {
            return C::MISSING.map_or(Ok(None), Err);
        };
        let core = claim.core();
        if core.class() != class
            || core.arity() != arity
            || C::RESULT_SITE && (core.site() != site || core.class() != core.box_source().name())
        {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        let commits = self.local_commits.borrow();
        if claim
            .prior_homes(site, C::RESULT_SITE && commits.contains_key(site))?
            .iter()
            .any(|binding| {
                self.source_home_installed_v1(&commits, binding)
                    .map_or(true, |ready| !ready)
            })
        {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        let birth_target = match &core.constructor {
            OrdinaryNewConstructorDispositionV1::NoBirthZero => None,
            OrdinaryNewConstructorDispositionV1::Birth(recipe) => Some(recipe.target_ref().clone()),
        };
        let birth_abi = self.birth_abi_handoffs.borrow_mut().remove(site);
        if birth_abi.as_ref().map(BirthAbiHandoffV1::target) != birth_target.as_ref() {
            return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
        }
        drop(commits);
        self.local_commits.borrow_mut().insert(
            site.clone(),
            claim.pending(site, birth_target, birth_abi),
        );
        drop(available);
        Ok(Some(
            claims.borrow_mut().remove(site)
                .expect("claim remained present after the checked lookup"),
        ))
    }

    /// Affine take of a verified `Birth` recipe for a non-`[Body,
    /// Initializer]` `new` site.  The index admits no destination or lifecycle
    /// authority; a missing entry is `Ok(None)` and leaves the caller's
    /// existing terminal unchanged.
    pub(crate) fn take_birth_site_recipe(
        &self,
        site: &OwnedExprSiteV1,
        class: &str,
        arity: usize,
    ) -> Result<
        Option<(VerifiedOrdinaryNewBirthRecipeV1, BirthAbiHandoffV1)>,
        OrdinaryNewClaimTakeErrorV1,
    > {
        {
            let index = self.birth_site_index.borrow();
            let Some((recipe, _)) = index.get(site) else {
                return Ok(None);
            };
            if recipe.target_ref().owner() != class
                || usize::try_from(recipe.target_ref().arity()).ok() != Some(arity)
            {
                return Err(OrdinaryNewClaimTakeErrorV1::Mismatch);
            }
        }
        Ok(Some(
            self.birth_site_index
                .borrow_mut()
                .remove(site)
                .expect("birth-site recipe remained present after the checked lookup"),
        ))
    }

    /// The sealed owned-field inventory of one canonical object. Rows
    /// exist for admitted owned-disposition objects and for nested
    /// `OwnedArrayFieldsNoHook` provider children sealed through their
    /// parent claims; `Some(None)` marks an owned object whose residences
    /// stayed unproven — consumers must not release its slots as owned.
    pub(crate) fn owned_field_children_for(
        &self,
        object: hakorune_mir_defs::CanonicalObjectIdV1,
    ) -> Option<Option<&[OwnedFieldChildV1]>> {
        self.owned_field_children
            .get(&object)
            .map(|children| children.as_deref())
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn field_write_sources_for_test(
        &self,
    ) -> &[field_write_claim::ObservedFieldWriteV1] {
        self.field_write_claims.writes()
    }

    #[cfg(test)]
    /// Original field/writer/constructor correspondence, without a value-class
    /// or execution grant. Numeric preservation must close every writer later.
    pub(crate) fn field_value_source(
        &self,
        class: &str,
        field: &str,
    ) -> Option<
        &Result<
            Rc<field_write_claim::DeclaredFieldValueSourceV1>,
            field_write_claim::FieldValueSourceIssueV1,
        >,
    > {
        self.field_write_claims.value_source(class, field)
    }

    /// Result-class provenance for one selected callable: the agreed `new`
    /// class constructed by every `return`, when the body cannot exit
    /// normally without executing one. A `NullableObject` claim is never
    /// returned here — Handle/lifecycle consumers only see definite object
    /// results, so a callable that can `return null` stays unclaimed for
    /// owned-result purposes.
    pub(crate) fn callable_result_class(
        &self,
        key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    ) -> Option<&str> {
        match self.callable_result_classes.get(key) {
            Some(result_class_claim::OrdinaryNewResultClassV1::Object(class)) => {
                Some(class.as_ref())
            }
            _ => None,
        }
    }

    /// The live-arm class of a `NullableObject` result claim — the box the
    /// non-`Void` exit constructs. `Object` claims and unclaimed callables
    /// answer `None`; consumers of the checked-release lane read only this.
    pub(crate) fn nullable_result_class(
        &self,
        key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    ) -> Option<&str> {
        match self.callable_result_classes.get(key) {
            Some(result_class_claim::OrdinaryNewResultClassV1::NullableObject(class)) => {
                Some(class.as_ref())
            }
            _ => None,
        }
    }

    /// Consumes no source product: it only checks that the selected emitter is
    /// at the exact Completion-backed bare-return site already retained here.
    pub(crate) fn prepare_terminal_unit_return(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Result<bool, String> {
        if self.root_owner() != Some(owner) && self.unit_completion_source_v1(owner)?.is_none() {
            return Ok(false);
        }
        let stmt_site = SourceStmtSiteV1::from_node(site.clone());
        let Some(TerminalRelationV1::Unit(relation)) =
            self.terminal_relation_for_owner_at(owner, &stmt_site)
        else {
            return Ok(false);
        };
        let Some(completion) = self.completion_for_owner(owner) else {
            return Err(
                "[freeze:contract][ordinary-new/unit-return-completion-missing]".to_owned(),
            );
        };
        if relation.owner() != owner
            || completion.owner() != owner
            || !completion.explicit_sites().contains(&stmt_site)
        {
            return Err("[freeze:contract][ordinary-new/unit-return-source-drift]".to_owned());
        }
        Ok(true)
    }

    /// Retain the same co-sealed Main key alongside its declaration identity.
    /// Result Facts must not be selected by a callee key or by a class scan.
    pub(in crate::mir::normal_callable_semantic_package) fn retain_app_main_source_v1(
        &mut self,
        source: Option<&crate::mir::builder::AppMainCatalogCoSealV1>,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        contracts: &super::super::model::OwnedCallableParameterContractsV1,
    ) -> Result<(), OrdinaryNewCoSealIssueV1> {
        self.main_arguments_source =
            lexical_instance_call::borrow_app_main_source_v1(batch, source)?
                .map(|loan| loan.arguments_source_v1(batch, contracts))
                .transpose()
                .map_err(|reason| OrdinaryNewCoSealIssueV1::CompletionIndexRetention { reason })?;
        self.app_main_identity = source.map(|main| main.parser_identity().clone());
        self.app_main_catalog_key = source.map(|main| main.catalog_key().clone());
        Ok(())
    }

    pub(crate) fn register_app_main_root(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        identity: &crate::parser::CallableDeclarationIdentityV1,
    ) -> Result<(), String> {
        let Some(expected) = self.app_main_identity.as_ref() else {
            return Err("[freeze:contract][ordinary-new/app-main-identity-missing]".to_owned());
        };
        if !expected.same_as(identity) {
            return Err("[freeze:contract][ordinary-new/app-main-identity-mismatch]".to_owned());
        }
        self.register_new_root(owner)
    }

    /// Whether this declaration identity is the co-sealed App Main. The
    /// same-source dependency harness uses it to skip root registration
    /// for non-main owners — `register_new_root` would reject them
    /// against the root completion anyway.
    #[cfg(test)]
    pub(crate) fn is_app_main_identity(
        &self,
        identity: &crate::parser::CallableDeclarationIdentityV1,
    ) -> bool {
        self.app_main_identity
            .as_ref()
            .is_some_and(|expected| expected.same_as(identity))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    #[cfg(test)]
    /// Passive caller-branded return origins; never a Home or emission capability.
    pub(in crate::mir::normal_callable_semantic_package) fn callable_result_origins(
        &self,
        key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    ) -> Option<&[result_class_claim::ResultExitOriginV1]> {
        self.callable_result_classes.outcomes(key)
    }
}
