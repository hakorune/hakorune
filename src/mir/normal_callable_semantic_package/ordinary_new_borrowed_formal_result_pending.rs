//! Original return facts owned by the result stage until strict ingress seals them.
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::BorrowedResultCohortV1;
use super::super::borrowed_formal_uses::{BorrowedFormalUseDraftKindV1, BorrowedFormalUsesDraftV1};
use super::super::source::{
    CallTargetReferenceV1, PreparedSourceCallNeedV1, PreparedSourceNeedsV1, StoredReceiverSourceV1,
};
use super::*;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::container_field_uses::MapFieldPayloadLoansV1;
use crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1;
use crate::mir::resolved_semantics::{
    BindingKindV1, ResolvedAssignmentTargetV1, ResolvedInitializerRelationV1,
    ResolvedMethodCallReceiverSourceV1,
};

#[path = "ordinary_new_borrowed_formal_result_class_loans.rs"]
mod class_loans;
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) use class_loans::collect_observed_forward_identities_v1;

#[path = "ordinary_new_borrowed_mul_result_source.rs"]
pub(super) mod mul_result;

#[path = "ordinary_new_borrowed_field_array_read_source.rs"]
pub(super) mod field_array_read;
use field_array_read::capture_field_array_read;

#[derive(Debug)]
pub(super) enum BorrowedResultSourcePhaseV1 {
    Pending {
        fields: Box<[PendingFieldResultV1]>,
        calls: Box<[PendingCallResultV1]>,
    },
    /// Individual original field/call correspondence checked against ingress;
    /// the whole dependent cohort has not yet been sealed or lent externally.
    IngressVerified,
    SourceSealed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct ForwardIdentityV1 {
    site: OwnedExprSiteV1,
    binding: BindingRefV1,
    source_formal: BindingRefV1,
    call: OwnedExprSiteV1,
    target: CanonicalSameModuleCallableKeyV1,
    ordinal: u32,
    callee_formal: BindingRefV1,
}

impl ForwardIdentityV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn site(&self) -> &OwnedExprSiteV1 {
        &self.site
    }
    pub(in crate::mir::normal_callable_semantic_package) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(in crate::mir::normal_callable_semantic_package) fn source_formal(&self) -> BindingRefV1 {
        self.source_formal
    }
    pub(in crate::mir::normal_callable_semantic_package) fn call(&self) -> &OwnedExprSiteV1 {
        &self.call
    }
    pub(in crate::mir::normal_callable_semantic_package) fn target(
        &self,
    ) -> &CanonicalSameModuleCallableKeyV1 {
        &self.target
    }
    pub(in crate::mir::normal_callable_semantic_package) fn ordinal(&self) -> u32 {
        self.ordinal
    }
    pub(in crate::mir::normal_callable_semantic_package) fn callee_formal(&self) -> BindingRefV1 {
        self.callee_formal
    }
}

#[derive(Debug, Clone)]
pub(super) enum ClassLenderV1 {
    Declared(BindingRefV1),
    Forward(ForwardIdentityV1),
}

#[derive(Debug, Clone)]
pub(super) struct ConditionalClassLoanV1 {
    class: Box<str>,
    lender: ClassLenderV1,
}

#[derive(Debug)]
pub(super) struct ConditionalFieldRequirementV1 {
    class: Box<str>,
    field: hakorune_mir_defs::CanonicalFieldRefV1,
    lender: ClassLenderV1,
}

#[derive(Debug)]
pub(super) struct PendingFieldResultV1 {
    formal: BindingRefV1,
    use_site: OwnedExprSiteV1,
    read_site: OwnedExprSiteV1,
    field_name: Box<str>,
    requirement: Option<ConditionalFieldRequirementV1>,
}

#[derive(Debug)]
enum BorrowedCallResultOriginV1 {
    Direct,
    Local(ResolvedInitializerRelationV1),
}

#[derive(Debug)]
pub(super) struct PendingCallResultV1 {
    return_site: OwnedExprSiteV1,
    origin: BorrowedCallResultOriginV1,
    reference: CallTargetReferenceV1,
    receiver_source: ResolvedMethodCallReceiverSourceV1,
    stored_receiver: Option<StoredReceiverSourceV1>,
}

