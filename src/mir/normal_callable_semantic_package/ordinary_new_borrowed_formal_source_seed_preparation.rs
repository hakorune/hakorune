//! Prepare original formal actuals before result and receiver eligibility.
use super::*;

/// Actual sites are classified once, before result/receiver eligibility.
/// PendingStored retains its complete original ordered input without a loan.
#[allow(clippy::too_many_arguments)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn prepare_original_formal_seeds_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    entry_home_loans: &crate::mir::resolved_semantics::VerifiedInstanceEntryHomeCatalogV1,
    constructors: &crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1,
    results: &super::super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    candidates: &BTreeMap<
        u32,
        Result<
            Vec<super::super::super::super::candidate::OrdinaryNewCandidate>,
            super::super::super::super::OrdinaryNewCoSealIssueV1,
        >,
    >,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    definitions: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    inventory: &BorrowedIncomingInventoryV1,
    guarded: &BTreeMap<(OwnedExprSiteV1, u32), BorrowedGuardedActualV1>,
    static_claims: Option<&crate::mir::normal_callable_semantic_package::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1>,
    array_i64_fields: &BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    array_field_write_candidates: &[super::super::super::super::array_i64_fields::ArrayFieldWriteCandidateV1],
    array_field_get_candidates: &[super::super::super::super::array_i64_fields::ArrayFieldGetCandidateV1],
    app_main: Option<AppMainSourceRefV1<'_>>,
    omitted: &BTreeMap<FunctionOwnerIdV1, CanonicalSameModuleCallableKeyV1>,
    fields: Option<&crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_write_claim::OrdinaryNewFieldWriteClaimsV1>,
    dynamic_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> Result<OriginalFormalSeedProductV1, String> {
    // Borrow a checked source Array read before selecting Text operand premises.
    // No SUM/Completion lookup, second inventory or target is created here.
    let field_array_access = |input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        method: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>| {
        let Some(fields) = fields else { return Ok(None); };
        let Some(declaration) = batch.unique_declaration_for_owner(input.owner())
            .map_err(|_| freeze("array-read/caller-source-drift"))? else { return Ok(None); };
        let Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(caller)) = selected.key_for_batch_slot(declaration.batch_slot())
            else { return Ok(None); };
        // An existing exact Integer Element source keeps its own result
        // owner; a generic Dynamic receipt must not supersede that source.
        if crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_array_read_source::capture_exact_get(
            input, caller, method.site(), selected, batch, constructors, array_i64_fields)?.is_some() { return Ok(None); }
        crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_array_read_source::capture_exact_read(
            input, caller, method.site(), selected, batch, constructors, fields)
    };
    // A successful field expression on a stored Map payload borrows the
    // existing all-writer node. Receiver null/lifetime checks remain executable.
    let read_value = |input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        caller: &CanonicalSameModuleCallableKeyV1, site: &SourceExprSiteV1| -> Option<OriginalFormalActualSeedV1> {
        use crate::mir::resolved_semantics::{BindingKindV1, BodyExpressionShapeV1 as Shape, ResolvedLexicalRefV1 as Ref};
        use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1 as Origin;
        let fields = fields?;
        match results.declared_read_source_at_v1(batch, selected, fields, contracts, input, site, app_main, Some(caller)) {
            Ok(Some(read)) => return Some(OriginalFormalActualSeedV1::DeclaredRead(read)),
            Err(_) => return Some(OriginalFormalActualSeedV1::Conflict),
            Ok(None) => {},
        }
        let Shape::FieldAccess { object, field, .. } = input.body_shape()?.expression_shape(site)? else { return None; };
        let Ref::Local(binding) = input.function().variable_ref(object)? else { return None; };
        if binding.owner() != input.owner()
            || *object != crate::mir::resolved_semantics::SourcePathV1::from_node(site.node())
                .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Receiver).expr() { return None; }
        if !super::super::actual_seed::uncaptured_source_binding_v1(input, binding) { return None; }
        if input.function().binding(binding).is_some_and(|row| matches!(row.kind(), BindingKindV1::Parameter { .. })) {
            let flow = input.function().expression_source().value_flow()
                .filter(|flow| flow.owner() == input.owner() && flow.is_complete())?;
            let value = flow.read(object, binding)?;
            if !matches!(flow.origin(value), Some(Origin::Entry(original)) if *original == binding)
                || contracts.iter().filter(|row| row.owner == input.owner()
                    && row.parameters.iter().any(|formal| formal.binding == binding)).count() != 1 {
                return None;
            }
            let declaration = super::super::super::super::array_i64_fields::coverage_unique_i64_field_source(
                constructors, batch.ordinary_box_coverage(), field)?;
            if declaration.declared_type_name() != Some("i64") { return None; }
            let mut class = None;
            for row in batch.ordinary_box_coverage().rows() {
                if constructors.object_for(row).ok()? == declaration.field().object() {
                    if class.replace(row.name()).is_some() { return None; }
                }
            }
            let class = class?;
            let source = fields.value_source(class, field)?.as_ref().ok()?;
            if !source.same_inventory(fields) || source.field() != declaration.field() { return None; }
            return Some(OriginalFormalActualSeedV1::FormalField {
                read: OwnedExprSiteV1::new(input.owner(), site.clone()), formal: binding,
                class: class.into(), source: Rc::clone(source),
            });
        }
        // A Text field of the entry receiver or of a locally constructed object closes through the
        // field's own all-writer node (the same node a stored Map payload read uses).
        let owner_class: Option<Box<str>> = batch.unique_declaration_for_owner(input.owner()).ok().flatten().and_then(|declaration| {
            let slot = declaration.batch_slot();
            candidates.get(&slot).and_then(|rows| rows.as_ref().ok())
                .and_then(|rows| rows.iter().find(|candidate| candidate.destination == binding).map(|candidate| candidate.class.clone()))
                .or_else(|| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                    selected, batch, entry_home_loans.for_batch_slot(slot), slot)
                    .filter(|(root, _)| *root == binding).map(|(_, row)| row.name().into()))
        });
        if let Some(class) = owner_class {
            let source = fields.value_source(&class, field)?.as_ref().ok()?;
            if !source.same_inventory(fields)
                || !super::super::super::super::TextFieldValueSourceV1::declaration_admits_v1(source.declared_type_name()) { return None; }
            return Some(OriginalFormalActualSeedV1::FieldText { read: OwnedExprSiteV1::new(input.owner(), site.clone()), source: Rc::clone(source) });
        }
        let initializer = super::super::super::super::result_class_claim::sole_initializer_site(input.function(), binding)?;
        let flow = input.function().expression_source().value_flow()
            .filter(|flow| flow.owner() == input.owner() && flow.is_complete())?;
        let value = flow.read(object, binding)?;
        if !matches!(flow.origin(value), Some(Origin::Expression(original)) if original == &initializer) { return None; }
        let declaration = batch.unique_declaration_for_owner(input.owner()).ok().flatten()?;
        let slot = declaration.batch_slot();
        let receiver = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
            selected, batch, entry_home_loans.for_batch_slot(slot), slot);
        let get = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::StoredMapGetSourceLoanV1::issue_for_site_v1(
            input, &OwnedExprSiteV1::new(input.owner(), initializer), batch, selected, constructors,
            receiver, entry_home_loans.for_batch_slot(slot), results, fields).ok()??;
        let payload = get.payload_source_v1();
        let source = fields.value_source(payload.payload_class_v1(), field)?.as_ref().ok()?;
        if !source.same_inventory(fields) || source.field().object() != payload.payload_object_v1() { return None; }
        Some(OriginalFormalActualSeedV1::MapField { read: OwnedExprSiteV1::new(input.owner(), site.clone()), get: Box::new(get), source: Rc::clone(source) })
    };
    let mut new_calls = new_seeds::OriginalNewSeedsV1::default();
    for declaration in batch.declarations() {
        let slot = declaration.batch_slot();
        let root_owner = declaration.owner();
        let local_candidates = candidates
            .get(&slot)
            .and_then(|rows| rows.as_ref().ok())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let receiver = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
            selected, batch, entry_home_loans.for_batch_slot(slot), slot,
        );
        let observed = batch.with_lowering_input(slot, |root| {
            for (owner, _) in root.forest().semantic_owners() {
                match batch.with_owner_lowering_input(slot, owner, |input| {
                    let source_context = if owner == root_owner {
                        OriginalActualSourceContextV1::checked(
                            crate::mir::normal_callable_semantic_package::original_call_source::OriginalCallSourceCallerV1::Declaration { batch_slot: slot },
                            input, batch, selected, contracts, static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value))
                    } else { None };
                    new_calls.observe(input, batch, constructors, static_claims, selected, array_i64_fields, |site| {
                        classify_original_actual_seed_in_scope(input, batch, selected, results, owner,
                            if owner == root_owner { local_candidates } else { &[] },
                            if owner == root_owner { receiver } else { None },
                            definitions, contracts, site, None, Some(inventory), source_context.as_ref())
                    })
                }) {
                    Ok(result) => result?,
                    Err(_) => new_calls.missing_owner(),
                }
            }
            Ok::<(), String>(())
        });
        match observed {
            Ok(result) => result?,
            Err(_) => new_calls.missing_owner(),
        }
    }
    let observed = batch.with_normal_program_source_loan(|loan| {
        for constructor in constructors.rows() {
            for (owner, _) in constructor.forest().semantic_owners() {
                match constructor.lowering_input_for_owner(loan.program(), owner) {
                    Ok(input) => {
                    let source_context = if constructor.kind() == crate::parser::ConstructorSourceKindV1::Birth
                        && constructor.forest().roots() == [owner] {
                        OriginalActualSourceContextV1::checked(
                            crate::mir::normal_callable_semantic_package::original_call_source::OriginalCallSourceCallerV1::Constructor { row: constructor, input },
                            input, batch, selected, contracts, static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value))
                    } else { None };
                    new_calls.observe(input, batch, constructors, static_claims, selected, array_i64_fields, |site| {
                        if let Some(origin) = new_seeds::stable_constructor_formal_v1(input, site, constructors) {
                            OriginalFormalActualSeedV1::Forward { origin, declared_constraint: None }
                        } else {
                            classify_original_actual_seed_in_scope(input, batch, selected, results, owner,
                                &[], None, definitions, contracts, site, None, Some(inventory), source_context.as_ref())
                        }
                    })?; },
                    Err(_) => new_calls.missing_owner(),
                }
            }
        }
        Ok::<(), String>(())
    });
    match observed {
        Ok(result) => result?,
        Err(_) => new_calls.missing_owner(),
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for (call, legacy) in inventory.source_rows_with_legacy_v1() {
        if !seen.insert(call.call.clone()) {
            return Err(freeze("borrowed-view/duplicate-original-call"));
        }
        let caller = call.call.owner();
        let seeds = crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, caller, |context, input| -> Result<Vec<_>, String> {
                let original = input.function().method_call(call.call.site())
                    .ok_or_else(|| freeze("borrowed-view/original-call"))?;
                context.constructor_key_for_call(&call.call, original)?;
                if original.selector() != call.source.target().name()
                    || original.arity() != call.source.target().arity()
                    || original.arguments().iter().map(|argument| argument.site()).ne(call.source.argument_sites().iter())
                { return Err(freeze("borrowed-view/original-call-identity")); }
                let source_context = OriginalActualSourceContextV1::checked(context, input, batch, selected, contracts,
                    static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value)).map(|context| context.for_point_premise());
                let slot = context.declaration_slot();
                let candidates = slot.and_then(|slot| candidates.get(&slot)).and_then(|rows| rows.as_ref().ok())
                    .map(Vec::as_slice).unwrap_or(&[]);
                let receiver = slot.and_then(|slot| contracts.for_owner(caller).next()
                    .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                    .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                        selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                call.arguments.iter().map(|(ordinal, site, _)| {
                    let actual = OwnedExprSiteV1::new(caller, site.clone());
                    if let Some(construction) = input.function().expression_source().construction(site) {
                        if call.source.accepts_fresh_take_source_v1(*ordinal, construction, contracts)
                            && new_calls.nominal_class_at_v1(&actual) == Some(construction.class())
                        {
                            return Ok(OriginalFormalActualSeedV1::Class(construction.class().into()));
                        }
                    }
                    if let Some(source) = classify_returned_field_seed_v1(
                        results, batch, selected, constructors, inventory,
                        &OwnedExprSiteV1::new(caller, site.clone()),
                    )? { return Ok(source); }
                    if slot.is_none() {
                        if let Some(origin) = new_seeds::stable_constructor_formal_v1(input, site, constructors) {
                            return Ok(OriginalFormalActualSeedV1::Forward { origin, declared_constraint: None });
                        }
                    }
                    Ok(classify_original_actual_seed_in_scope(input, batch, selected, results, caller,
                        candidates, receiver, definitions, contracts, site,
                        guarded.get(&(call.call.clone(), *ordinal)).map(|fact| (fact, &call.call, *ordinal)), Some(inventory), source_context.as_ref()))
                }).collect::<Result<Vec<_>, String>>()
            })??;
        rows.push(OriginalCallSeedsV1 {
            incoming: call.clone(),
            legacy,
            seeds: seeds.into_boxed_slice(),
        });
    }
    let mut product = OriginalFormalSeedProductV1 {
        original_uses: None,
        carrier_inputs: BTreeMap::new(),
        original_use_owners: contracts
            .iter()
            .filter(|row| {
                matches!(
                    row.mode,
                    CallableParameterDeclarationModeV1::StaticBoxMethod
                        | CallableParameterDeclarationModeV1::InstanceBoxMethod
                ) && row
                    .parameters
                    .iter()
                    .any(|formal| formal.kind.is_ordinary_borrowed_handle())
            })
            .map(|row| row.owner)
            .collect(),
        rows: rows.into_boxed_slice(),
        owners: inventory.registered_owners_v1().clone(),
        source_owners: inventory.source_registered_owners_v1().clone(),
        sum_vetoes: inventory.sum_vetoed_owners_v1(),
        source_refusals: inventory.source_refusals_v1(),
        source_vetoes: inventory.source_vetoed_owners_v1(),
        definition_owners: definitions.keys().copied().collect(),
        source_integers: None,
        source_i64s: None,
        source_objects: None,
        source_sums: None,
        ordinary_core: BTreeMap::new(),
        new_calls: Rc::new(new_calls),
    };
    product.source_integers = Some(SourceIntegerDomainV1 {
        members: product
            .project_v1(
                batch,
                constructors,
                contracts,
                inventory,
                FormalDomainProjectionV1::SourceInteger,
            )?
            .1,
        new_calls: Rc::clone(&product.new_calls),
    });
    product.source_i64s = Some(SourceIntegerDomainV1 {
        members: product
            .project_v1(
                batch,
                constructors,
                contracts,
                inventory,
                FormalDomainProjectionV1::SourceI64,
            )?
            .1,
        new_calls: Rc::clone(&product.new_calls),
    });
    // These roots demand original expression analysis only. They contribute no
    // incoming argument, formal value or constraint to the source domain.
    let mut expression_roots = Vec::new();
    let mut source_flows = BTreeMap::new();
    for declaration in batch.declarations().filter(|row| product.source_owners.contains(&row.owner())
        || selected.key_for_batch_slot(row.batch_slot()).is_some()
            && contracts.iter().any(|contract| contract.owner == row.owner() && contract.batch_slot == row.batch_slot())
            && selected.identity_for_batch_slot(row.batch_slot()).is_some_and(|identity| identity.same_as(row.identity()))
        || app_main.is_some_and(|main| main.checked_caller_key(batch, contracts, row.owner(), row.batch_slot()).is_ok())
        || inventory.source_rows_v1().any(|incoming| incoming.call.owner() == row.owner()
            && matches!(&incoming.source, super::super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original)
                if original.parameters().iter().any(|formal| matches!(formal.kind, CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64()))
                    && selected.batch_slot(&crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(original.caller().clone())) == Some(row.batch_slot())
                    && selected.identity_for_batch_slot(row.batch_slot()).is_some_and(|identity| identity.same_as(row.identity()))))) {
        crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, declaration.owner(), |context, input| -> Result<(), String> {
                let Some(source_context) = OriginalActualSourceContextV1::checked(context, input, batch, selected, contracts,
                    static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value)).map(|context| context.for_point_premise()) else { return Ok(()) };
                if let Some(flow) = input.function().expression_source().value_flow() {
                    source_flows.insert(input.owner(), std::sync::Arc::clone(flow));
                }
                let local_candidates = context.declaration_slot().and_then(|slot| candidates.get(&slot))
                    .and_then(|rows| rows.as_ref().ok()).map(Vec::as_slice).unwrap_or(&[]);
                let receiver = context.declaration_slot().and_then(|slot| contracts.for_owner(input.owner()).next()
                    .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                    .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                        selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                for initializer in input.function().expression_source().initializers().filter(|row|
                    matches!(row.declaration_site(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { .. })) {
                    let Some(site) = initializer.initializer_site() else { continue };
                    expression_roots.push(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                        local_candidates, receiver, definitions, contracts, site, None, Some(inventory), Some(&source_context)));
                }
                // Every statement expression asks the same original Core/SUM
                // analysis. A demand grants neither execution nor ownership.
                if let Some(shape) = input.body_shape() {
                    let ledger = input.forest().callable_source_ledger(input.owner())
                        .map_err(|_| freeze("source-sum/caller-owner"))?;
                    for statement in shape.statements() {
                        let Ok(Some(plan)) = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                            &ledger, shape, statement.site()) else { continue; };
                        let Some(site) = plan.root().expression_site() else { continue; };
                        expression_roots.push(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                            local_candidates, receiver, definitions, contracts, site, None, Some(inventory), Some(&source_context)));
                    }
                }
                // Conditions demand original Core analysis too; their Bool
                // root is not an incoming value or execution permission.
                use crate::mir::resolved_value_profile::expression_plan::{
                    condition_expression_source_plan_v1, loop_condition_expression_source_plan_v1,
                };
                for plan in input.function().if_region_sites().map(|site| condition_expression_source_plan_v1(input, site))
                    .chain(input.function().loop_sites().map(|site| loop_condition_expression_source_plan_v1(input, site))) {
                    let Ok(plan) = plan else { continue };
                    expression_roots.push(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                        local_candidates, receiver, definitions, contracts, plan.nodes()[0].site(), None, Some(inventory), Some(&source_context)));
                }
                // Plain rebind RHSs demand the same original expression/Core
                // analysis as Local initializers. This grants no destination,
                // Home or execution permission; the current Prefix seals those.
                if let Some(shape) = input.body_shape() {
                    for assignment in shape.assignment_sources().iter().filter(|assignment|
                        assignment.form() == crate::mir::resolved_semantics::ResolvedAssignmentFormV1::Plain
                            && matches!(input.function().assignment_target(assignment.target_site()),
                                Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::BindingRebind(binding)) if binding.owner() == input.owner())) {
                        expression_roots.push(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                            local_candidates, receiver, definitions, contracts, assignment.value_site(), None, Some(inventory), Some(&source_context)));
                    }
                }
                // Field RHS reads borrow solved original points from this SAME
                // graph; no new formal incoming or independent classifier.
                if let Some(shape) = input.body_shape() {
                    for assignment in shape.assignment_sources().iter().filter(|assignment|
                        assignment.form() == crate::mir::resolved_semantics::ResolvedAssignmentFormV1::Plain
                            && matches!(input.function().assignment_target(assignment.target_site()),
                                Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::FieldWrite { .. }))) {
                        let prefix = assignment.value_site().node().segments();
                        for (site, binding) in input.function().variable_refs().filter(|(site, _)|
                            site.node().segments().starts_with(prefix)) {
                            let crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding) = binding else { continue };
                            let legacy = classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                                local_candidates, receiver, definitions, contracts, site, None, Some(inventory), Some(&source_context));
                            let value = source_flows.get(&input.owner()).filter(|flow| flow.is_complete()
                                && super::super::actual_seed::uncaptured_source_binding_v1(input, *binding))
                                .and_then(|flow| flow.read(site, *binding));
                            expression_roots.push(OriginalFormalActualSeedV1::PointValue { owner: input.owner(), value, legacy: Box::new(legacy) });
                        }
                    }
                }
                // Static result classification does not walk its actuals.
                // Demand those original typed argument roots separately; this
                // adds no incoming constraint or formal-domain membership.
                for incoming in inventory.source_rows_v1().filter(|row| row.call.owner() == input.owner()) {
                    let super::super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) = &incoming.source else { continue };
                    if !input.function().method_call_source_v1(original.call_site().site())
                        .is_some_and(|call| std::sync::Arc::ptr_eq(call, original.method_source())) {
                        return Err("[freeze:contract][source-argument-demand/original-call]".into());
                    }
                    for (formal, site) in original.parameters().iter().zip(original.argument_sites()) {
                        if !matches!(formal.kind, CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64()) { continue; }
                        expression_roots.push(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                            local_candidates, receiver, definitions, contracts, site, None, Some(inventory), Some(&source_context)));
                    }
                }
                Ok(())
            })??;
    }
    // Whole original RHSs from the retained all-writer census join the SAME
    // source graph. Missing/unsupported writers veto the field, never vanish.
    let mut field_roots = Vec::<source_sum::FieldSourceSeedsV1>::new();
    if let Some(fields) = fields {
        for (_, _, source) in fields.value_sources() {
            let Ok(source) = source else { continue; };
            if !source.same_inventory(fields) { return Err(freeze("source-sum/caller-owner")); }
            let mut seeds = Vec::new();
            for write in source.writers() {
                let seed = crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
                    batch, constructors, write.owner(), |context, input| -> Result<_, String> {
                        let assignment = write.assignment();
                        let Some(shape) = input.body_shape() else { return Ok(OriginalFormalActualSeedV1::Conflict); };
                        let Ok(plan) = write.source() else { return Ok(OriginalFormalActualSeedV1::Conflict); };
                        if assignment.form() != crate::mir::resolved_semantics::ResolvedAssignmentFormV1::Plain
                            || plan.owner() != input.owner() || plan.root().statement() != assignment.statement_site()
                            || plan.nodes().first().is_none_or(|node| node.site() != assignment.value_site())
                            || shape.assignment_sources().iter().filter(|row| *row == assignment).count() != 1 {
                            return Ok(OriginalFormalActualSeedV1::Conflict);
                        }
                        if let Some(origin) = new_seeds::stable_constructor_formal_v1(
                            input, assignment.value_site(), constructors,
                        ) {
                            return Ok(OriginalFormalActualSeedV1::Forward { origin, declared_constraint: None });
                        }
                        let source_context = OriginalActualSourceContextV1::checked(context, input, batch, selected, contracts,
                            static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value)).map(|context| context.for_point_premise());
                        let slot = context.declaration_slot();
                        let local_candidates = slot.and_then(|slot| candidates.get(&slot))
                            .and_then(|rows| rows.as_ref().ok()).map(Vec::as_slice).unwrap_or(&[]);
                        let receiver = slot.and_then(|slot| contracts.for_owner(input.owner()).next()
                            .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                            .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                                selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                        Ok(classify_original_actual_seed_in_scope(input, batch, selected, results, input.owner(),
                            local_candidates, receiver, definitions, contracts, assignment.value_site(), None, Some(inventory), source_context.as_ref()))
                    })??;
                seeds.push(seed);
            }
            field_roots.push((Rc::clone(source), seeds));
        }
    }
    let mut array_field_roots = BTreeMap::<
        hakorune_mir_defs::CanonicalFieldRefV1,
        Vec<OriginalFormalActualSeedV1>,
    >::new();
    let mut seen_array_writes = BTreeSet::new();
    for candidate in array_field_write_candidates {
        let call = candidate.call();
        let field = candidate.field();
        let value_ordinal = match (call.selector(), call.arity()) {
            ("push", 1) => 0,
            ("set", 2) => 1,
            _ => return Err(freeze("source-sum/array-push-census")),
        };
        if call.arguments().len() != call.arity() as usize
            || call.arguments().iter().enumerate().any(|(ordinal, argument)| argument.ordinal() as usize != ordinal)
            || !seen_array_writes.insert((field, OwnedExprSiteV1::new(call.owner(), call.site().clone())))
        {
            return Err(freeze("source-sum/array-push-census"));
        }
        let seed = crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, call.owner(), |context, input| -> Result<_, String> {
                if input.owner() != call.owner()
                    || !input.function().method_call_source_v1(call.site())
                        .is_some_and(|original| std::sync::Arc::ptr_eq(original, call))
                {
                    return Err(freeze("source-sum/array-push-source"));
                }
                let source_context = OriginalActualSourceContextV1::checked(
                    context, input, batch, selected, contracts, static_claims, app_main, omitted,
                )?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value))
                    .map(|context| context.for_point_premise());
                let slot = context.declaration_slot();
                let local_candidates = slot.and_then(|slot| candidates.get(&slot))
                    .and_then(|rows| rows.as_ref().ok()).map(Vec::as_slice).unwrap_or(&[]);
                let receiver = slot.and_then(|slot| contracts.for_owner(input.owner()).next()
                    .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                    .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                        selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                Ok(classify_original_actual_seed_in_scope(
                    input, batch, selected, results, input.owner(), local_candidates, receiver,
                    definitions, contracts, call.arguments()[value_ordinal].site(), None, Some(inventory),
                    source_context.as_ref(),
                ))
            },
        )??;
        array_field_roots.entry(field).or_default().push(seed);
    }
    let complete_write_fields = fields.map(|claims|
        crate::mir::normal_callable_semantic_package::ordinary_new_coseal::container_field_uses::full_batch_write_fields_v1(
            batch, selected, constructors, claims, array_field_write_candidates)).unwrap_or_default();
    for (field, seeds) in &mut array_field_roots {
        if !complete_write_fields.contains(field) { seeds.push(OriginalFormalActualSeedV1::Conflict); }
    }
    let mut seen_array_gets = BTreeSet::new();
    for candidate in array_field_get_candidates {
        let call = candidate.call();
        let field = candidate.field();
        let site = OwnedExprSiteV1::new(call.owner(), call.site().clone());
        if call.selector() != "get" || call.arity() != 1 || call.arguments().len() != 1
            || call.arguments()[0].ordinal() != 0 || !array_field_roots.contains_key(&field)
            || !seen_array_gets.insert((field, site))
        {
            return Err(freeze("source-sum/array-get-census"));
        }
        let seed = crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, call.owner(), |context, input| -> Result<_, String> {
                if input.owner() != call.owner()
                    || !input.function().method_call_source_v1(call.site())
                        .is_some_and(|original| std::sync::Arc::ptr_eq(original, call))
                {
                    return Err(freeze("source-sum/array-get-source"));
                }
                let checked_context = OriginalActualSourceContextV1::checked(
                    context, input, batch, selected, contracts, static_claims, app_main, omitted,
                )?;
                let source_context = checked_context.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value))
                    .map(|context| context.for_point_premise())
                    .ok_or_else(|| freeze("source-sum/array-get-context"))?;
                if let Some(flow) = input.function().expression_source().value_flow() {
                    source_flows.insert(input.owner(), std::sync::Arc::clone(flow));
                }
                let slot = context.declaration_slot();
                let local_candidates = slot.and_then(|slot| candidates.get(&slot))
                    .and_then(|rows| rows.as_ref().ok()).map(Vec::as_slice).unwrap_or(&[]);
                let receiver = slot.and_then(|slot| contracts.for_owner(input.owner()).next()
                    .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                    .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                        selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                Ok(classify_original_actual_seed_in_scope(
                    input, batch, selected, results, input.owner(), local_candidates, receiver,
                    definitions, contracts, call.site(), None, Some(inventory), Some(&source_context),
                ))
            },
        )??;
        expression_roots.push(seed);
    }
    let mut expand = |owner, value| -> Result<source_sum::SourcePointExpansionV1, String> {
        use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1 as Origin;
        use source_sum::SourcePointExpansionV1 as Expansion;
        crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, owner, |context, input| -> Result<Expansion, String> {
                let flow = input.function().expression_source().value_flow()
                    .filter(|flow| flow.owner() == owner);
                let origin = flow.and_then(|flow| flow.origin(value));
                let Some(origin) = origin else {
                    return Ok(Expansion::Unknown);
                };
                Ok(match origin {
                    Origin::Unknown => Expansion::Unknown,
                    Origin::Join { incoming, .. } => Expansion::Join(incoming.iter().map(|(_, value)| *value).collect()),
                    Origin::Entry(binding) => {
                        let receiver = context.declaration_slot().and_then(|slot| {
                            contracts.for_owner(owner).next()
                                .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                                .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                                    selected, batch, entry_home_loans.for_batch_slot(slot), slot,
                                ))
                        });
                        if let Some(seed) = super::super::actual_seed::source_entry_seed_v1(
                            input, constructors, contracts, owner, *binding, receiver,
                        )? {
                            Expansion::Seed(seed)
                        } else {
                            Expansion::Entry(*binding)
                        }
                    }
                    Origin::Expression(site) => {
                        if let Some(construction) = input.function().expression_source().construction(site) {
                            let acquisition = OwnedExprSiteV1::new(owner, site.clone());
                            return Ok(match product.new_calls.nominal_class_at_v1(&acquisition) {
                                Some(class) if class == construction.class() =>
                                    Expansion::Seed(OriginalFormalActualSeedV1::Class(class.into())),
                                _ => Expansion::Unknown,
                            });
                        }
                        let source_context = OriginalActualSourceContextV1::checked(context, input, batch, selected, contracts,
                            static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value)).map(|context| context.for_point_premise());
                        let slot = context.declaration_slot();
                        let local_candidates = slot.and_then(|slot| candidates.get(&slot)).and_then(|rows| rows.as_ref().ok())
                            .map(Vec::as_slice).unwrap_or(&[]);
                        let receiver = slot.and_then(|slot| contracts.for_owner(owner).next()
                            .filter(|row| row.mode == CallableParameterDeclarationModeV1::InstanceBoxMethod)
                            .and_then(|_| crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                                selected, batch, entry_home_loans.for_batch_slot(slot), slot)));
                        if let Some(seed) = super::super::actual_seed::exact_entry_object_field_seed_v1(
                            input, batch.ordinary_box_coverage(), constructors, site, receiver,
                        )? {
                            Expansion::Seed(seed)
                        } else if let Some(seed) = super::super::actual_seed::exact_entry_i64_field_seed_v1(
                            input, constructors, site, receiver,
                        )? {
                            Expansion::Seed(seed)
                        } else {
                            Expansion::Seed(classify_original_actual_seed_in_scope(input, batch, selected, results, owner,
                                local_candidates, receiver, definitions, contracts, site, None, Some(inventory), source_context.as_ref()))
                        }
                    }
                })
            })?
    };
    let mut expand_returns = |source: &Rc<crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1>, need_body: bool|
        -> Result<Option<Vec<(OwnedExprSiteV1, OriginalFormalActualSeedV1)>>, String> {
        let reject = || freeze("source-sum/caller-contract");
        crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, source.callee_owner(), |context, input| {
                let slot = context.declaration_slot().ok_or_else(reject)?;
                OriginalActualSourceContextV1::require_static_result_input_v1(source, input, slot, batch, selected, contracts, inventory, omitted)?;
                let Some(flow) = input.function().expression_source().value_flow().filter(|flow| flow.is_complete()) else { return Ok(None) };
                if source_flows.get(&input.owner()).is_none_or(|retained| !std::sync::Arc::ptr_eq(retained, flow)) { return Ok(None); }
                if !need_body { return Ok(Some(Vec::new())); }
                let Some(shape) = input.body_shape() else { return Ok(None) };
                let Some(sites) = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::verified_value_return_sites(input, shape)
                    else { return Ok(None) };
                let unique: BTreeSet<_> = sites.iter().collect();
                if sites.is_empty() || unique.len() != sites.len() { return Err(reject()); }
                let Some(source_context) = OriginalActualSourceContextV1::checked(context, input, batch, selected, contracts,
                    static_claims, app_main, omitted)?.map(|context| context.with_field_array_accesses_v1(&field_array_access).with_read_values_v1(&read_value)).map(|context| context.for_point_premise()) else { return Ok(None) };
                let local_candidates = candidates.get(&slot).and_then(|rows| rows.as_ref().ok()).map(Vec::as_slice).unwrap_or(&[]);
                Ok(Some(sites.iter().map(|site| (OwnedExprSiteV1::new(input.owner(), site.clone()),
                    classify_original_actual_seed_in_scope(input, batch, selected, results,
                    input.owner(), local_candidates, None, definitions, contracts, site, None, Some(inventory), Some(&source_context)))).collect()))
            })?
    };
    let mut map_receiver = |method: &std::sync::Arc<
        crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
    >| {
        crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, method.owner(), |context, input| {
                let fields = fields?;
                let key = context.declaration_slot().and_then(|slot| selected.key_for_batch_slot(slot))
                    .and_then(|key| match key { crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key) => Some(key), _ => None })?;
                let slot = context.declaration_slot()?;
                let entry = entry_home_loans.for_batch_slot(slot)?;
                let receiver = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(selected, batch, Some(entry), slot)?;
                crate::mir::normal_callable_semantic_package::core_method_source::FieldMapReceiverSourceV1::issue(
                    input, key, method, constructors, fields, receiver, entry).ok().map(Rc::new)
            }).ok().flatten()
    };
    let mut sums = source_sum::resolve_original_source_sums_v1(
        &product,
        contracts,
        constructors,
        &expression_roots,
        &field_roots,
        &array_field_roots,
        source_flows.clone(),
        &mut expand,
        &mut expand_returns,
        &mut map_receiver,
    )?;
    sums.join_original_object_results_v1(inventory, batch, selected, results)?;
    for (site, operands) in &sums.core_calls {
        let receipt = crate::mir::normal_callable_semantic_package::original_call_source::with_original_source_input_v1(
            batch, constructors, site.owner(), |_, input|
                crate::mir::normal_callable_semantic_package::core_method_source::issue_ordinary_core_source_v1(input, operands))??;
        product.ordinary_core.insert(site.clone(), receipt);
    }
    product.carrier_inputs = original_carrier_inputs_v1(
        inventory, &source_flows, dynamic_calls, &sums,
    );
    product.source_sums = Some(sums);
    // Only the passive source Object projection may consume the solved fields.
    // Selected transport, nonnull and executable Home admission are unchanged.
    product.refresh_source_objects_v1(batch, constructors, contracts, inventory)?;
    Ok(product)
}

