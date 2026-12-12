//! Source predicates selecting the existing homes-aware completion walk.
//! These borrow source claims; they issue no new type authority or ledger row.
use super::{
    terminal_home, BindingRefV1, OrdinaryNewCandidate, OrdinaryNewCoSealIssueV1, OwnedExprSiteV1,
    VerifiedInstanceConstructorSemanticBatchV1,
};
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;

pub(super) fn has_explicit_copy_source_v1(input: ResolvedFunctionLoweringInputV1<'_>) -> bool {
    input.function().expression_source().unaries().any(|row|
        row.is_explicit_copy_v1())
}

/// Publication requires original operand evidence for raw scalar operations
/// that the ordinary prefix cannot publish on its own.
pub(super) fn requires_scalar_operation_walk_v1(input: ResolvedFunctionLoweringInputV1<'_>) -> bool {
    use crate::mir::resolved_semantics::{
        borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1,
        home_new_prefix::ExpressionScalarOperationLoanV1,
    };

    input.function().expression_source().binaries().any(|row| {
        matches!(
            ExpressionScalarOperationLoanV1::original_integer_operator_law_v1(row.operator()),
            Some((crate::mir::BinaryOp::Sub | crate::mir::BinaryOp::Div | crate::mir::BinaryOp::Mod, _))
        ) || BorrowedIntegerComparisonSourceV1::at(input, row.site()).is_some()
    })
}

pub(super) fn has_print_expression_v1(input: ResolvedFunctionLoweringInputV1<'_>) -> bool {
    input.body_shape().is_some_and(|shape| {
        shape.statements().iter().any(|statement| {
            matches!(
                statement,
                crate::mir::resolved_semantics::BodyStatementShapeV1::Print { .. }
            )
        })
    })
}



/// Candidate collection and the completion walk select the same original
/// declarations. An unselected nested-call source still needs its own input
/// inventory; this grants no callable execution role.
pub(super) fn needs_declaration_walk_v1(
    batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    omitted_static_callers: &std::collections::BTreeMap<crate::mir::resolved_semantics::FunctionOwnerIdV1, crate::mir::builder::CanonicalSameModuleCallableKeyV1>,
    app_main: Option<u32>, slot: u32,
) -> Result<bool, OrdinaryNewCoSealIssueV1> {
    if selected.role_for_batch_slot(slot).is_some() || app_main == Some(slot) { return Ok(true); }
    // An omitted closed-App static owner gets no physical code, so its nested-call
    // sources need no input inventory; their failures must not stop the app.
    if batch.declarations().any(|row| row.batch_slot() == slot && omitted_static_callers.contains_key(&row.owner())) {
        return Ok(false);
    }
    batch.with_lowering_input(slot, crate::mir::resolved_semantics::home_new_prefix::requires_nested_call_argument_walk_v1)
        .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)
}

pub(super) fn has_map_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    has_map_formal: impl FnOnce() -> bool,
) -> bool {
    input.body_shape().is_some_and(|shape| {
        shape.expressions().iter().any(|row| {
            matches!(
                row,
                crate::mir::resolved_semantics::BodyExpressionShapeV1::MapLiteral { .. }
            )
        })
    }) || has_map_formal()
}

/// A me object-field initializer needs the verified walk's staged Alias
/// proof, which the plain seed / route-decision FieldGet cannot issue.
pub(super) fn has_me_object_field_read_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    instance_constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    candidates: &[OrdinaryNewCandidate],
    coverage: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    receiver_proof: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
) -> Result<bool, OrdinaryNewCoSealIssueV1> {
    let owner = input.owner();
    let function = input.function();
    let mut found = false;
    if let Some((me, _)) = receiver_proof {
        if let Some(shape) = input.body_shape() {
            for initializer in function.expression_source().initializers() {
                let Some(site) = initializer.initializer_site() else {
                    continue;
                };
                let Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                    object,
                    field,
                    ..
                }) = shape.expression_shape(site)
                else {
                    continue;
                };
                let receiver = match function.variable_ref(object) {
                    Some(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(receiver)) => {
                        receiver
                    }
                    _ => match shape.expression_shape(object) {
                        Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::Me {
                            receiver:
                                crate::mir::resolved_semantics::BodyMeReceiverV1::Lexical(binding),
                            ..
                        }) => *binding,
                        _ => continue,
                    },
                };
                if receiver != me {
                    continue;
                }
                let owned = OwnedExprSiteV1::new(owner, site.clone());
                match terminal_home::local_read_field(
                    instance_constructors,
                    candidates,
                    coverage,
                    receiver_proof,
                    &owned,
                    me,
                    None,
                    None,
                    field,
                )? {
                    Some(source) if matches!(source.result(),
                        crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Alias(_)
                    ) => {
                        found = true;
                        break;
                    }
                    _ => continue,
                }
            }
        }
    }
    Ok(found)
}

