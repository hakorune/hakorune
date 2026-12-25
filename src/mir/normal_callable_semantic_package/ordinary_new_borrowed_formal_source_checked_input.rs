//! Source-only checked-input closure for formals forwarded to Static callees.
//! A forwarded carrier stays tagged; this never proves its payload is I64.
use super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1 as Use;
use super::*;

impl PreparedBorrowedFormalIngressV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn original_formal_uses_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<&Rc<OriginalFormalUseSourceV1>, String> {
        if !self.corroborated_original_v1() {
            return Err(freeze("borrowed-use/original-census-drift"));
        }
        let originals = self
            .original_formal_seeds
            .original_uses
            .as_ref()
            .ok_or_else(|| freeze("borrowed-use/original-source-unjoined"))?;
        if originals.keys().copied().collect::<BTreeSet<_>>()
            != self.original_formal_seeds.original_use_owners
            || !self
                .source_incoming
                .source_registered_owners_v1()
                .contains(&owner)
        {
            return Err(freeze("borrowed-use/original-owner-coverage"));
        }
        originals
            .get(&owner)
            .ok_or_else(|| freeze("borrowed-use/original-owner-missing"))
    }
    /// A declaration with no retained entrance source has nothing to compare.
    pub(in crate::mir::normal_callable_semantic_package) fn corroborates_planned_return_v1(
        &self,
        owner: FunctionOwnerIdV1,
        body: Option<&crate::mir::callable_result_representation::NormalCarrierResultPlanV1>,
    ) -> bool {
        self.original_formal_seeds.original_uses.as_ref()
            .and_then(|originals| originals.get(&owner))
            .is_none_or(|original| original.corroborates_planned_return_v1(owner, body))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn original_formal_read_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        formal: BindingRefV1,
    ) -> Result<OriginalFormalReadLoanV1, String> {
        self.original_formal_uses_v1(owner)?
            .lend_read(site, binding, formal)
            .ok_or_else(|| freeze("borrowed-use/original-read-unproved"))
    }
}

impl PreparedBorrowedFormalIngressV1 {
    /// Whether the declaration alone owns this entry's borrowed formals. Zero
    /// calls is a census answer; a missing census row is refused, and a call
    /// that exists is never replaced by this answer.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn declaration_only_entry_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<bool, String> {
        if !self.source_only_definitions.contains_key(&owner) {
            return Ok(false);
        }
        if self.dynamic_provider_owners.contains(&owner) {
            return self.source_incoming.project_declaration_v1(owner)
                .map(|rows| rows.is_empty())
                .map_err(|issue| format!("{}: {issue:?}", freeze("borrowed-declaration/incoming")));
        }
        // Annotated formals keep their own contract. A module without AppMain
        // keeps no source image for physical entry checks, and generated
        // instance methods issue no source terminals.
        if self.app_main_owner.is_none() || !self.original_formal_uses_v1(owner)?.is_unannotated_static_method_v1()
            || self.source_incoming.has_original_call_to_v1(owner)
        {
            return Ok(false);
        }
        if self.source_incoming.lost_source_census_v1(owner) {
            return Err(freeze("borrowed-declaration/incoming-census-missing"));
        }
        Ok(self.source_incoming.has_completed_empty_source_v1(owner))
    }

    /// An undrafted declaration whose every caller is never entered gets no
    /// borrowed entrance itself, so its reads have none to stand on.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn only_unentered_callers_v1(
        &self,
        owner: FunctionOwnerIdV1,
        seen: &mut std::collections::BTreeSet<FunctionOwnerIdV1>,
    ) -> Result<bool, String> {
        if self.app_main_owner.is_none()
            || self.definitions.contains_key(&owner) || self.source_only_definitions.contains_key(&owner) {
            return Ok(false);
        }
        seen.insert(owner);
        let callers = self.source_incoming.callers_of_v1(owner);
        for &caller in &callers {
            // A caller the completed census shows nobody calls is never entered.
            if !seen.contains(&caller) && !self.declaration_only_entry_v1(caller)?
                && !(self.app_main_owner != Some(caller) && self.source_incoming.has_completed_empty_source_v1(caller))
                && !self.only_unentered_callers_v1(caller, seen)? {
                return Ok(false);
            }
        }
        Ok(!callers.is_empty())
    }

    /// A prewalk obligation only: the executable input finisher must
    /// corroborate every original slot before this check grants an I64 read.
    pub(in crate::mir::normal_callable_semantic_package) fn requires_carrier_integer_check_v1(&self, formal: BindingRefV1) -> bool {
        self.corroborated_original_v1()
            && self.original_formal_seeds.carrier_inputs.get(&formal) == Some(&true)
    }

    /// Conditional Normal-use requirement, not an Integer classification or
    /// entry/transport grant for any incoming actual.
    pub(in crate::mir::normal_callable_semantic_package) fn checked_static_input(
        &self,
        formal: BindingRefV1,
    ) -> bool {
        self.checked_static_inputs.contains(&formal)
    }
}

