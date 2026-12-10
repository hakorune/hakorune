//! Original borrowed source drafts, collected before transport profile closure.
use super::*;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn collect_borrowed_source_drafts_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    static_claims: Option<&crate::mir::normal_callable_semantic_package::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1>,
    app_main_slot: Option<u32>,
    dynamic_slot: Option<u32>,
    entry_home_loans: &crate::mir::resolved_semantics::VerifiedInstanceEntryHomeCatalogV1,
    instance_constructors: &crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1,
    dynamic_provider_owners: &BTreeSet<FunctionOwnerIdV1>,
    source_uses: Option<(
        &super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
        &super::super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    )>,
) -> Result<
    (
        BTreeSet<FunctionOwnerIdV1>,
        BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
        BTreeSet<OwnedExprSiteV1>,
        BTreeMap<(OwnedExprSiteV1, u32), BorrowedGuardedActualV1>,
        BTreeMap<FunctionOwnerIdV1, Rc<OriginalFormalUseSourceV1>>,
    ),
    String,
> {
    let ordinary_callers: BTreeSet<_> = batch
        .declarations()
        .filter(|row| {
            Some(row.batch_slot()) != dynamic_slot
                && (selected.role_for_batch_slot(row.batch_slot()).is_some()
                    || Some(row.batch_slot()) == app_main_slot)
        })
        .map(|row| row.owner())
        .collect();
    let mut definitions = BTreeMap::new();
    let mut originals = BTreeMap::new();
    let mut dominated_view_sites = BTreeSet::new();
    let mut guarded_actuals = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for contract in contracts {
        if !seen.insert(contract.owner) {
            return Err(freeze("borrowed-formal/duplicate-source-contract"));
        }
        if !contract
                .parameters
                .iter()
                .any(|formal| contract.borrows_ordinary_input_v1(formal))
        {
            continue;
        }
        if !matches!(contract.mode, CallableParameterDeclarationModeV1::InstanceBoxMethod
            | CallableParameterDeclarationModeV1::StaticBoxMethod) { continue; }
        let original = batch.with_lowering_input(contract.batch_slot, |input|
            OriginalFormalUseSourceV1::issue(input, contract))
            .map_err(|_| freeze("borrowed-formal/batch-loan"))?
            .map_err(|error| format!("{}: {error:?}", freeze("borrowed-formal/source-identity")))?;
        originals.insert(contract.owner, Rc::clone(&original));
        // Source coverage includes omitted declarations; only the existing
        // selected callers may issue a legacy admitted draft.
        if !ordinary_callers.contains(&contract.owner) { continue; }
        let receiver = match contract.mode {
            CallableParameterDeclarationModeV1::InstanceBoxMethod =>
                crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                    selected, batch, entry_home_loans.for_batch_slot(contract.batch_slot), contract.batch_slot,
                ),
            CallableParameterDeclarationModeV1::StaticBoxMethod => {
                let Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) =
                    selected.key_for_batch_slot(contract.batch_slot) else { continue; };
                // Collect original source before entry/Completion eligibility.
                // Qualified target membership is not caller source authority:
                // CurrentOwner-only and uncalled owners still need their draft.
                // Canonical call-child loans and transport seeding stay strict.
                if key.namespace() != hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
                    || static_claims.is_none() {
                    continue;
                }
                if key.arity() as usize != contract.parameters.len() {
                    return Err(freeze("borrowed-formal/static-source-contract"));
                }
                None
            }
        };
        let draft = batch
            .with_lowering_input(contract.batch_slot, |input| {
                let source_context = source_uses.and_then(|(results, writes)|
                    match selected.key_for_batch_slot(contract.batch_slot) {
                        Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) =>
                            Some(BorrowedFormalSourceUseContextV1 {
                                key, results, writes,
                                dynamic_provider: dynamic_provider_owners.contains(&contract.owner),
                            }),
                        _ => None,
                    });
                classify_original_formal_uses_v1(
                    input,
                    contract,
                    instance_constructors,
                    receiver,
                    static_claims
                        .and_then(
                            |index| match selected.key_for_batch_slot(contract.batch_slot) {
                                Some(
                                    crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
                                        caller,
                                    ),
                                ) => Some(
                                    super::super::borrowed_formal_uses::StaticOperandContextV1 {
                                        index,
                                        selected,
                                        contracts,
                                        caller,
                                    },
                                ),
                                _ => None,
                            },
                        )
                        .as_ref(),
                    source_context.as_ref(), Rc::clone(&original),
                )
            })
            .map_err(|_| freeze("borrowed-formal/batch-loan"))?;
        let draft = match draft {
            Ok(product) => {
                if !Rc::ptr_eq(&product.original, &original) {
                    return Err(freeze("borrowed-formal/original-use-identity"));
                }
                for (key, fact) in product.guarded_actuals {
                    if guarded_actuals.insert(key, fact).is_some() {
                        return Err(freeze("borrowed-formal/duplicate-guarded-actual"));
                    }
                }
                product.draft
            }
            Err(error) => Err(error),
        };
        match draft {
            Ok(draft) => {
                for row in draft.uses.iter() {
                    if matches!(
                        row.kind,
                        BorrowedFormalUseDraftKindV1::ArrayElementValue { .. }
                            | BorrowedFormalUseDraftKindV1::AddOperand { .. }
                            | BorrowedFormalUseDraftKindV1::MulOperand { .. }
                            | BorrowedFormalUseDraftKindV1::NewArgument { .. }
                            | BorrowedFormalUseDraftKindV1::IntegerReturn { .. }
                    ) {
                        dominated_view_sites.insert(row.site.clone());
                    }
                }
                definitions.insert(contract.owner, draft);
            }
            Err(
                BorrowedFormalUseDraftErrorV1::UnsupportedUse(_)
                | BorrowedFormalUseDraftErrorV1::Rebound(_)
                | BorrowedFormalUseDraftErrorV1::Captured(_)
                | BorrowedFormalUseDraftErrorV1::AnnotatedAlias(_),
            ) => {}
            Err(error) => {
                return Err(format!(
                    "{}: {error:?}",
                    freeze("borrowed-formal/source-identity")
                ));
            }
        }
    }
    Ok((
        ordinary_callers,
        definitions,
        dominated_view_sites,
        guarded_actuals,
        originals,
    ))
}