/// An original opaque Static local continuation must retain its observation in
/// the canonical verified root flow. Only original initializer/fact membership
/// selects the walk; no new local classifier or completed ledger is consulted.
pub(super) fn has_static_source_local_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &Result<std::collections::BTreeSet<OwnedExprSiteV1>, String>,
) -> bool {
    let Ok(source) = source else {
        return false;
    };
    input
        .function()
        .expression_source()
        .initializers()
        .any(|initializer| {
            initializer.initializer_site().is_some_and(|site| {
                source.contains(&OwnedExprSiteV1::new(input.owner(), site.clone()))
            })
        })
}

/// A source-bound Dynamic result stored in a Local must pass through the
/// completion walk: that walk owns both its invocation actual and any
/// source-loop product selected from the same body. This predicate only
/// matches the already-admitted exact result site to its original Local
/// initializer; it issues no carrier or execution authority.
/// An unannotated callable with an original Dynamic value Return needs the
/// same expression walk that verifies the origin and the pending result.
pub(super) fn has_dynamic_return_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> bool {
    input.has_unannotated_result_v1()
        && calls.iter().any(|row| row.owner() == input.owner())
        && input.body_shape().and_then(|shape|
            super::super::verified_value_return_sites(input, shape)).is_some_and(|sites| {
            !sites.is_empty() && sites.iter().all(|site| calls.iter().any(|row|
                row.owner() == input.owner() && row.result_site() == site))
        })
}

pub(super) fn has_dynamic_local_initializer_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> bool {
    calls.iter().any(|call| {
        call.owner() == input.owner()
            && input.function().expression_source().initializers().any(|initializer| {
                initializer.initializer_site() == Some(call.result_site())
                    && matches!(
                        initializer.declaration_site(),
                        crate::mir::resolved_semantics::SourceBindingSiteV1::Local { .. }
                    )
            })
    })
}

/// Keep the existing plain root literal path separate from a selected Static
/// continuation's canonical root flow. This predicates source membership only.
pub(super) fn plain_main_integer_result_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    is_main: bool,
    no_sites: bool,
    no_map_or_owner_loan: bool,
    source: &Result<std::collections::BTreeSet<OwnedExprSiteV1>, String>,
) -> bool {
    is_main
        && no_sites
        && no_map_or_owner_loan
        && !has_static_source_local_v1(input, source)
        && !input.function().declaration_sites().any(|site| {
            matches!(
                site,
                crate::mir::resolved_semantics::SourceBindingSiteV1::Receiver
            )
        })
        && input
            .forest()
            .ordered_capture_demands(input.owner())
            .is_empty()
}

/// Original Instance input and borrowed Call results require the same full walk.
/// No finished input or physical entry is used to choose its own prerequisites.
pub(super) fn has_original_borrowed_walk_v1(
    source: &Result<super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1, String>,
    catalog: &super::super::super::model::OwnedCallableParameterContractsV1,
    targets: &super::super::lexical_instance_call::PreparedLexicalInstanceCallSourceTargetsV1,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
) -> Result<bool, OrdinaryNewCoSealIssueV1> {
    // Taking a declared object owns an exit obligation even when the body
    // never reads it. Plain scalar Completion cannot drop that obligation.
    let take_entry = catalog.iter().filter(|row| row.owner == owner)
        .any(|row| row.parameters.iter().any(|formal| formal.takes_declared_object_v1()));
    let local = targets.as_ref().is_ok_and(|rows| {
        rows.iter()
            .filter_map(|row| row.as_ref().ok()?.as_ref())
            .any(|target| {
                target.call_site().owner() == owner
                    && target.borrowed_nullable_call_source().is_some()
                    || target.callee_owner() == owner && target.borrowed_nullable_local_source()
                        .is_some_and(|loan| loan.result_support_v1() == crate::mir::instruction::BorrowedResultSupportV1::Receiver)
            })
    });
    let Ok(source) = source else {
        return Ok(local || take_entry);
    };
    // The original Unit return demand needs the same complete source Home
    // walk even for an otherwise empty body or a bare Return. Plain control
    // Completion alone does not supply an exit's cleanup obligations.
    let unit = source.requires_unit_return_walk_v1(owner);
    super::super::lexical_instance_call::original_borrowed_instance_input_completion_needed_v1(
        source, catalog, owner,
    )
    .map(|input| {
        input
            || take_entry
            || local
            || unit
            || catalog.for_owner(owner).any(|contract| contract.parameters.iter()
                .any(|formal| source.requires_carrier_integer_check_v1(formal.binding)))
            || source.requires_named_array_holder_walk_v1(owner)
            || source.borrowed_formal_return_target_v1(owner)
    })
    .map_err(|(site, issue)| OrdinaryNewCoSealIssueV1::BorrowedFormalIngress { site, issue })
}

