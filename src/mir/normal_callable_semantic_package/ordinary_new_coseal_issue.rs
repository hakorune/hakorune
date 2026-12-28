//! Cohort issuer for the Raw ordinary-`New` co-seal.
//!
//! The claim/ledger/issue vocabulary lives in `ordinary_new_coseal`; this
//! module owns only the per-declaration issuance walk that produces the
//! ledger and completion-seed cohort.  No admission shape is decided here
//! beyond what the sealed inputs already carry.

use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::StaticLocalSourceSelectionV1;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::super::instance_constructor_semantic::VerifiedInstanceConstructorSemanticBatchV1;
use super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1;
use super::candidate::{
    verified_birth_recipe_for_site_v1, OrdinaryNewCandidate, OrdinaryNewSiteResolutionV1,
};
use super::coseal_helpers::{convert_selected_new_arguments, retain_child_terminal_relations_v1};
use super::{
    array_i64_fields, field_reads, field_write_claim, receiver_call_observation,
    result_class_claim, terminal_home,
};
use super::{
    OrdinaryNewAdmissionClaimV1, OrdinaryNewClaimCoreV1, OrdinaryNewClaimLedgerV1,
    OrdinaryNewCoSealIssueV1, OrdinaryNewResultClaimV1, OwnedFieldChildV1,
    VerifiedOrdinaryNewBirthRecipeV1,
};
use crate::mir::builder::{CanonicalSameModuleCallableKeyV1, SelectedNormalCallableKeyV1};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::function::ObjectDestructionDispositionV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    issue_new_home_prefixes_with_arguments_v1, BorrowedCallActualRequestV1,
    BorrowedCallArgumentsV1, HomePrefixUnavailableV1, SelectedNewArgumentUnavailableV1,
    TerminalRelationV1,
};
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, SourceBindingSiteV1, SourceExprSiteV1,
    SourceStmtSiteV1, VerifiedResolvedFunctionV1,
};

#[path = "ordinary_new_coseal_issue_completion_seed.rs"]
mod completion_seed;

#[path = "ordinary_new_coseal_issue_call_arguments.rs"]
mod call_arguments;
#[path = "ordinary_new_coseal_issue_lexical.rs"]
mod lexical;
use lexical::borrowed_call_arguments_callback_v1;
#[cfg(test)]
pub(super) use lexical::prepare_source_preflight_v1;
#[path = "ordinary_new_coseal_issue_local_route.rs"]
mod local_route;
// The borrowed-formal object view resolves received-nullable classes with
// the same sealed `NullableObject` claim lookup as the field issuer.
pub(in crate::mir::normal_callable_semantic_package) use lexical::nullable_received_result_class;

#[path = "ordinary_new_coseal_issue_walk_triggers.rs"]
mod walk_triggers;

#[path = "ordinary_new_coseal_issue_route.rs"]
mod route;
use route::{OwnershipRouteV1, RouteFactsV1, ScanRequestV1, ScanRequestsV1};

#[path = "ordinary_new_coseal_issue_source.rs"]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) mod source_claims;
use source_claims::collect_birth_site_index_v1;

#[path = "ordinary_new_coseal_issue_result_membership.rs"]
mod result_membership;

#[path = "ordinary_new_coseal_issue_loop.rs"]
mod loop_issue;
pub(super) use loop_issue::SelectedLoopProductV1;

pub(in crate::mir::normal_callable_semantic_package) fn issue_ordinary_source_cohort_v1(
    brands: Option<&crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    omitted_static_callers: &BTreeMap<
        FunctionOwnerIdV1,
        crate::mir::builder::CanonicalSameModuleCallableKeyV1,
    >,
    app_main_source: Option<&crate::mir::builder::AppMainCatalogCoSealV1>,
    direct_call_loans: Option<&super::super::direct_call_loan::DirectCallDispositionLoansV1>,
    parameter_contracts: &Rc<super::super::model::OwnedCallableParameterContractsV1>,
    entry_home_loans: &crate::mir::resolved_semantics::VerifiedInstanceEntryHomeCatalogV1,
    dynamic: &mut super::super::model::NormalCallableDynamicProjectionV1,
    dynamic_source_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    instance_constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    static_call_claims: &super::super::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1,
    source_core_method_calls: &BTreeMap<
        SelectedNormalCallableKeyV1,
        super::super::core_method_source::SourceCoreMethodCallRowsV1,
    >,
    loop_policy: crate::mir::builder::LoopFactsPolicyFrameV1,
    field_writers: Rc<super::OriginalFieldWriterInventoryV1>,
    counted_direct_object: Option<hakorune_mir_defs::CanonicalObjectIdV1>,
) -> Result<
    (
        OrdinaryNewClaimLedgerV1,
        super::super::result_contract::VerifiedCallableResultContractBuilderV1,
    ),
    OrdinaryNewCoSealIssueV1,