/// Source-only demand by original formal and its original I64 requirement.
/// The original actual or its reaching initializer establishes a possible
/// carrier. The checked execution cohort still corroborates each acquisition.
fn original_carrier_inputs_v1(
    inventory: &BorrowedIncomingInventoryV1,
    flows: &BTreeMap<FunctionOwnerIdV1, std::sync::Arc<crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1>>,
    dynamic_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    sums: &source_sum::OriginalSourceSumsV1,
) -> BTreeMap<BindingRefV1, bool> {
    use crate::mir::resolved_semantics::{ResolvedLexicalRefV1, source_value_flow::SourceValueOriginV1};
    let carrier_roots: BTreeSet<_> = dynamic_calls.iter()
        .filter(|call| call.call_site() == call.result_site())
        .map(|call| OwnedExprSiteV1::new(call.owner(), call.result_site().clone()))
        .chain(inventory.static_observations().iter().filter_map(|(site, row)| {
            row.as_ref().ok().filter(|call| call.carries_owned_dynamic_result_v1())
                .map(|_| site.clone())
        })).collect();
    let local_carrier = |owner, site: &SourceExprSiteV1| {
        let flow = flows.get(&owner).filter(|flow| flow.owner() == owner && flow.is_complete())?;
        let (_, value) = flow.read_at(site)?;
        let is_carrier = |root: &SourceExprSiteV1| {
            let owned = OwnedExprSiteV1::new(owner, root.clone());
            if carrier_roots.contains(&owned) {
                return true;
            }
            // Nullable Static results keep their original union until the
            // completed result contract issues the owned carrier at this call.
            let has_nullable_text_sum = sums.points.get(&(owner, value)).is_some_and(|sum| {
                use crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1 as Class;
                sum.alternatives().len() == 2
                    && sum.alternatives().contains(&Class::Text)
                    && sum.alternatives().contains(&Class::Null)
            });
            inventory.static_observations().get(&owned)
                .and_then(|row| row.as_ref().ok()).is_some_and(|call| {
                    use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1 as Result;
                    match call.source_result() {
                        Result::NullableText(_) => true,
                        Result::Unavailable(_) => has_nullable_text_sum,
                        _ => false,
                    }
                })
        };
        let origin = flow.alias_origin_with_expression_boundary(
            value,
            |read| flow.read_at(read).map(|(binding, _)| ResolvedLexicalRefV1::Local(binding)),
            is_carrier,
        )?;
        matches!(flow.origin(origin), Some(SourceValueOriginV1::Expression(root))
            if is_carrier(root)).then_some(())
    };
    let eligible_parameter = |original: &crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1,
                              ordinal: u32, formal: BindingRefV1| {
        original.parameters().get(ordinal as usize)
            .is_some_and(|parameter| parameter.ordinal == ordinal && parameter.binding == formal
                && parameter.kind == CallableParameterContractKindV1::OpaqueHandle)
            && original.parameters().iter().all(|parameter| !parameter.takes_declared_object_v1())
    };
    let vetoed = inventory.sum_vetoed_owners_v1();
    let mut by_owner = BTreeMap::<_, Vec<_>>::new();
    for row in inventory.source_rows_v1() {
        by_owner.entry(row.callee).or_default().push(row);
    }
    let mut inputs = BTreeMap::new();
    for (owner, rows) in by_owner {
        if !inventory.source_registered_owners_v1().contains(&owner) || vetoed.contains(&owner) {
            continue;
        }
        let mut candidates = BTreeSet::new();
        for row in &rows {
            let BorrowedIncomingSourceV1::Static(original) = &row.source else { continue; };
            for (ordinal, site, formal) in &row.arguments {
                if eligible_parameter(original, *ordinal, *formal)
                    && (local_carrier(row.call.owner(), site).is_some()
                        || carrier_roots.contains(&OwnedExprSiteV1::new(row.call.owner(), site.clone())))
                {
                    candidates.insert((*formal, *ordinal, original.required_i64_arguments().contains(ordinal)));
                }
            }
        }
        for (formal, ordinal, checked) in candidates {
            if rows.iter().all(|row| matches!(&row.source, BorrowedIncomingSourceV1::Static(original)
                if eligible_parameter(original, ordinal, formal)
                    && original.required_i64_arguments().contains(&ordinal) == checked))
            {
                inputs.insert(formal, checked);
            }
        }
    }
    inputs
}