/// Original typed Static edges demand complete caller/callee source analysis.
/// `caller` is a selected callable of this batch (same slot and identity) or the
/// checked app main. `key` pins the expected cataloged caller key when known.
fn caller_is_selected_or_checked_main_v1(
    batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    main: Option<&super::super::lexical_instance_call::BorrowedAppMainSourceLoanV1<'_>>,
    caller: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1<'_>,
    key: Option<&hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>,
) -> bool {
    let slot = caller.batch_slot();
    let at_slot = match key {
        Some(key) => selected.batch_slot(&crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key.clone())) == Some(slot),
        None => selected.key_for_batch_slot(slot).is_some_and(|key| selected.batch_slot(&key) == Some(slot)),
    };
    (at_slot && selected.identity_for_batch_slot(slot).is_some_and(|identity| identity.same_as(caller.identity())))
        || main.is_some_and(|main| main.caller_source_ref_v1()
            .checked_caller_key(batch, contracts, caller.owner(), slot)
            .is_ok_and(|checked| key.is_none_or(|key| checked == key)))
}

/// This is preparation only: it grants no execution row or module participant.
pub(super) fn typed_static_walk_owners_v1(
    source: &Result<super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1, String>,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    main: Option<&super::super::lexical_instance_call::BorrowedAppMainSourceLoanV1<'_>>,
    batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> Result<
    std::collections::BTreeSet<crate::mir::resolved_semantics::FunctionOwnerIdV1>,
    OrdinaryNewCoSealIssueV1,
> {
    let mut owners = std::collections::BTreeSet::new();
    let Ok(source) = source else {
        return Ok(owners);
    };
    for original in source.original_static_sources_v1() {
        let Ok(original) = original else { continue };
        let carries_dynamic = original.carries_owned_dynamic_result_v1();
        if !carries_dynamic && ((original.qualified_carried_result_v1().is_none()
            && !original.is_current_owner_i64_source_v1())
            || !original.has_exact_i64_inputs_v1())
        {
            continue;
        }
        let Some(caller) = batch
            .declarations()
            .find(|row| row.owner() == original.call_site().owner())
        else {
            continue;
        };
        if !carries_dynamic {
            // The existing direct scalar writer takes a bound local initializer.
            if caller.mode() != crate::mir::callable_semantic_batch::ResolvedCallableDeclarationModeV1::StaticBoxMethod {
                continue;
            }
            let genuine_local = batch
                .with_lowering_input(caller.batch_slot(), |input| {
                    input
                        .function()
                        .expression_source()
                        .initializers()
                        .any(|initializer| {
                            initializer.initializer_site() == Some(original.call_site().site())
                                && matches!(
                                    initializer.declaration_site(),
                                    crate::mir::resolved_semantics::SourceBindingSiteV1::Local { .. }
                                )
                        })
                })
                .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)?;
            if !genuine_local {
                continue;
            }
        }
        let target =
            crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(original.target().clone());
        if selected.batch_slot(&target) != Some(original.target_batch_slot()) {
            continue;
        }
        let Some(callee) = batch
            .declarations()
            .find(|row| row.batch_slot() == original.target_batch_slot())
        else {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        };
        if callee.owner() != original.callee_owner()
            || !selected
                .identity_for_batch_slot(callee.batch_slot())
                .is_some_and(|identity| identity.same_as(callee.identity()))
            || !original.catalog_brand().is_same(selected.catalog_brand())
        {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        }
        if caller_is_selected_or_checked_main_v1(batch, selected, contracts, main, &caller, Some(original.caller())) {
            owners.extend([caller.owner(), callee.owner()]);
        }
    }
    Ok(owners)
}