> {
    let app_main = super::lexical_instance_call::borrow_app_main_source_v1(batch, app_main_source)?;
    let app_main_batch_slot = app_main.as_ref().map(|main| main.batch_slot());
    let dynamic_selectors: BTreeSet<_> = dynamic_source_calls
        .iter()
        .map(|call| (call.dispatch().selector(), call.dispatch().arity()))
        .collect();
    let mut claims = Vec::new();
    let mut result_claims = Vec::new();
    let mut seeds = super::super::result_contract::VerifiedCallableResultContractBuilderV1::new(
        Some(Rc::clone(static_call_claims.result_catalog())),
    );
    let mut root_completion = None;
    let mut argument_field_reads = BTreeMap::new();
    let local_field_reads = field_reads::LocalFieldReadTableV1::default();
    let mut root_terminal_relation = BTreeMap::new();
    let mut birth_abi_handoffs = BTreeMap::new();
    let mut receiver_call_observations = BTreeMap::new();
    let mut birth_site_index = BTreeMap::new();
    let mut borrowed_formal_actuals = BTreeMap::new();
    let mut selected_loop_products = BTreeMap::new();
    // Owned field children per canonical object: `Some` means every
    // residence-capable declared field has a sealed birth-side residence,
    // `None` means the disposition needs children the package never proved.
    let (field_write_claims, field_residences, callable_result_classes, mut owned_field_children, payloads) =
        source_claims::prepare_source_claims(
            batch,
            selected,
            app_main.as_ref(),
            instance_constructors,
            parameter_contracts,
            field_writers,
            Some(entry_home_loans),
        )?;
    source_claims::require_declared_borrowed_results_v1(batch, selected, &callable_result_classes)?;
    let dynamic_slot = match dynamic {
        super::super::model::NormalCallableDynamicProjectionV1::Selected { batch_slot, .. } => {
            Some(*batch_slot)
        }
        _ => None,
    };
    // The whole-Box `ArrayBox` element-integer census — one sealed
    // canonical-field set per ordinary Box, issued once before any walk so
    // the probe, the verified lane, and the borrowed-result return proof
    // consult the identical authority. A field outside the set keeps the
    // manifest `Dynamic` get result everywhere.
    let mut array_i64_field_sets: BTreeMap<
        Box<str>,
        BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>,
    > = BTreeMap::new();
    let mut array_field_write_candidates = Vec::new();
    let mut array_field_get_candidates = Vec::new();
    for box_source in batch.ordinary_box_coverage().rows() {
        let census = array_i64_fields::issue_array_i64_fields_v1(
            selected,
            batch,
            instance_constructors,
            box_source,
        )?;
        if !census.integer_fields.is_empty() {
            array_i64_field_sets.insert(box_source.name().into(), census.integer_fields);
        }
        array_field_write_candidates.extend(census.write_fields.into_vec());
        array_field_get_candidates.extend(census.field_reads.into_vec());
    }
    let map_gets = super::lexical_instance_call::OriginalMapGetLoansV1::new(payloads);
    let (
        names,
        mut local_candidates,
        lexical_source_targets,
        mut borrowed_formal_source,
        static_source_sites,
        borrowed_i64_results,
    ) = lexical::prepare_source_preflight_v1(
        brands,
        batch,
        selected,
        omitted_static_callers,
        instance_constructors,
        parameter_contracts,
        static_call_claims,
        app_main_batch_slot,
        app_main.as_ref(),
        dynamic_slot,
        dynamic_source_calls,
        entry_home_loans,
        &field_write_claims,
        &callable_result_classes,
        &field_residences,
        &array_i64_field_sets,
        &array_field_write_candidates,
        &array_field_get_candidates,
        &mut owned_field_children,
        &map_gets,
    )?;
    if let Ok(source) = &mut borrowed_formal_source {
        source.select_static_input_sources_v1();
    }
    let typed_static_walk_owners = walk_triggers::typed_static_walk_owners_v1(
        &borrowed_formal_source,
        selected,
        app_main.as_ref(),
        batch,
        parameter_contracts,
    )?;
    let requires_scalar_source = super::lexical_instance_call::prepare_required_scalar_source_walk_v1(
        &borrowed_formal_source, &borrowed_i64_results, parameter_contracts, &callable_result_classes,
        // Wait only for an observed original acquisition site. An unavailable
        // lookup does not prove that Home attempted the acquisition.
        |target| super::lexical_instance_call::receiver_acquisition_statement_v1(
            batch, target, &callable_result_classes,
        ).is_ok_and(|statement| statement.is_some()),
    );
    for declaration in walk_triggers::text_completion_order_v1(
        &borrowed_formal_source,
        &borrowed_i64_results,
        &lexical_source_targets,
        selected,
        app_main.as_ref(),
        batch,
        parameter_contracts,
    )? {
        let owner = declaration.owner();
        let batch_slot = declaration.batch_slot();
        let is_app_main = app_main_batch_slot == Some(batch_slot);
        let source_core_calls = selected
            .keys()
            .find(|key| selected.batch_slot(key) == Some(batch_slot))
            .and_then(|key| source_core_method_calls.get(key));
        if !walk_triggers::needs_declaration_walk_v1(
            batch,
            selected,
            omitted_static_callers,
            app_main_batch_slot,
            batch_slot,
        )? {
            continue;
        }
        let seed_eligible = super::super::result_contract::preflight_declaration(
            declaration,
            selected,
            parameter_contracts,
        )
        .map_err(OrdinaryNewCoSealIssueV1::CompletionSeed)?;
        if let super::super::model::NormalCallableDynamicProjectionV1::Selected {
            batch_slot: dynamic_slot,
            completion,
            result,
            ..
        } = dynamic
        {
            if *dynamic_slot == batch_slot {
                if seed_eligible {
                    *result = super::super::physical_header::validate_declared_result(
                        completion,
                        owner,
                        batch_slot,
                        declaration.borrowed_result().map(|row| row.as_ref()),
                        declaration.declared_result_box(),
                    ).map_err(OrdinaryNewCoSealIssueV1::CompletionSeed)?;
                }
                continue;
            }
        }
        let (
            candidates,
            home_prefixes,
            argument_observations,
            result_resolutions,
            result_prefixes,
        ) = batch
            .with_lowering_input(batch_slot, |input| -> Result<_, OrdinaryNewCoSealIssueV1> {
                let owner_loan = direct_call_loans.and_then(|loans| loans.get(owner));
                let entry_home = entry_home_loans.for_batch_slot(batch_slot);
                let batch_contract_rows: Vec<_> = parameter_contracts.for_batch_slot(batch_slot)
                    .collect();
                let batch_params =
                    || batch_contract_rows.iter().flat_map(|row| row.parameters.iter());
                let candidates = local_candidates.remove(&batch_slot)
                    .ok_or(OrdinaryNewCoSealIssueV1::BatchLoan)??;
                let (result_resolutions, result_sites) =
                    result_membership::issue_destinationless_new_membership_v1(
                        input,
                        &candidates,
                        batch,
                        instance_constructors,
                        |call, ordinal, construction| {
                            let Ok(source) = &borrowed_formal_source else {
                                return Ok(false);
                            };
                            source.has_original_fresh_take_v1(call, ordinal, construction, parameter_contracts)
                                .map_err(|issue| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(call.clone(), issue))
                        },
                    )?;
                let mut requests = ScanRequestsV1::default();
                requests.require(ScanRequestV1::TypedStaticCall, typed_static_walk_owners.contains(&owner));
                requests.require(ScanRequestV1::MapLiteral, walk_triggers::has_map_v1(input, || batch_params().any(|row| {
                    row.kind
                        == crate::mir::callable_parameter_contract::CallableParameterContractKindV1::Map
                })));
                let new_sites: BTreeMap<_, _> = candidates.iter().map(|candidate| (candidate.site.clone(), candidate.destination)).collect();
                // The entry loan proves `me`-receiver reads: the sole Home
                // ABI issuer bound `me` to this box — shared by the probe,
                // the walk, and the `me.m(..)` call-result observation.
                let receiver_proof = terminal_home::entry_receiver_box_proof(
                    selected, batch, entry_home, batch_slot,
                );
                receiver_call_observation::observe_receiver_call_sites(
                    input, receiver_proof, selected, &callable_result_classes,
                    &batch_contract_rows,
                    &mut receiver_call_observations,
                ).map_err(|(site, issue)| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(site, issue))?;
                // Destination-less birth index collects in the same
                // sweep: this declaration's claimed sites are exactly
                // `candidates` ∪ `result_resolutions` — both push
                // unconditionally after the closure returns.
                let declared_claimed: BTreeSet<OwnedExprSiteV1> = candidates
                    .iter()
                    .map(|row| row.site.clone())
                    .chain(result_resolutions.iter().map(|row| row.site.clone()))
                    .collect();
                collect_birth_site_index_v1(
                    input, batch, instance_constructors,
                    &declared_claimed, &mut birth_site_index,
                )?;
                // The caller's canonical key drives the qualified static-call
                // claim index — the probe and the verified walk share this
                // predicate so readiness never diverges from the real lane.
                let static_caller_key =
                    super::super::qualified_static_call_claim::caller_key_for_function(
                        selected, batch_slot, is_app_main, app_main_source.map(|main| main.catalog_key()),
                    );
                let normal_result = static_caller_key.as_ref()
                    .and_then(|key| static_call_claims.result_catalog().normal_result_abi(key));
                let normal_integer_branches = static_caller_key.as_ref()
                    .and_then(|key| static_call_claims.result_catalog().normal_integer_branches_v1(key));
                if borrowed_formal_source.as_ref().is_ok_and(|source|
                    !source.corroborates_planned_return_v1(owner, normal_result))
                {
                    return Err(OrdinaryNewCoSealIssueV1::ResultKindConflict {
                        issue: "[freeze:contract][borrowed-return/entrance-plan-drift]".to_owned(),
                    });
                }
                let input = input.with_normal_result(normal_result, normal_integer_branches)
                    .with_counted_direct_object(counted_direct_object);
                requests.require(
                    ScanRequestV1::OwnedReturn,
                    normal_result.is_some(),
                );
                let (mut local_static_call, has_current_owner_i64_source) =
                    super::super::qualified_static_call_claim::local_static_call_predicate(
                        static_call_claims,
                        static_caller_key.clone(),
                        input, selected, parameter_contracts, app_main.as_ref(),
                        borrowed_formal_source.as_ref().ok(),
                    )?;
                let has_borrowed_source_calls = borrowed_formal_source.as_ref().is_ok_and(|rows| {
                    rows.incoming_calls_for_owner(input.owner())
                });
                // Dynamic provider publication needs the same verified terminal
                // rows as other I64 result consumers, even for a plain completion.
                let needs_dynamic_result = matches!(
                    selected.key_for_batch_slot(batch_slot),
                    Some(SelectedNormalCallableKeyV1::Cataloged(key))
                        if key.namespace() == hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
                            && dynamic_selectors.contains(&(key.name(), key.arity()))
                );
                requests.require(
                    ScanRequestV1::IntegerReturn,
                    needs_dynamic_result || borrowed_formal_source.as_ref().is_ok_and(|rows|
                        rows.integer_return_target(owner) || rows.integer_mul_return_target(input)),
                );
                requests.require(ScanRequestV1::FormalFieldRead, borrowed_formal_source.as_ref().is_ok_and(|rows| {
                    rows.formal_field_read_target(input.owner())
                }));
                requests.require(ScanRequestV1::DynamicLocalInitializer, walk_triggers::has_dynamic_local_initializer_v1(
                    input,
                    dynamic_source_calls,
                ));
                requests.require(ScanRequestV1::BorrowedFormalWalk, walk_triggers::has_original_borrowed_walk_v1(
                    &borrowed_formal_source, parameter_contracts, &lexical_source_targets, owner,
                )?);
                let static_result = |site: &crate::mir::resolved_semantics::SourceExprSiteV1| {
                    static_call_claims.call_result_source_arc_v1(static_caller_key.as_ref()?, site)
                        .map(std::sync::Arc::as_ref)
                };
                let named_array_result_sources = crate::mir::resolved_semantics::CallableValueResultSourcesV1 {
                    builtin_map_shape: input.body_shape(),
                    dynamic: dynamic_source_calls,
                    static_result: Some(&static_result),
                    completed_static: None,
                    array_holder: None,
                };
                let (counted_array_sources, requires_array_borrow) = if app_main.is_some() {
                    let completed_static = |producer: &crate::mir::resolved_semantics::SourceExprSiteV1| {
                        source_claims::completed_array_static_result_v1(
                            &OwnedExprSiteV1::new(input.owner(), producer.clone()),
                            borrowed_formal_source.as_ref().ok(), &seeds, selected,
                        )
                    };
                    source_claims::issue_counted_array_sources_v1(
                        input, batch, brands, borrowed_formal_source.as_ref().ok(), selected, source_core_calls,
                        crate::mir::resolved_semantics::CallableValueResultSourcesV1 {
                            completed_static: Some(&completed_static),
                            ..named_array_result_sources
                        },
                    ).map_err(OrdinaryNewCoSealIssueV1::ArrayElement)?
                } else {
                    (Vec::new(), false)
                };
                let mut probe = |explicit_sites: &[crate::mir::resolved_semantics::SourceStmtSiteV1],
                                 pending_actuals: &mut super::lexical_instance_call::PendingBorrowedFormalActualsV1,
                                 completed: &super::super::result_contract::VerifiedCallableResultContractBuilderV1| {
                    source_claims::probe_source_home_prefixes_v1(
                        brands, source_core_calls, input, &new_sites, entry_home, explicit_sites, pending_actuals,
                        named_array_result_sources, &counted_array_sources,
                        batch_slot, selected, batch, parameter_contracts,
                        &callable_result_classes, &candidates, &result_resolutions, instance_constructors,
                        receiver_proof, &array_i64_field_sets,
                        &borrowed_formal_source, &static_source_sites, &lexical_source_targets, &borrowed_i64_results, &mut local_static_call, &receiver_call_observations, &field_write_claims, completed, &map_gets,
                    )
                };
                let readiness = if seed_eligible && !new_sites.is_empty() {
                    // The probe must predict the verified-completion lane:
                    // without its explicit exit sites a `return` inside a
                    // guard arm reads as `PrefixNotCovered` and poisons the
                    // joined prefix before the selected `new` is walked.
                    match crate::mir::resolved_control_flow::verify_function_completion_v1(input) {
                        Ok(control) => probe(control.explicit_sites(), &mut BTreeMap::new(), &seeds)?
                            .values()
                            .all(Result::is_ok),
                        // When completion itself is unverifiable the verified
                        // lane cannot run; predict `false` so the bounded
                        // sibling keeps its existing graceful fallback.
                        Err(_) => false,
                    }
                } else { false };
                // An owner whose `return` statement carries a `new`
                // construction needs the homes-aware completion: the
                // returned `Invoke{NewBox}` is a lifecycle instruction that
                // consumes the attached homes flow, and the
                // `Value(Construction)` terminal relation only comes from
                // the verified walk — the plain seed path cannot issue it.
                // A sealed `Nullable` `me.m(..)` observation needs the
                // homes-aware verify: the caller's local-call flow row,
                // the conditional release at exit, and the prior-home
                // unwind all come from the scanned root flow — the plain
                // seed path cannot issue any of them. `Object` receiver
                // observations outside the guarded profile keep the generic floor.
                requests.require(ScanRequestV1::ReceiverHomeCall, source_claims::has_receiver_home_call_v1(
                    owner, &receiver_call_observations,
                    &borrowed_formal_source, parameter_contracts,
                )?);
                requests.require(ScanRequestV1::MeObjectFieldRead, walk_triggers::has_me_object_field_read_v1(
                    input, instance_constructors, &candidates,
                    batch.ordinary_box_coverage(), receiver_proof,
                )?);
                requests.require(ScanRequestV1::StoredTerminal, lexical::has_stored_terminal_v1(&lexical_source_targets, &borrowed_i64_results, input)?);
                requests.require(ScanRequestV1::FieldScalarWrite, source_claims::requires_field_scalar_walk_v1(&field_write_claims, owner)?);
                requests.require(ScanRequestV1::RequiredScalarSource, requires_scalar_source(owner).map_err(|issue| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(issue.0, issue.1))?);
                requests.require(ScanRequestV1::StaticSourceLocal, walk_triggers::has_static_source_local_v1(input, &static_source_sites) || has_current_owner_i64_source);
                // Print expressions need the same original Home scan even
                // without constructions, borrowed calls or owned temporaries.
                requests.require(ScanRequestV1::ExternalHomeCall, input.has_plugin_calls());
                requests.require(ScanRequestV1::PrintOperand, walk_triggers::has_print_expression_v1(input));
                requests.require(ScanRequestV1::ConditionOperand, crate::mir::resolved_semantics::home_new_prefix::requires_condition_expression_walk_v1(input));
                requests.require(ScanRequestV1::ValueExpression,
                    walk_triggers::has_dynamic_return_v1(input, dynamic_source_calls)
                        || walk_triggers::has_explicit_copy_source_v1(input)
                        || walk_triggers::requires_scalar_operation_walk_v1(input)
                        || borrowed_formal_source.as_ref().is_ok_and(|source| source.requires_expression_walk_v1(input, batch, parameter_contracts, is_app_main)
                            || source.declares_borrowed_return_entry_v1(owner)));
                let nullable_text = static_caller_key.as_ref().is_some_and(|key|
                    matches!(static_call_claims.result_for_key(key),
                        Some(crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::NullableText(_))));
                requests.require(ScanRequestV1::TextReturn, nullable_text
                    || borrowed_formal_source.as_ref().is_ok_and(|source|
                        source.requires_text_return_walk_v1(input, &borrowed_i64_results, Some((selected, &seeds)))));
                requests.require(ScanRequestV1::NamedArrayResidence,
                    requires_array_borrow || source_core_calls.is_some_and(|rows| rows.values()
                        .any(|row| row.contract().named_array_requirement().is_some_and(|requirement|
                            app_main.is_some() || requirement.residence().is_some()))));
                requests.require(ScanRequestV1::DirectCallOwnerLoan, owner_loan.is_some());
                requests.require(ScanRequestV1::ObjectCallReturn, callable_result_classes.has_object_call_return(owner) || walk_triggers::has_nullable_result_v1(&callable_result_classes, selected, batch_slot));
                requests.require(ScanRequestV1::ImplicitBodyEnd, is_app_main
                    && walk_triggers::falls_off_unit_body_v1(input));
                // S3b-R2: the one decision of this function's ownership route.
                let route = OwnershipRouteV1::decide(
                    &requests,
                    RouteFactsV1 {
                        seed_eligible,
                        is_app_main,
                        has_new_sites: !new_sites.is_empty(),
                        has_result_sites: !result_sites.is_empty(),
                        readiness,
                        has_counted_arrays: !counted_array_sources.is_empty(),
                    },
                    |no_sites, no_map_or_owner_loan| walk_triggers::plain_main_integer_result_v1(
                        input, is_app_main, no_sites, no_map_or_owner_loan, &static_source_sites,
                    ),
                );
                let retained_home_prefixes = || {
                    issue_new_home_prefixes_with_arguments_v1(
                        input, &new_sites, &result_sites,
                        batch_params().map(|row| (row.ordinal, row.binding, row.kind.clone(), row.demand)),
                        entry_home,
                        borrowed_formal_source.as_ref().ok().and_then(|source| {
                            source.lend_source_value_class_facts_v1(input.owner())
                        }),
                    )
                };
                let mut plain_prefix = None;
                completion_seed::issue_plain_completion(
                    input,
                    declaration,
                    selected,
                    route.plain.seed,
                    route.plain.app_main_integer,
                    &borrowed_i64_results,
                    &callable_result_classes,
                    &mut seeds,
                    &mut root_completion,
                    &mut root_terminal_relation,
                    || {
                        if route.walks() {
                            return Vec::new();
                        }
                        let (prefixes, arguments, results, writes) = retained_home_prefixes();
                        plain_prefix = Some((prefixes, arguments, results));
                        writes
                    },
                )?;
                // The borrowed-actuals probe is an issuance for other functions, not a route (S3b-R6).
                if !route.walks() && has_borrowed_source_calls {
                    // Borrow existing control authority without publishing Completion.
                    let observed = crate::mir::resolved_control_flow::verify_function_completion_v1(input)
                        .map_err(|issue| format!("borrowed-actual/control-unavailable: {issue:?}"))
                        .and_then(|control| probe(control.explicit_sites(), &mut borrowed_formal_actuals, &seeds)
                            .map(|_| ()).map_err(|issue| format!("borrowed-actual/source-walk: {issue:?}")));
                    if let Err(issue) = observed {
                        super::lexical_instance_call::reject_borrowed_actuals_for_owner_v1(
                            &borrowed_formal_source, input.owner(), &mut borrowed_formal_actuals, issue,
                        );
                    }
                }
                drop(probe);
                let prefixes_without_completion = || {
                    let (prefixes, arguments, results, _) = retained_home_prefixes();
                    (prefixes, arguments, results)
                };
                let (home_prefixes, argument_observations, result_prefixes) = if route.walks() {

                    // The one field consult stages only this verified walk's rows.
                    let mut argument_staged_reads = BTreeMap::new();
                    let mut local_staged_reads = BTreeMap::new();
                    let base_completion = crate::mir::resolved_control_flow::verify_function_completion_v1(input);
                    let local_route_sources = local_route::LocalRouteSourcesV1 {
                        owner_loan, selected, batch, parameter_contracts,
                        callable_result_classes: &callable_result_classes,
                        candidates: &candidates,
                        lexical_source_targets: &lexical_source_targets,
                        receiver_call_observations: &receiver_call_observations,
                        input,
                    };
                    match crate::mir::resolved_control_flow::verify_function_completion_with_new_homes_and_argument_observations_v1(
                        input, Some(base_completion), &new_sites,
                        batch_params()
                            .map(|row| (row.ordinal, row.binding, row.kind.clone(), row.demand)),
                        entry_home,
                        borrowed_formal_source.as_ref().ok().and_then(|source| {
                            source.lend_source_value_class_facts_v1(input.owner())
                        }),
                        &mut |site, binding| {
                            source_claims::ordinary_candidate_compatible_v1(&candidates, site, binding)
                        }, &mut |site| {
                            let direct = owner_loan
                                .is_some_and(|loan| loan.has_i64_call_abi(input, site));
                            let instance = is_app_main
                                && input.core().method_calls().any(|(call_site, call)| {
                                    call_site == site.site()
                                        && call.arguments().is_empty()
                                        && matches!(
                                            call.receiver(),
                                            crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1::Lexical(
                                                crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(_)
                                            )
                                        )
                                });
                            Ok(direct || instance)
                        }, &mut |site| {
                            // One question per Local call initializer: kind from name
                            // resolution, result class from the callee's own class source.
                            local_route_sources.route(site, &mut local_static_call)
                        }, &result_sites,
        &mut source_claims::field_sources_with_original_writes(
                            static_caller_key.as_ref(), parameter_contracts, instance_constructors,
                            receiver_proof, entry_home, &borrowed_i64_results, &borrowed_formal_source,
                            &candidates, &result_resolutions, Some(&field_write_claims), input,
                            (batch, selected, &callable_result_classes, &lexical_source_targets, &field_write_claims),
                            source_core_calls, &array_i64_field_sets,
                            Some(&mut argument_staged_reads), Some(&mut local_staged_reads),
                        ), &mut |site, actuals| {
                            source_claims::source_call_arguments_v1(
                                input, brands, batch, selected, instance_constructors, receiver_proof, entry_home,
                                &callable_result_classes, &field_write_claims, &lexical_source_targets, named_array_result_sources, &counted_array_sources, source_core_calls,
                                parameter_contracts, &candidates, &borrowed_formal_source, &static_source_sites,
                                &mut borrowed_formal_actuals, &borrowed_i64_results, &receiver_call_observations,
                                &seeds, site, actuals, app_main.is_some(), route.required_walk, &map_gets,
                            )
                        }, &mut source_claims::dominated_view_use_consult_v1(
                            &borrowed_formal_source, input, &borrowed_i64_results, &array_i64_field_sets,
                            instance_constructors, batch.ordinary_box_coverage(),
                        ), &mut |prestate| {
                            let loan = loop_issue::retain_selected_loop_product_v1(
                                input, prestate, &mut selected_loop_products, loop_policy,
                            );
                            Ok(loan)
                        }, &mut |site| Ok(callable_result_classes.object_return_qualification(site)))? {
                        Ok((
                            completion,
                            prefixes,
                            terminal_relation,
                            observations,
                            result_prefixes,
                        )) => {
                            if let Some(issue) = completion.cleanup().root_flow()
                                .and_then(|flow| flow.explicit_ownership_failure()) {
                                let reason = match issue {
                                    crate::mir::resolved_semantics::home_new_prefix::HomePrefixUnavailableV1::ArrayIndexKind(_) =>
                                        OrdinaryNewCoSealIssueV1::ArrayElement(
                                            crate::mir::resolved_value_profile::expression_class::INDEX_NOT_INTEGER.into()),
                                    _ => OrdinaryNewCoSealIssueV1::RootTerminalSource(issue),
                                };
                                return Err(reason);
                            }
                            field_reads::merge_staged_argument_field_reads(
                                &mut argument_field_reads,
                                input.owner(),
                                &observations,
                                argument_staged_reads,
                            )?;
                            field_reads::merge_staged_local_field_reads(
                                &local_field_reads,
                                input.owner(),
                                local_staged_reads,
                            )?;
                            if is_app_main {
                                if completion
                                    .cleanup()
                                    .root_flow()
                                    .is_some_and(|flow| flow.explicit_exits_only_ready())
                                {


                                    root_terminal_relation.extend(terminal_relation);
                                }
                                root_completion = Some(Ok(Rc::new(completion)));
                            } else {

                                let relation = retain_child_terminal_relations_v1(
                                    terminal_relation, owner, requests.has(ScanRequestV1::MapLiteral), |row| {
                                    let qualified = match row {
                                        TerminalRelationV1::Call(call) => local_static_call(&OwnedExprSiteV1::new(owner, call.call_site().clone()))?
                                            .is_some_and(|claim| claim.is_qualified_terminal()),
                                        _ => false,
                                    };
                                    Ok(qualified || callable_result_classes.retains_declared_borrowed_terminal_v1(row) || borrowed_formal_source.as_ref().is_ok_and(|source| source.retains_borrowed_formal_terminal_v1(row))
                                        || matches!(row, TerminalRelationV1::Call(call)
                                            if call.owner() == owner && static_caller_key.as_ref().is_some_and(|key|
                                                static_call_claims.current_owner_i64_source(key, call.call_site()).is_some()))
                                        // An instance call whose scalar result was lent by the package keeps
                                        // its relation when the callee's scalar proof verified; the root-home
                                        // exit later requires the same proof (`scalar-result-source-missing`).
                                        || matches!(row, TerminalRelationV1::Call(call)
                                            if call.owner() == owner && call.source_scalar().is_some_and(|loan|
                                                borrowed_i64_results.get(&loan.source().callee_owner()).is_some_and(|proof| proof.is_ok()))))
                                })?;
                                // An original nested-call walk may lend actual
                                // source facts without selecting an executable
                                // callable or issuing its physical header.
                                if selected.role_for_batch_slot(batch_slot).is_some() {
                                    seeds.push_completion_with_scalar_results(
                                        declaration, selected, Rc::new(completion), relation,
                                        Some(&borrowed_i64_results), Some(&callable_result_classes),
                                    ).map_err(OrdinaryNewCoSealIssueV1::CompletionSeed)?;
                                }
                            }
                            (prefixes, observations, result_prefixes)
                        }
                        Err(error) => {
                            if !is_app_main {
                                return Err(OrdinaryNewCoSealIssueV1::CompletionSeed(
                                    super::super::physical_header::CallablePhysicalHeaderIssueV1::Completion {
                                        _batch_slot: batch_slot, _issue: error,
                                    }));
                            }
                            root_completion = Some(Err(error));
                            prefixes_without_completion()
                        }
                    }
                } else {
                    plain_prefix.unwrap_or_else(prefixes_without_completion)
                };
                Ok((
                    candidates,
                    home_prefixes,
                    argument_observations,
                    result_resolutions,
                    result_prefixes,
                ))
            })
            .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)??;
        source_claims::append_source_claims(
            batch,
            instance_constructors,
            &field_residences,
            candidates,
            result_resolutions,
            home_prefixes,
            argument_observations,
            result_prefixes,
            &mut claims,
            &mut result_claims,
            &mut birth_abi_handoffs,
            &mut owned_field_children,
        )?;
    }
    drop(requires_scalar_source);
    super::field_array_read_source::retain_argument_reads(
        batch,
        selected,
        instance_constructors,
        &borrowed_i64_results,
        &array_i64_field_sets,
        &mut claims,
        &mut result_claims,
    )?;
    // Constructor (birth) rows are not batch declarations — they join
    // through the program-source loan, so the index collects them here.
    // Their owners never collide with declaration-owned claim sites;
    // the claimed set is still passed defensively.
    let claimed_sites: BTreeSet<OwnedExprSiteV1> = claims
        .iter()
        .map(|claim| claim.core().site().clone())
        .chain(result_claims.iter().map(|claim| claim.core.site.clone()))
        .collect();
    source_claims::collect_constructor_birth_sites_v1(
        batch,
        instance_constructors,
        &claimed_sites,
        &mut birth_site_index,
    )?;

    let mut ledger = OrdinaryNewClaimLedgerV1::issue(
        claims.into_boxed_slice(),
        result_claims.into_boxed_slice(),
        names,
        Rc::clone(parameter_contracts),
    );
    ledger.original_object_sources = Some(Rc::clone(
        instance_constructors.original_object_sources_v1(),
    ));
    ledger
        .retain_source_dynamic_member_calls_v1(dynamic_source_calls)
        .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)?;
    ledger.lexical_source_targets = Some(lexical_source_targets);
    ledger.borrowed_static_source_sites = Some(static_source_sites.map(
        StaticLocalSourceSelectionV1::pending,
    ));
    ledger.selected_loop_products = selected_loop_products;
    ledger.install_borrowed_formal_preparation_v1(
        borrowed_formal_source,
        borrowed_formal_actuals,
        borrowed_i64_results,
    );
    ledger.receiver_call_observations = receiver_call_observations;
    ledger.field_write_claims = field_write_claims;
    source_claims::install_result_classes_with_argument_loans_v1(
        &mut ledger,
        callable_result_classes,
    )?;
    ledger.array_i64_fields = array_i64_field_sets;
    ledger.birth_site_index = std::cell::RefCell::new(birth_site_index);
    ledger.root_completion = root_completion.map_or_else(Default::default, std::cell::OnceCell::from);
    ledger.argument_field_reads = field_reads::ArgumentFieldReadTableV1::issue(argument_field_reads);
    ledger.local_field_reads = local_field_reads;
    ledger.birth_abi_handoffs = std::cell::RefCell::new(birth_abi_handoffs);
    ledger.owned_field_children = owned_field_children;
    ledger.terminal_relation = std::rc::Rc::new(root_terminal_relation);
    ledger.retain_app_main_source_v1(app_main_source, batch, parameter_contracts)?;
    Ok((ledger, seeds.finish()))
}