pub(super) fn issue_checked_static_inputs_v1(
    contracts: &OwnedCallableParameterContractsV1,
    definitions: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    static_arguments: &BTreeMap<
        (OwnedExprSiteV1, u32),
        super::borrowed_static_argument::StaticArgumentSourceV1,
    >,
) -> Result<BTreeSet<BindingRefV1>, String> {
    // Instance candidates come only from retained Static argument source rows.
    // This lends a conditional Normal-use requirement, never entry/type authority.
    let instance_forwarders: BTreeSet<_> = static_arguments
        .values()
        .map(|argument| argument.formal())
        .collect();
    let formals: BTreeSet<_> = contracts
        .iter()
        .flat_map(|contract| {
            let instance_forwarders = &instance_forwarders;
            contract.parameters.iter().filter(move |parameter| {
                parameter.kind.is_ordinary_borrowed_handle()
                    && (contract.mode == CallableParameterDeclarationModeV1::StaticBoxMethod
                        || (contract.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod
                            && instance_forwarders.contains(&parameter.binding)))
            })
        })
        .map(|parameter| parameter.binding)
        .collect();
    let mut candidates = BTreeMap::<BindingRefV1, (bool, BTreeSet<BindingRefV1>)>::new();
    for formal in &formals {
        let Some(draft) = definitions.get(&formal.owner()) else {
            continue;
        };
        if draft.origins.get(formal) != Some(formal) {
            return Err(freeze("checked-input/formal-origin"));
        }
        let mut checked_use = false;
        let mut forwards = BTreeSet::new();
        let mut covered = true;
        for row in draft.uses.iter().filter(|row| row.formal == *formal) {
            if draft.origins.get(&row.binding) != Some(formal) {
                return Err(freeze("checked-input/use-origin"));
            }
            match &row.kind {
                Use::Copy { .. } => {}
                Use::CompareOperand { .. } => checked_use = true,
                Use::IntegerReturn { guard, .. } => {
                    if !draft.uses.iter().any(|compare| match &compare.kind {
                        Use::CompareOperand { binary, source } => {
                            guard.matches_compare(*formal, binary, source)
                        }
                        _ => false,
                    }) {
                        return Err(freeze("checked-input/return-guard"));
                    }
                }
                Use::AddOperand { .. } | Use::MulOperand { .. } => {}
                Use::UnresolvedArgument { call, ordinal } => {
                    let Some(fact) = static_arguments.get(&(call.clone(), *ordinal)) else {
                        covered = false;
                        break;
                    };
                    if fact.call() != call
                        || fact.ordinal() != *ordinal
                        || fact.use_site() != &row.site
                        || fact.binding() != row.binding
                        || fact.formal() != *formal
                    {
                        return Err(freeze("checked-input/forward-source"));
                    }
                    forwards.insert(fact.target_formal());
                }
                _ => {
                    covered = false;
                    break;
                }
            }
        }
        if covered && (checked_use || !forwards.is_empty()) {
            candidates.insert(*formal, (checked_use, forwards));
        }
    }
    // Least fixed point: a forward-only cycle cannot assert its own check.
    let mut issued = BTreeSet::new();
    loop {
        let before = issued.len();
        for (formal, (checked_use, forwards)) in &candidates {
            if (*checked_use || !forwards.is_empty())
                && forwards.iter().all(|target| issued.contains(target))
            {
                issued.insert(*formal);
            }
        }
        if issued.len() == before {
            break;
        }
    }
    Ok(issued)
}