fn capture_field(
    input: ResolvedOwnerLoweringInputV1<'_>,
    contract: &OwnedCallableParameterContractDeclarationV1,
    draft: &BorrowedFormalUsesDraftV1,
    site: &SourceExprSiteV1,
) -> Option<PendingFieldResultV1> {
    let BodyExpressionShapeV1::FieldAccess { object, field, .. } =
        input.body_shape()?.expression_shape(site)?
    else {
        return None;
    };
    let ResolvedLexicalRefV1::Local(formal) = input.core().variable_ref(object)? else {
        return None;
    };
    if !contract.parameters.iter().any(|row| row.binding == formal) {
        return None;
    }
    let read_site = OwnedExprSiteV1::new(input.owner(), site.clone());
    let mut rows = draft.uses.iter().filter(|row| row.formal == formal
        && matches!(&row.kind, BorrowedFormalUseDraftKindV1::FieldReadOperand { site } if *site == read_site));
    let row = rows.next()?;
    if rows.next().is_some() {
        return None;
    }
    Some(PendingFieldResultV1 {
        formal,
        use_site: row.site.clone(),
        read_site,
        field_name: field.clone(),
        requirement: None,
    })
}


/// Shared original call correspondence for direct forwarding and operand roles.
pub(super) fn exact_call_source_v1<'a>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    call_site: &SourceExprSiteV1,
    needs: &'a [Result<Option<PreparedSourceCallNeedV1>, String>],
) -> Result<Option<(CallTargetReferenceV1, ResolvedMethodCallReceiverSourceV1, &'a PreparedSourceCallNeedV1)>, String> {
    let function = input.core();
    let Some((_, call)) = function
        .method_calls()
        .find(|(actual, _)| *actual == call_site)
    else {
        return Ok(None);
    };
    let owned = OwnedExprSiteV1::new(input.owner(), call_site.clone());
    let mut matching = needs
        .iter()
        .filter_map(|row| row.as_ref().ok()?.as_ref())
        .filter(|row| row.reference().call_site == owned);
    let Some(need) = matching.next() else {
        return Ok(None);
    };
    let reference = need.reference();
    if matching.next().is_some() || !reference.matches_original_call_v1(input, call)
    {
        return Err(freeze("borrowed-result/call-source-identity"));
    }
    Ok(Some((reference, call.receiver(), need)))
}

fn capture_call(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
    needs: &[Result<Option<PreparedSourceCallNeedV1>, String>],
) -> Result<Option<PendingCallResultV1>, String> {
    let function = input.core();
    let (call_site, origin) = if function.method_calls().any(|(actual, _)| actual == site) {
        (site.clone(), BorrowedCallResultOriginV1::Direct)
    } else {
        let Some(ResolvedLexicalRefV1::Local(binding)) = function.variable_ref(site) else {
            return Ok(None);
        };
        if binding.owner() != input.owner()
            || function
                .binding(binding)
                .is_none_or(|row| !matches!(row.kind(), BindingKindV1::Local { .. }))
            || function.assignment_targets().any(|(_, target)| {
                matches!(target,
                ResolvedAssignmentTargetV1::BindingRebind(actual) if *actual == binding)
            })
        {
            return Ok(None);
        }
        let mut rows = function
            .expression_source()
            .initializers()
            .filter(|row| row.binding() == binding);
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some()
            || function.declaration_binding(row.declaration_site()) != Some(binding)
        {
            return Ok(None);
        }
        let Some(call) = row.initializer_site() else {
            return Ok(None);
        };
        (call.clone(), BorrowedCallResultOriginV1::Local(row.clone()))
    };
    let Some((reference, receiver_source, need)) = exact_call_source_v1(input, &call_site, needs)? else { return Ok(None); };
    // A stored local/nested call never enters this direct-return slice.
    if need.stored().is_some() && !matches!(origin, BorrowedCallResultOriginV1::Direct) {
        return Ok(None);
    }
    Ok(Some(PendingCallResultV1 {
        return_site: OwnedExprSiteV1::new(input.owner(), site.clone()),
        origin,
        reference,
        receiver_source,
        stored_receiver: need.stored().cloned(),
    }))
}