/// Original reaching definitions of static arguments that need a callee
/// result before the caller can install its local. These sites only order the
/// existing declaration walk; Completion still proves each result.
fn original_static_argument_result_sites_v1<'a>(
    input: ResolvedFunctionLoweringInputV1<'a>,
    consumer: &'a crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1,
) -> impl Iterator<Item = OwnedExprSiteV1> + 'a {
    use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
    use crate::mir::resolved_semantics::{
        source_value_flow::SourceValueOriginV1, ResolvedLexicalRefV1,
    };

    let function = input.function();
    let flow = function.expression_source().value_flow();
    consumer
        .parameters()
        .iter()
        .zip(consumer.argument_sites())
        .filter_map(move |(parameter, site)| {
            if parameter.kind != CallableParameterContractKindV1::OpaqueHandle {
                return None;
            }
            let flow = flow?;
            let (binding, value) = flow.read_at(site)?;
            if function.variable_ref(site) != Some(ResolvedLexicalRefV1::Local(binding))
                || flow.read_has_no_normal_flow(site)
            {
                return None;
            }
            let origin = flow.alias_origin(value, |read| function.variable_ref(read))?;
            let SourceValueOriginV1::Expression(producer) = flow.origin(origin)? else {
                return None;
            };
            Some(OwnedExprSiteV1::new(input.owner(), producer.clone()))
        })
}

/// One declaration walk, with original lifecycle result dependencies before callers.
/// The graph orders existing loans; it creates no Completion or result authority.
pub(super) fn text_completion_order_v1<'a>(
    source: &Result<super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1, String>,
    results: &super::super::lexical_instance_call::BorrowedResultCohortV1,
    lexical_targets: &super::super::lexical_instance_call::PreparedLexicalInstanceCallSourceTargetsV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    main: Option<&super::super::lexical_instance_call::BorrowedAppMainSourceLoanV1<'_>>,
    batch: &'a crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> Result<
    Vec<crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1<'a>>,
    OrdinaryNewCoSealIssueV1,