/// Borrow the original qualified incoming certification, then close ALL callers
/// with the existing graph and inventory projection. This issues no new claim.
pub(super) fn seed_static_transport_owners_v1(
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    definitions: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    inventory: &BorrowedIncomingInventoryV1,
    static_arguments: &BTreeMap<
        (OwnedExprSiteV1, u32),
        super::borrowed_static_argument::StaticArgumentSourceV1,
    >,
    checked_static_inputs: &BTreeSet<BindingRefV1>,
    owners: &mut BTreeSet<FunctionOwnerIdV1>,
) -> Result<(), String> {
    for source in inventory
        .static_observations()
        .values()
        .filter_map(|row| row.as_ref().ok())
    {
        let one_current_owner = source.is_current_owner_i64_source_v1()
            && matches!(source.call_site().site().node().segments(),
                [crate::mir::resolved_semantics::SourcePathSegmentV1::Body(_),
                 crate::mir::resolved_semantics::SourcePathSegmentV1::Initializer(_)])
            && source.parameters().len() == 1
            && source.parameters()[0].kind.is_ordinary_borrowed_handle()
            && checked_static_inputs.contains(&source.parameters()[0].binding)
            && static_arguments
                .get(&(source.call_site().clone(), 0))
                .is_some_and(|argument| {
                    std::rc::Rc::ptr_eq(argument.retained_call_source(), source)
                        && checked_static_inputs.contains(&argument.formal())
                        && argument.target_formal() == source.parameters()[0].binding
                })
            && inventory
                .project(&BTreeSet::from([source.callee_owner()]))
                .is_ok_and(|rows| rows.len() == 1);
        if !(source.qualified_scalar_result_v1().is_some() || one_current_owner)
            || inventory
                .static_observations()
                .values()
                .filter_map(|row| row.as_ref().ok())
                .any(|incoming| {
                    incoming.callee_owner() == source.callee_owner()
                        && incoming.qualified_scalar_result_v1().is_none()
                        && !std::rc::Rc::ptr_eq(incoming, source)
                })
            || !definitions.contains_key(&source.callee_owner())
            || inventory.has_unsupported_static_spelling(source.callee_owner())
            || inventory.has_unsupported_static_context(source.callee_owner())
        {
            continue;
        }
        let mut contracts = contracts.for_owner(source.callee_owner());
        let contract = contracts
            .next()
            .ok_or_else(|| freeze("borrowed-static/seed-contract-missing"))?;
        if contracts.next().is_some()
            || contract.mode != CallableParameterDeclarationModeV1::StaticBoxMethod
            || contract.batch_slot != source.target_batch_slot()
            || !matches!(selected.key_for_batch_slot(contract.batch_slot),
                Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key))
                    if key == source.target())
            || source.target().namespace()
                != hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
            || source.parameters() != contract.parameters.as_ref()
        {
            return Err(freeze("borrowed-static/seed-source-identity"));
        }
        owners.insert(contract.owner);
    }
    Ok(())
}

/// Original declaration-level runtime candidates from the same method source census.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
fn dynamic_provider_owners_v1(
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    dynamic_source_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> BTreeSet<FunctionOwnerIdV1> {
    use crate::mir::builder::SelectedNormalCallableKeyV1;
    let dynamic_provider_keys: BTreeSet<_> = dynamic_source_calls.iter().map(|call|
        (call.dispatch().selector(), call.dispatch().arity())).collect();
    contracts.iter().filter_map(|contract| {
        let SelectedNormalCallableKeyV1::Cataloged(key) = selected.key_for_batch_slot(contract.batch_slot)?
        else { return None; };
        (key.namespace() == hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
            && dynamic_provider_keys.contains(&(key.name(), key.arity()))
            && contract.parameters.iter().all(|parameter|
                parameter.dynamic_dispatch_wire_kind_v1().is_some())).then_some(contract.owner)
    }).collect()
}