fn source_result_pending(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    drafts: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    needs: &[Result<Option<PreparedSourceCallNeedV1>, String>],
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    proven_fields: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    field_candidates: &Rc<composition::FieldCandidatesV1>,
    original: Option<&super::super::borrowed_formal_source::OriginalBorrowedFormalSourceV1>,
    original_return: Option<&original::OriginalReturnSourceLoanV1>,
    field_claims: &super::super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    callable_result_classes: &super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    owner: FunctionOwnerIdV1,
    dynamic_source_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    payloads: &MapFieldPayloadLoansV1<'_>,
) -> Result<BorrowedI64ResultSourceV1, String> {
    let contract = contracts.unique_for_owner(owner,
        || freeze("borrowed-result/source-contract-missing"),
        || freeze("borrowed-result/source-contract-duplicate"),
    )?;
    batch.with_lowering_input(contract.batch_slot, |input| {
        let key = selected.key_for_batch_slot(contract.batch_slot)
            .and_then(|key| match key { crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key) => Some(key), _ => None })
            .ok_or_else(|| freeze("borrowed-result/source-contract-identity"))?;
        if input.owner() != owner || input.core().owner() != owner
            || input.core().declaration_sites().filter(|site| matches!(site, SourceBindingSiteV1::Parameter { .. })).count() != contract.parameters.len()
            || key.namespace() != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
            || key.arity() as usize != contract.parameters.len()
            || !contract.parameters.iter().enumerate().all(|(index, row)|
            row.ordinal as usize == index && row.binding.owner() == owner
            && input.core().declaration_binding(&SourceBindingSiteV1::Parameter { index: row.ordinal }) == Some(row.binding)) {
            return Err(freeze("borrowed-result/source-contract-identity"));
        }
        let sites = input.body_shape().and_then(|shape| super::super::super::verified_value_return_sites(input, shape))
            .filter(|sites| !sites.is_empty()).ok_or_else(|| freeze("borrowed-result/explicit-value-return-missing"))?;
        let draft = drafts.get(&owner);
        let original_return_source = original_return.is_some_and(|original| original.is_value_return_source_v1()
            && original.matches_declaration_v1(owner, contract.batch_slot, &key));
        if draft.is_none() && !zero_parameter_instance_result_owner_v1(contracts, owner)? && !original_return_source {
            return Err(freeze("borrowed-result/source-draft-missing"));
        }
        let mut class = None;
        let mut has_construction = false;
        let mut fields = Vec::new();
        let mut calls = Vec::new();
        let mut multiplications = Vec::new();
        let mut field_array_reads = Vec::new();
        let mut expressions = Vec::new();
        for site in &sites {
            let function = input.core();
            let integer = matches!(function.expression_source().literal(site), Some(ResolvedLiteralSourceV1::Integer(_)));
            let exact = matches!(function.variable_ref(site), Some(ResolvedLexicalRefV1::Local(binding))
                if contract.parameters.iter().any(|row| row.binding == binding
                    && row.kind == CallableParameterContractKindV1::ExactTrivial(ExactTrivialParameterAbiV1::I64)));
            let checked_return = draft.map(|draft| draft.integer_return_at(input, &OwnedExprSiteV1::new(owner, site.clone())))
                .transpose().map_err(|_| freeze("borrowed-result/checked-return-source-identity"))?.flatten().is_some();
            // The checked Return gains I64 only on the Normal edge of its
            // destination check. Dynamic remains the original call's result.
            let checked_dynamic_destination = super::super::source::
                checked_i64_dynamic_destination_v1(input, site, dynamic_source_calls);
            let site_class = if integer || exact || checked_return || checked_dynamic_destination { BorrowedResultClassV1::I64 }
            else if let Some(product) = draft.map(|draft| mul_result::capture_mul_return(input, draft, site)).transpose()?.flatten() {
                multiplications.push(product); BorrowedResultClassV1::I64
            } else if let Some(field) = draft.and_then(|draft| capture_field(input, contract, draft, site)) {
                fields.push(field); BorrowedResultClassV1::I64
            } else if let Some(call) = capture_call(input, site, needs)?.filter(|_| {
                // A retained field-containing Return belongs to its original
                // whole-expression plan, including a stored receiver Call.
                // The direct Call shortcut cannot discharge that field tree.
                original_return.is_none_or(|original| !original.field_plans()
                    .any(|plan| plan.nodes().first().is_some_and(|node| node.site() == site)))
            }) {
                calls.push(call); BorrowedResultClassV1::UnresolvedScalar
            } else if let Some(read) = capture_field_array_read(
                input, contract, site, selected, batch, constructors, proven_fields, original, field_claims, original_return,
            )? { field_array_reads.push(read); BorrowedResultClassV1::I64 }
            else if matches!(function.expression_source().literal(site), Some(ResolvedLiteralSourceV1::Bool(_))) { BorrowedResultClassV1::Bool }
            else if matches!(function.expression_source().literal(site), Some(ResolvedLiteralSourceV1::Null))
                || function.expression_source().construction(site).is_some() { BorrowedResultClassV1::Nullable }
            else {
                let shape = input.body_shape().ok_or_else(|| freeze("borrowed-result/expression-shape"))?;
                let ledger = input.forest().callable_source_ledger(owner).map_err(|_| freeze("borrowed-result/expression-ledger"))?;
                let statement = shape.statements().iter().find(|statement|
                    matches!(statement, crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(value), .. } if value == site))
                    .ok_or_else(|| freeze("borrowed-result/expression-return"))?.site();
                let plan = if let Some(original) = original_return {
                    original.plan(site).cloned().ok_or_else(|| freeze("borrowed-result/original-return-plan-drift"))?
                } else {
                    crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                        &ledger, shape, statement,
                    ).map_err(|_| freeze("borrowed-result/expression-source"))?.ok_or_else(|| freeze("borrowed-result/expression-missing"))?
                };
                let receiver = input.core().bindings().find(|(_, row)| row.kind() == BindingKindV1::Receiver).map(|(binding, _)| binding);
                expressions.push(Rc::new(expression::ResultExpressionSourceV1::prepare(input, plan, key.owner(), receiver,
                    field_candidates.sources(), field_candidates.object_sources(), original, constructors, drafts, contracts, needs, batch, selected, field_claims, callable_result_classes, payloads)));
                BorrowedResultClassV1::UnresolvedScalar
            };
            has_construction |= function.expression_source().construction(site).is_some();
            if site_class != BorrowedResultClassV1::UnresolvedScalar {
                if class.is_some_and(|previous| previous != site_class) { return Err(freeze("borrowed-result/source-class-mixed")); }
                class = Some(site_class);
            }
        }
        let class = class.unwrap_or(BorrowedResultClassV1::UnresolvedScalar);
        if class == BorrowedResultClassV1::Nullable && !has_construction
            && !matches!(callable_result_classes.result_catalog_v1().and_then(|catalog| catalog.kind(key)),
                Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Nullable)) {
            return Err(freeze("borrowed-result/source-not-i64"));
        }
        Ok(BorrowedI64ResultSourceV1 {
            source_facts: Rc::new(BorrowedResultSourceFactsV1 {
                returns: sites.into_iter().map(|site| OwnedExprSiteV1::new(owner, site)).collect(),
                class, fixed_class: class, original_return: original_return.cloned(), expressions: expressions.into_boxed_slice(),
                field_candidates: Some(Rc::clone(field_candidates)), field_component: None,
                parameterless_instance: if zero_parameter_instance_result_owner_v1(contracts, owner)? { Some((owner, contract.batch_slot, key.clone())) } else { None },
                dependencies: Box::new([]), multiplications: multiplications.into_boxed_slice(), field_array_reads: field_array_read::normalize_reads(field_array_reads)?,
            }), contract_corroborated: false,
            phase: BorrowedResultSourcePhaseV1::Pending { fields: fields.into_boxed_slice(), calls: calls.into_boxed_slice() } })
    }).map_err(|_| freeze("borrowed-result/source-loan"))?
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn prepare_pending_results_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    drafts: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    needs: &PreparedSourceNeedsV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    callable_result_classes: &super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    proven_fields: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    original: &Result<super::super::borrowed_formal_source::OriginalBorrowedFormalSourceV1, String>,
    field_claims: &super::super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    original_returns: original::OriginalReturnsV1,
    dynamic_source_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    payloads: &MapFieldPayloadLoansV1<'_>,
) -> BorrowedResultCohortV1 {
    let mut results = BorrowedResultCohortV1::from_original_returns_v1(original_returns);
    results.retain_declared_borrowed_results_v1(batch);
    let needs = match needs {
        Ok(needs) => needs,
        Err(issue) => {
            results.field_candidates = Err(issue.clone());
            results.field_component = Err(issue.clone());
            return results;
        }
    };
    let field_candidates = composition::FieldCandidatesV1::prepare(batch, selected, field_claims, constructors,
        original.as_ref(), drafts, contracts, needs, callable_result_classes, payloads);
    let loans = class_loans::conditional_class_loans_v1(
        batch,
        selected,
        contracts,
        drafts,
        needs,
        callable_result_classes,
    );
    let owners: BTreeSet<_> = drafts.keys().copied().chain(contracts.iter()
        .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod && row.parameters.is_empty())
        .map(|row| row.owner)).chain(results.value_return_owners_v1()).collect();
    // The original From declaration selects its result owner before analysis.
    // Failed/absent borrowed facts must never retry the unqualified scalar lane.
    let scalar_rows = owners
        .iter()
        .filter(|owner| {
            results.declared_borrowed_result_v1(**owner).is_none() && contracts.iter().any(|row| {
                row.owner == **owner
                    && row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod
            })
        })
        .map(|owner| {
            let request = results.original_return_source_v1(owner).map(|source| source.cloned());
            let proof = request.and_then(|request| source_result_pending(
                batch,
                selected,
                contracts,
                drafts,
                needs,
                constructors,
                proven_fields,
                &field_candidates, original.as_ref().ok(), request.as_ref(), field_claims, callable_result_classes,
                *owner, dynamic_source_calls, payloads,
            ))
            .and_then(|mut proof| {
                if let BorrowedResultSourcePhaseV1::Pending { fields, .. } = &mut proof.phase {
                    for row in fields.iter_mut() {
                        if let Some(loan) = loans.get(&row.formal) {
                            if let Some(field) = super::super::super::nullable_result_integer_field(
                                constructors,
                                batch.ordinary_box_coverage(),
                                &loan.class,
                                &row.read_site,
                                &row.field_name,
                            )
                            .map_err(|error| {
                                format!("{}: {error:?}", freeze("borrowed-result/field-authority"))
                            })? {
                                row.requirement = Some(ConditionalFieldRequirementV1 {
                                    class: loan.class.clone(),
                                    field,
                                    lender: loan.lender.clone(),
                                });
                            }
                        }
                    }
                }
                Ok(proof)
            });
            (*owner, proof)
        })
        .collect::<Vec<_>>();
    results.field_candidates = Ok(field_candidates);
    results.field_component = Ok(None);
    for (owner, scalar) in scalar_rows { results.insert(owner, scalar); }
    composition::resolve_pending_source_classes_v1(&mut results);
    results
}