#[cfg(test)]
mod tests {
    use super::super::borrowed_formal_uses;
    use super::*;

    #[test]
    fn instance_static_forward_closure_requires_retained_source_and_every_use() {
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
            "static box Checked { pick(p) { if p > 0 { return 0 } return 0 } } box Forward { pass(q) { local n = Checked.pick(q) return 0 } } static box Main { main() { local f = new Forward() local n = f.pass(7) return 0 } }",
        ).unwrap();
        let source = package
            .ordinary_new_claim_ledger
            .borrowed_formal_source
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        let formal = package
            .parameter_contracts
            .iter()
            .find(|row| {
                row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod
                    && !row.parameters.is_empty()
            })
            .unwrap()
            .parameters[0]
            .binding;
        let mut definitions = BTreeMap::new();
        for contract in package.parameter_contracts.iter() {
            if contract.parameters.is_empty() {
                continue;
            }
            let draft = package
                .batch()
                .with_lowering_input(contract.batch_slot, |input| {
                    borrowed_formal_uses::draft_borrowed_formal_uses_v1(
                        input,
                        contract,
                        &package.instance_constructors,
                        None,
                    )
                    .unwrap()
                })
                .unwrap();
            definitions.insert(contract.owner, draft);
        }
        let issue = |definitions: &BTreeMap<_, _>, arguments: &BTreeMap<_, _>| {
            issue_checked_static_inputs_v1(&package.parameter_contracts, definitions, arguments)
        };
        assert!(issue(&definitions, &source.static_arguments)
            .unwrap()
            .contains(&formal));
        assert!(
            !issue(&definitions, &BTreeMap::new())
                .unwrap()
                .contains(&formal),
            "no retained forward source means no Instance candidate"
        );
        let saved = definitions.remove(&formal.owner()).unwrap();
        assert!(!issue(&definitions, &source.static_arguments)
            .unwrap()
            .contains(&formal));
        definitions.insert(formal.owner(), saved);

        let draft = definitions.get_mut(&formal.owner()).unwrap();
        let site = draft.uses[0].site.clone();
        let call = source
            .static_arguments
            .values()
            .find(|row| row.formal() == formal)
            .unwrap()
            .call()
            .clone();
        let mut uses = std::mem::take(&mut draft.uses).into_vec();
        uses.push(borrowed_formal_uses::BorrowedFormalUseDraftRowV1 {
            site,
            binding: formal,
            formal,
            kind: Use::UnresolvedArgument {
                call,
                ordinal: u32::MAX,
            },
        });
        draft.uses = uses.into_boxed_slice();
        assert!(
            !issue(&definitions, &source.static_arguments)
                .unwrap()
                .contains(&formal),
            "one uncovered use vetoes the whole conditional closure"
        );
        let draft = definitions.get_mut(&formal.owner()).unwrap();
        let mut uses = std::mem::take(&mut draft.uses).into_vec();
        uses.pop().unwrap();
        draft.uses = uses.into_boxed_slice();
        let target = source
            .static_arguments
            .values()
            .find(|row| row.formal() == formal)
            .unwrap()
            .target_formal();
        let target_uses = std::mem::replace(
            &mut definitions.get_mut(&target.owner()).unwrap().uses,
            Box::new([]),
        );
        assert!(
            !issue(&definitions, &source.static_arguments)
                .unwrap()
                .contains(&formal),
            "a forwarding requirement cannot manufacture its target's check"
        );
        definitions.get_mut(&target.owner()).unwrap().uses = target_uses;
        definitions
            .get_mut(&formal.owner())
            .unwrap()
            .origins
            .remove(&formal);
        assert!(issue(&definitions, &source.static_arguments)
            .unwrap_err()
            .contains("checked-input/formal-origin"));
    }
}