> {
    let declarations: Vec<_> = batch.declarations().collect();
    let Ok(source) = source else {
        return Ok(declarations);
    };
    let mut dependencies = std::collections::BTreeMap::<u32, Vec<u32>>::new();
    let declarations_by_owner: std::collections::BTreeMap<_, _> =
        declarations.iter().map(|row| (row.owner(), row.batch_slot())).collect();
    let mut argument_results = std::collections::BTreeSet::new();
    for consumer in source.original_static_input_sources_v1() {
        let Some(&caller_slot) = declarations_by_owner.get(&consumer.call_site().owner()) else {
            continue;
        };
        batch
            .with_lowering_input(caller_slot, |input| {
                argument_results.extend(original_static_argument_result_sites_v1(input, consumer));
            })
            .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)?;
    }
    for original in source.original_static_input_sources_v1() {
        let Some(caller) = declarations
            .iter()
            .find(|row| row.owner() == original.call_site().owner())
        else {
            continue;
        };
        let key =
            crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(original.target().clone());
        if selected.batch_slot(&key) != Some(original.target_batch_slot()) {
            continue;
        }
        let Some(callee) = declarations
            .iter()
            .find(|row| row.batch_slot() == original.target_batch_slot())
        else {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        };
        if callee.owner() != original.callee_owner()
            || !selected
                .identity_for_batch_slot(callee.batch_slot())
                .is_some_and(|identity| identity.same_as(callee.identity()))
            || !original.catalog_brand().is_same(selected.catalog_brand())
        {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        }
        if !caller_is_selected_or_checked_main_v1(batch, selected, contracts, main, &caller, Some(original.caller())) {
            continue;
        }
        let required = batch
            .with_lowering_input(callee.batch_slot(), |input| {
                source.requires_text_return_walk_v1(input, results, None)
            })
            .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)?;
        if (required || original.carries_owned_dynamic_result_v1()
            || argument_results.contains(original.call_site()))
            && caller.batch_slot() != callee.batch_slot()
        {
            let children = dependencies.entry(caller.batch_slot()).or_default();
            if !children.contains(&callee.batch_slot()) {
                children.push(callee.batch_slot());
            }
        }
    }
    for target in source.original_instance_source_targets_v1() {
        let Some(caller) = declarations.iter().find(|row| row.owner() == target.call_site().owner()) else { continue; };
        let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(target.target().clone());
        if selected.batch_slot(&key) != Some(target.target_batch_slot()) { continue; }
        if !caller_is_selected_or_checked_main_v1(batch, selected, contracts, main, caller, None) { continue; }
        let Some(callee) = declarations.iter().find(|row| row.batch_slot() == target.target_batch_slot()) else {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        };
        if callee.owner() != target.callee_owner()
            || !selected.identity_for_batch_slot(callee.batch_slot()).is_some_and(|identity| identity.same_as(callee.identity())) {
            return Err(OrdinaryNewCoSealIssueV1::BatchLoan);
        }
        // Optional ordering information is never an admission or a new veto.
        if !results.original_return_source_v1(&callee.owner()).is_ok_and(|row|
            row.is_some_and(|row| row.is_text_return_v1(source))) { continue; }
        if caller.batch_slot() != callee.batch_slot() {
            let children = dependencies.entry(caller.batch_slot()).or_default();
            if !children.contains(&callee.batch_slot()) { children.push(callee.batch_slot()); }
        }
    }
    // A selected lexical result consumer also needs the callee's already
    // issued completion row. This edge only schedules existing source owners;
    // it does not classify the result or grant call execution.
    if let Ok(lexical_targets) = lexical_targets {
        for row in lexical_targets {
            let Ok(Some(target)) = row.as_ref() else { continue };
            if !target.uses_existing_borrowed_result_v1()
                || target.target().namespace()
                    != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
            {
                continue;
            }
            let Some(caller) = declarations
                .iter()
                .find(|row| row.owner() == target.call_site().owner())
            else {
                continue;
            };
            let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
                target.target().clone(),
            );
            if selected.batch_slot(&key) != Some(target.target_batch_slot()) {
                continue;
            }
            let Some(callee) = declarations
                .iter()
                .find(|row| row.batch_slot() == target.target_batch_slot())
            else {
                continue;
            };
            if callee.owner() != target.callee_owner()
                || !selected
                    .identity_for_batch_slot(callee.batch_slot())
                    .is_some_and(|identity| identity.same_as(callee.identity()))
            {
                continue;
            }
            if !caller_is_selected_or_checked_main_v1(batch, selected, contracts, main, caller, None) {
                continue;
            }
            if caller.batch_slot() != callee.batch_slot() {
                let children = dependencies.entry(caller.batch_slot()).or_default();
                if !children.contains(&callee.batch_slot()) {
                    children.push(callee.batch_slot());
                }
            }
        }
    }
    fn visit(
        slot: u32,
        dependencies: &std::collections::BTreeMap<u32, Vec<u32>>,
        visited: &mut std::collections::BTreeSet<u32>,
        order: &mut Vec<u32>,
    ) {
        // Visiting a cycle grants nothing: its unfinished callee still has no
        // result row. Existing source/result refusals remain responsible for it.
        if !visited.insert(slot) {
            return;
        }
        if let Some(children) = dependencies.get(&slot) {
            for &child in children {
                visit(child, dependencies, visited, order);
            }
        }
        order.push(slot);
    }
    let mut visited = std::collections::BTreeSet::new();
    let mut order = Vec::with_capacity(declarations.len());
    for declaration in &declarations {
        visit(
            declaration.batch_slot(),
            &dependencies,
            &mut visited,
            &mut order,
        );
    }
    order
        .into_iter()
        .map(|slot| {
            declarations
                .iter()
                .find(|row| row.batch_slot() == slot)
                .copied()
                .ok_or(OrdinaryNewCoSealIssueV1::BatchLoan)
        })
        .collect()
}

/// A known nullable result needs the same terminal/cleanup evidence even without a New site.
pub(super) fn has_nullable_result_v1(
    facts: &super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    slot: u32,
) -> bool {
    let Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) = selected.key_for_batch_slot(slot) else { return false; };
    matches!(facts.result_catalog_v1().and_then(|catalog| catalog.kind(key)),
        Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Nullable))
}