pub(super) fn pending_ready_v1(proof: &BorrowedI64ResultSourceV1) -> bool {
    match &proof.phase {
        BorrowedResultSourcePhaseV1::Pending { fields, .. } => {
            fields.iter().all(|row| row.requirement.is_some())
        }
        BorrowedResultSourcePhaseV1::IngressVerified | BorrowedResultSourcePhaseV1::SourceSealed => true,
    }
}

pub(super) fn dependency_owners_v1(proof: &BorrowedI64ResultSourceV1) -> Vec<FunctionOwnerIdV1> {
    match &proof.phase {
        BorrowedResultSourcePhaseV1::Pending { calls, .. } => {
            calls.iter().map(|row| row.reference.callee_owner).collect()
        }
        BorrowedResultSourcePhaseV1::IngressVerified | BorrowedResultSourcePhaseV1::SourceSealed => proof
            .dependencies
            .iter()
            .map(|row| row.callee_owner())
            .collect(),
    }
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn stored_eligible_v1(
    need: &PreparedSourceCallNeedV1,
    results: &BorrowedResultCohortV1,
    grounded: &BTreeSet<FunctionOwnerIdV1>,
    drafts: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> bool {
    let reference = need.reference();
    grounded.contains(&reference.call_site.owner()) && grounded.contains(&reference.callee_owner)
        && results.get(&reference.call_site.owner()).and_then(|row| row.as_ref().ok()).is_some_and(|proof|
            matches!(proof.class, BorrowedResultClassV1::I64 | BorrowedResultClassV1::Bool)
            && results.get(&reference.callee_owner).and_then(|row| row.as_ref().ok())
                .is_some_and(|callee| callee.class == proof.class)
            && matches!(&proof.phase,
                BorrowedResultSourcePhaseV1::Pending { calls, .. } if calls.iter().any(|row| row.reference == reference
                    && matches!(row.origin, BorrowedCallResultOriginV1::Direct))))
        && class_loans::forward_identities_v1(need, contracts, drafts).is_some_and(|rows| !rows.is_empty())
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn promote_grounded_computed_scalar_sources_v1(
    pending: &BorrowedResultCohortV1,
    needs: &mut PreparedSourceNeedsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> Result<bool, (OwnedExprSiteV1, String)> {
    let Ok(rows) = needs else { return Ok(false); };
    let mut promoted = false;
    let grounded = grounded_source_results_v1(pending);
    for row in rows.iter_mut() {
        let Ok(Some(need)) = row else { continue; };
        if need.owning_object_input_v1().is_some()
            || !matches!(need.result_requirement(), LexicalCallSourceResultRequirementV1::ExistingBorrowedResult)
        {
            continue;
        }
        let reference = need.reference();
        if need.stored().is_some() {
            // Direct Return forwarding keeps its existing result owner.
            // Missing source is not evidence of an independent value use.
            let Ok(Some(caller)) = pending.original_return_source_v1(&reference.call_site.owner())
                else { continue; };
            if caller.directly_returns_call_v1(&reference.call_site)
                || !grounded.contains(&reference.callee_owner) { continue; }
        }
        // Result evidence never selects an input ABI. Strict scalar inputs
        // use their own original contract, not a fabricated borrowed handle.
        if !contracts.iter().any(|contract| contract.owner == reference.callee_owner
            && (contract.has_exact_i64_parameters_v1()
                || contract.parameters.iter().any(|formal| formal.kind.is_ordinary_borrowed_handle()))) {
            continue;
        }
        let Some(original) = pending
            .original_return_source_v1(&reference.callee_owner)
            .map_err(|issue| (reference.call_site.clone(), issue))?
        else {
            continue;
        };
        if !original.is_computed_value_return_source_v1() || !original.matches(&reference) {
            continue;
        }
        let Some(class) = pending.source_value_alternative_for_v1(&reference, original) else {
            continue;
        };
        let class = match class {
            super::borrowed_formal_source::SourceValueAlternativeV1::SignedI64 => BorrowedResultClassV1::I64,
            super::borrowed_formal_source::SourceValueAlternativeV1::Bool => BorrowedResultClassV1::Bool,
            _ => continue,
        };
        if !original.corroborates_scalar_class_v1(class) {
            continue;
        }
        // Preserve the existing strict result owner unless this proven result
        // actually requires the retained readonly source evidence. Merely
        // having scalar parameters must not acquire borrowed membership.
        let borrowed_input = contracts.iter().any(|contract| contract.owner == reference.callee_owner
            && contract.parameters.iter().any(|formal| formal.kind.is_ordinary_borrowed_handle()));
        if !borrowed_input && !pending.get(&reference.callee_owner).is_some_and(|proof|
            proof.as_ref().is_ok_and(|proof| proof.expressions.iter().any(|expression|
                expression.requires_declared_read_source_v1()))) { continue; }
        need.set_result_requirement(LexicalCallSourceResultRequirementV1::ScalarReturnSource(
            original.clone(),
        ));
        promoted = true;
    }
    Ok(promoted)
}

fn seal_one(
    owner: FunctionOwnerIdV1,
    proof: &mut BorrowedI64ResultSourceV1,
    source: &PreparedBorrowedFormalIngressV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    parameterless: &BTreeMap<FunctionOwnerIdV1, (u32, CanonicalSameModuleCallableKeyV1, original::OriginalReturnSourceLoanV1)>,
) -> Result<(), String> {
    let BorrowedResultSourcePhaseV1::Pending { fields, calls } = &proof.phase else {
        return proof.require_source_sealed_v1();
    };
    mul_result::verify_mul_returns(owner, proof, source)?;
    for row in fields.iter() {
        if !source.definitions.get(&owner).is_some_and(|draft| draft.uses.iter().any(|use_row|
            use_row.formal == row.formal && use_row.site == row.use_site
            && matches!(&use_row.kind, BorrowedFormalUseDraftKindV1::FieldReadOperand { site } if *site == row.read_site))) {
            return Err(freeze("borrowed-result/field-source-identity"));
        }
        let view = source
            .formal_object_view(row.formal)
            .ok_or_else(|| freeze("borrowed-result/source-not-i64"))?;
        let field = super::super::super::nullable_result_integer_field(
            constructors,
            batch.ordinary_box_coverage(),
            view.class(),
            &row.read_site,
            &row.field_name,
        )
        .map_err(|error| format!("{}: {error:?}", freeze("borrowed-result/field-authority")))?
        .ok_or_else(|| freeze("borrowed-result/source-not-i64"))?;
        if field.object() != view.object() {
            return Err(freeze("borrowed-result/field-object-identity"));
        }
        if let Some(requirement) = &row.requirement {
            if requirement.class.as_ref() != view.class() || requirement.field != field {
                return Err(freeze("borrowed-result/conditional-field-drift"));
            }
            match &requirement.lender {
                ClassLenderV1::Declared(formal) if *formal == row.formal && view.is_declared() => {}
                ClassLenderV1::Forward(identity)
                    if source.forwards.iter().any(|actual| {
                        actual.site == identity.site
                            && actual.binding == identity.binding
                            && actual.source_formal == identity.source_formal
                            && actual.call == identity.call
                            && actual.target == identity.target
                            && actual.ordinal == identity.ordinal
                            && actual.callee_formal == identity.callee_formal
                    }) => {}
                _ => return Err(freeze("borrowed-result/conditional-lender-drift")),
            }
        }
    }
    let mut dependencies = Vec::new();
    for row in calls.iter() {
        if row.return_site.owner() != owner || !proof.returns.contains(&row.return_site) {
            return Err(freeze("borrowed-result/call-return-identity"));
        }
        match &row.origin {
            BorrowedCallResultOriginV1::Direct if row.return_site == row.reference.call_site => {}
            BorrowedCallResultOriginV1::Local(initializer)
                if initializer.binding().owner() == owner
                    && initializer.initializer_site() == Some(row.reference.call_site.site()) => {}
            _ => return Err(freeze("borrowed-result/call-origin-identity")),
        }
        // Zero-input result owners must match their retained declaration.
        let zero_input = if let Some((slot, key, original)) = parameterless.get(&row.reference.callee_owner) {
            if *slot != row.reference.target_batch_slot || key != &row.reference.target
                || key.namespace() != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
                || key.arity() != 0 || !row.reference.argument_sites.is_empty()
                || !original.matches(&row.reference) { return Err(freeze("borrowed-result/call-source-identity")); }
            true
        } else { false };
        // The SAME original source row names the callee, whichever draft owns
        // its formals: handing a borrowed pair on asks nothing of their uses.
        let originals = source.source_incoming.project_source_v1(&BTreeSet::from([row.reference.callee_owner]))
            .map_err(|issue| format!("{}: {issue:?}", freeze("borrowed-result/call-source-identity")))?;
        let mut incoming = originals.iter().filter(|actual| actual.call == row.reference.call_site);
        let actual = incoming
            .next()
            .ok_or_else(|| freeze("borrowed-result/source-not-i64"))?;
        // A result dependency still needs a callee whose formals are borrowed.
        if !zero_input && !source.definitions.contains_key(&actual.callee)
            && !source.source_only_definitions.contains_key(&actual.callee)
        { return Err(freeze("borrowed-result/source-not-i64")); }
        let target = actual.source.require_instance()?;
        if incoming.next().is_some()
            || CallTargetReferenceV1::from_target(target) != row.reference
            || actual.callee != row.reference.callee_owner
        {
            return Err(freeze("borrowed-result/call-source-identity"));
        }
        match (&row.stored_receiver, &target.receiver) {
            (None, LexicalInstanceCallReceiverV1::Lexical(binding))
            | (None, LexicalInstanceCallReceiverV1::SelfReceiver(binding))
                if row.receiver_source
                    == ResolvedMethodCallReceiverSourceV1::Lexical(
                        ResolvedLexicalRefV1::Local(*binding),
                    ) => {}
            (
                Some(probe),
                LexicalInstanceCallReceiverV1::StoredOwnedChild {
                    parent_binding,
                    parent_site,
                    ..
                },
            ) if *parent_binding == probe.parent_binding && *parent_site == probe.parent_site => {}
            _ => return Err(freeze("borrowed-result/call-receiver-identity")),
        }
        dependencies.push(target.clone());
    }
    proof.pending_source_facts_mut_v1()?.dependencies = dependencies.into_boxed_slice();
    proof.phase = BorrowedResultSourcePhaseV1::IngressVerified;
    Ok(())
}

fn zero_parameter_instance_result_owner_v1(
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1, owner: FunctionOwnerIdV1,
) -> Result<bool, String> {
    let contract = contracts.unique_for_owner(owner,
        || freeze("borrowed-result/source-contract-missing"),
        || freeze("borrowed-result/source-contract-duplicate"),
    )?;
    Ok(contract.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod && contract.parameters.is_empty())
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn seal_pending_results_v1(
    mut results: BorrowedResultCohortV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
) -> BorrowedResultCohortV1 {
    let source = match source {
        Ok(source) => source,
        Err(issue) => {
            results.field_component = Err(issue.clone());
            for proof in results.values_mut() {
                *proof = Err(issue.clone());
            }
            return results;
        }
    };
    // Original value Return capture is independent of borrowed-use drafts.
    // Retain that source cohort; sealing below still verifies input and result.
    let value_return_owners: BTreeSet<_> = results.value_return_owners_v1().collect();
    results.retain(|owner, result| {
        if source.definitions.contains_key(owner) || value_return_owners.contains(owner) { return true; }
        match zero_parameter_instance_result_owner_v1(contracts, *owner) {
            Ok(selected) => selected,
            Err(issue) => { *result = Err(issue); true }
        }
    });
    let parameterless: BTreeMap<_, _> = results.iter().filter_map(|(owner, row)| {
        let proof = row.as_ref().ok()?;
        let (original_owner, slot, key) = proof.parameterless_instance.as_ref()?;
        let original = proof.original_return.as_ref()?;
        (*original_owner == *owner && original.matches_declaration_v1(*owner, *slot, key))
            .then(|| (*owner, (*slot, key.clone(), original.clone())))
    }).collect();
    for (owner, result) in results.iter_mut() {
        if let Ok(proof) = result {
            if let Err(issue) = seal_one(*owner, proof, source, batch, constructors, &parameterless) {
                *result = Err(issue);
            }
        }
    }
    composition::ground_source_results(&mut results, source);
    results
}

#[cfg(test)]
#[path = "ordinary_new_borrowed_formal_result_pending_tests.rs"]
mod tests;
