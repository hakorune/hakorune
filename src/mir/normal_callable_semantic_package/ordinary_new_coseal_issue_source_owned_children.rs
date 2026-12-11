//! Owned-field child inventory sealing for the ordinary-New cohort.
//! One responsibility: prove the sealed residence inventory of a
//! user-object child — for `new`-claim parents and for provider-created
//! children that mint no claim — so every downstream cleanup consumer
//! reads one ledger. This private move preserves call order and failure
//! boundaries.
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::super::super::{
    field_write_claim, OrdinaryNewCoSealIssueV1, OwnedFieldChildKindV1, OwnedFieldChildV1,
};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::normal_callable_semantic_package::instance_constructor_semantic::VerifiedInstanceConstructorSemanticBatchV1;
use crate::mir::normal_callable_semantic_package::ConstructionStoreRhsV1;
use crate::mir::resolved_semantics::OwnedExprSiteV1;

use super::field_source::{dynamic_stored_child_field_v1, StoredChildFieldSourceV1};

/// A field null check refines the following source sequence only when its
/// exact child field is in the same construction pair and the null branch
/// returns unconditionally. This alone grants no executable receiver.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn stored_child_nonnull_guard_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
    parent_binding: crate::mir::resolved_semantics::BindingRefV1,
    parent_site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    parent_class: &str,
    dynamic: &StoredChildFieldSourceV1,
) -> Result<Option<super::super::super::lexical_instance_call::StoredChildGuardSourceV1>, String> {
    use crate::mir::resolved_semantics::{BodyExpressionShapeV1, BodyMeReceiverV1,
        BodyStatementShapeV1, ResolvedBinaryOperatorV1, ResolvedLiteralSourceV1,
        SourcePathSegmentV1, SourcePathV1};
    let function = input.function();
    let Some(shape) = input.body_shape() else { return Ok(None); };
    let Some(BodyExpressionShapeV1::FieldAccess { object, field, .. }) =
        shape.expression_shape(call.receiver_site()) else { return Ok(None); };
    if object != parent_site
        || !matches!(shape.expression_shape(parent_site), Some(BodyExpressionShapeV1::Me {
            receiver: BodyMeReceiverV1::Lexical(binding), .. }) if *binding == parent_binding) {
        return Ok(None);
    }
    let Some(parent_source) = batch.ordinary_box_coverage().row_for(parent_class)
        .map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))? else {
        return Ok(None);
    };
    let Some((call_field, declared)) = super::super::super::terminal_home::source_declared_field(
        constructors, parent_source,
        &OwnedExprSiteV1::new(input.owner(), call.site().clone()), field,
    ).map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))? else {
        return Ok(None);
    };
    if !crate::mir::declared_type_storage::declared_object_field_matches_v1(
        declared.as_deref(), dynamic.declared_v1().then_some(dynamic.child_class()))
        || call_field != dynamic.field() || !dynamic.paired_field(call_field) {
        return Ok(None);
    }
    let call_scope = function.exact_scope_containing(call.site().node());
    for statement in function.if_region_sites() {
        let condition = SourcePathV1::from_node(statement.node())
            .child(SourcePathSegmentV1::IfCondition).expr();
        let Some(binary) = function.expression_source().binary(&condition) else { continue; };
        if binary.operator() != ResolvedBinaryOperatorV1::Equal { continue; }
        let field_side = if matches!(function.expression_source().literal(binary.lhs()), Some(ResolvedLiteralSourceV1::Null)) {
            Some((binary.rhs(), binary.lhs()))
        } else if matches!(function.expression_source().literal(binary.rhs()), Some(ResolvedLiteralSourceV1::Null)) {
            Some((binary.lhs(), binary.rhs()))
        } else { None };
        let Some((field_site, null_site)) = field_side else { continue; };
        let Some(BodyExpressionShapeV1::FieldAccess { object: guard_parent, field: guard_name, .. }) =
            shape.expression_shape(field_site) else { continue; };
        if !matches!(shape.expression_shape(guard_parent), Some(BodyExpressionShapeV1::Me {
            receiver: BodyMeReceiverV1::Lexical(binding), .. }) if *binding == parent_binding) {
            continue;
        }
        let Some((guard_field, guard_declared)) = super::super::super::terminal_home::source_declared_field(
            constructors, parent_source,
            &OwnedExprSiteV1::new(input.owner(), call.site().clone()), guard_name,
        ).map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))? else { continue; };
        if !crate::mir::declared_type_storage::declared_object_field_matches_v1(
            guard_declared.as_deref(), dynamic.declared_v1().then_some(dynamic.child_class()))
            || !dynamic.paired_field(guard_field) { continue; }
        let return_site = function.with_if_region_for_condition(&condition, |row| {
            let bundle = row.bundle();
            if bundle.else_pair().is_some() { return None; }
            let Some(parent_region) = function.region(bundle.control()).and_then(|region| region.parent()) else { return None; };
            let Some(parent_scope) = function.region(parent_region).and_then(|region| region.lexical_scope()) else {
                return None;
            };
            let then_scope = bundle.then_pair().scope();
            if call_scope != Some(parent_scope) || !statement_precedes_expression(statement, call.site()) {
                return None;
            }
            let then_rows: Vec<_> = shape.statements().iter().filter(|row|
                function.exact_scope_containing(row.site().node()) == Some(then_scope)).collect();
            match then_rows.as_slice() {
                [BodyStatementShapeV1::Return { site, .. }] => Some(site.clone()),
                _ => None,
            }
        }).ok().flatten();
        if let Some(return_site) = return_site {
            return Ok(Some(super::super::super::lexical_instance_call::StoredChildGuardSourceV1 {
                call: OwnedExprSiteV1::new(input.owner(), call.site().clone()),
                statement: statement.clone(), condition, field_site: field_site.clone(),
                parent_site: guard_parent.clone(), parent_binding, field: guard_field, call_field,
                null_site: null_site.clone(), return_site,
            }));
        }
    }
    Ok(None)
}

fn statement_precedes_expression(
    statement: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    expression: &crate::mir::resolved_semantics::SourceExprSiteV1,
) -> bool {
    use crate::mir::resolved_semantics::SourcePathSegmentV1;
    let guard = statement.node().segments();
    let path = expression.node().segments();
    let Some((last, prefix)) = guard.split_last() else { return false; };
    if path.len() <= prefix.len() || &path[..prefix.len()] != prefix { return false; }
    match (last, &path[prefix.len()]) {
        (SourcePathSegmentV1::Body(a), SourcePathSegmentV1::Body(b))
        | (SourcePathSegmentV1::IfThen(a), SourcePathSegmentV1::IfThen(b))
        | (SourcePathSegmentV1::IfElse(a), SourcePathSegmentV1::IfElse(b)) => a < b,
        _ => false,
    }
}

/// Prove the owned field children of one canonical object.
/// `OwnedArrayFieldsNoHook`/`OwnedObjectFieldsNoHook` objects carry their
/// residence-capable declared fields in declaration order only when each
/// field has a sealed birth-side residence whose written class equals the
/// declared type. A user-object child admits: a `PlainI64NoHook` object
/// always resolves; an `OwnedArrayFieldsNoHook` child resolves only when
/// its own `ArrayBox` residences seal; an `OwnedObjectFieldsNoHook` child
/// resolves when its own inventory seals — the emitted per-class
/// teardown calls it, so nesting depth is a runtime property, not a
/// census bound. Self-reference (`child == object`) is admitted directly:
/// the inventory being sealed is the child's own, and the teardown call
/// graph recurses on a different instance. `visiting` marks the
/// in-progress ancestor chain — a revisit is a non-self type cycle
/// (mutual ownership is source-unconstructible, and its teardown would
/// never bottom out), so the inventory declines it. The child's sealed
/// inventory is inserted into `owned_field_children` for the downstream
/// reclaim/discharge and release consumers; unproven child residences
/// stay unadmitted. Any unproven field — or a missing object definition
/// — yields `None`, which every consumer treats as unadmitted, never
/// silently plain.
pub(super) fn owned_field_children_of(
    site: &OwnedExprSiteV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    instance_constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    box_source: &crate::parser::ParserOrdinaryBoxSourceRowV1,
    destruction: crate::mir::function::ObjectDestructionDispositionV1,
    residences: &field_write_claim::OwnedFieldResidencesV1,
    owned_field_children: &mut BTreeMap<
        hakorune_mir_defs::CanonicalObjectIdV1,
        Option<Box<[OwnedFieldChildV1]>>,
    >,
    visiting: &mut BTreeSet<hakorune_mir_defs::CanonicalObjectIdV1>,
) -> Result<Option<Box<[OwnedFieldChildV1]>>, OrdinaryNewCoSealIssueV1> {
    use crate::mir::function::ObjectDestructionDispositionV1;
    if !(destruction).requires_field_end() {
        return Ok(None);
    }
    // The definition-view closure returns `Option`, so a nested seal
    // failure reaches the caller through `issue_error` — `None` stays the
    // unadmitted marker and the typed error is never collapsed into it.
    let mut issue_error = None;
    let children = instance_constructors
        .with_source_object_definition(box_source, |object, definition| {
            if !visiting.insert(object) {
                return None;
            }
            let mut children = Vec::new();
            for (ordinal, field) in definition.fields().iter().enumerate() {
                let declared = field.declared_type_name.as_deref();
                let nominal = declared.and_then(crate::mir::declared_type_storage::declared_object_field_type_v1);
                if declared
                    .and_then(
                        crate::mir::declared_type_storage::exact_numeric_storage_for_declared_type,
                    )
                    .is_some()
                {
                    continue;
                }
                if definition.is_dynamic_slot_field(ordinal) {
                    // A complete slot drain requirement, not an acquired child
                    // Home. Empty remains a real step in the same source census.
                    children.push(OwnedFieldChildV1 {
                        field: hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)?,
                        kind: OwnedFieldChildKindV1::Residence(crate::mir::instruction::FieldResidenceEndModeV1::DynamicResidence),
                    });
                    continue;
                }
                let key = (
                    box_source.name().into(),
                    field.name.clone().into_boxed_str(),
                );
                let Some(residence) = residences.get(&key) else {
                    visiting.remove(&object);
                    return None;
                };
                let class: &str = match residence {
                    field_write_claim::OwnedFieldResidenceV1::Provider(class) => class.as_ref(),
                    // A provided store names no class at the write site;
                    // the declared field type is the sole authority and
                    // it must be a user class — builtin/`ArrayBox` fields
                    // keep their provider-only boundary.
                    field_write_claim::OwnedFieldResidenceV1::Provided | field_write_claim::OwnedFieldResidenceV1::Null => {
                        let name = match nominal.as_ref() {
                            Some(ty) => ty.class_name(),
                            None => {
                                visiting.remove(&object);
                                return None;
                            }
                        };
                        if name == "ArrayBox" || hakorune_runtime::box_trait::is_builtin_box(name) {
                            visiting.remove(&object);
                            return None;
                        }
                        name
                    }
                };
                // The sole birth write must store the declared class
                // exactly — a proven residence of a different class does
                // not satisfy the typed field.
                if !crate::mir::declared_type_storage::declared_object_field_matches_v1(declared, Some(class))
                    && !(class == "ArrayBox" && definition.is_array_field(ordinal)) {
                    visiting.remove(&object);
                    return None;
                }
                let field_ref = hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(
                    object, ordinal,
                )
                .expect("declared field ordinal resolves canonically");
                let kind = if class == "ArrayBox" {
                    OwnedFieldChildKindV1::Residence(crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence)
                } else {
                    let child_source = match batch.ordinary_box_coverage().row_for(class) {
                        Ok(Some(row)) => row,
                        _ => {
                            visiting.remove(&object);
                            return None;
                        }
                    };
                    let (child, child_destruction) =
                        match instance_constructors.destruction_for(child_source) {
                            Ok((child, destruction)) => (child, destruction),
                            _ => {
                                visiting.remove(&object);
                                return None;
                            }
                        };
                    match child_destruction {
                        ObjectDestructionDispositionV1::NUMERIC_NO_HOOK => {}
                        disposition if disposition.requires_field_end() && child == object =>
                        {
                            // Self-reference: the inventory being sealed is
                            // the child's own — no recursion. The emitted
                            // teardown calls the same class's helper on a
                            // different instance, so the release graph
                            // bottoms out on live children, not types.
                        }
                        disposition if disposition.requires_field_end() => {
                            // The nested admission: the child resolves only
                            // when its own teardown inventory seals. The
                            // `OwnedArray` arm additionally requires the
                            // sealed rows to stay array-typed — releasing
                            // its slots is sound exactly while every
                            // residence is a proven provider store. A
                            // memoized seal answers first; the visited set
                            // declines a non-self cycle back into an
                            // in-progress ancestor.
                            let nested = match owned_field_children.get(&child) {
                                Some(sealed) => sealed.clone(),
                                None => {
                                    // `visiting` already marks every
                                    // in-progress ancestor; the callee
                                    // inserts `child` itself, so a revisit
                                    // there is exactly a non-self cycle.
                                    let nested = match owned_field_children_of(
                                        site,
                                        batch,
                                        instance_constructors,
                                        child_source,
                                        child_destruction,
                                        residences,
                                        owned_field_children,
                                        visiting,
                                    ) {
                                        Ok(nested) => nested,
                                        Err(error) => {
                                            visiting.remove(&object);
                                            issue_error = Some(error);
                                            return None;
                                        }
                                    };
                                    match owned_field_children.entry(child) {
                                        std::collections::btree_map::Entry::Vacant(entry) => {
                                            entry.insert(nested.clone());
                                        }
                                        std::collections::btree_map::Entry::Occupied(entry)
                                            if *entry.get() == nested => {}
                                        std::collections::btree_map::Entry::Occupied(_) => {
                                            visiting.remove(&object);
                                            issue_error =
                                                Some(OrdinaryNewCoSealIssueV1::DuplicateSite {
                                                    site: site.clone(),
                                                });
                                            return None;
                                        }
                                    }
                                    nested
                                }
                            };
                            let Some(nested) = nested else {
                                visiting.remove(&object);
                                return None;
                            };
                            if child_destruction
                                == ObjectDestructionDispositionV1::ARRAY_FIELDS_NO_HOOK
                                && nested.iter().any(|row| {
                                    !matches!(row.kind, OwnedFieldChildKindV1::Residence(crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence))
                                })
                            {
                                visiting.remove(&object);
                                return None;
                            }
                        }
                        _ => {
                            visiting.remove(&object);
                            return None;
                        }
                    }
                    OwnedFieldChildKindV1::Object(child)
                };
                children.push(OwnedFieldChildV1 {
                    field: field_ref,
                    kind,
                });
            }
            visiting.remove(&object);
            Some(children.into_boxed_slice())
        })
        .map_err(|error| OrdinaryNewCoSealIssueV1::ConstructorLookup {
            site: site.clone(),
            class: box_source.name().into(),
            error,
        })?;
    if let Some(error) = issue_error {
        return Err(error);
    }
    Ok(children)
}

/// Seal the owned-field inventory of every provider-created user-class
/// child. A provider `new` mints no `local`-bound claim, so the claim-side
/// seal never reaches the child's object: each plan `owned_fields`
/// admission must be joined here with the same residence ledger a
/// `new`-claim seal would use. `Some(children)` is admitted and `None`
/// stays explicitly unproven — consumers reject missing and unproven
/// rows alike, never silently releasing the child as plain.
pub(super) fn seal_provider_owned_children_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    instance_constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    residences: &field_write_claim::OwnedFieldResidencesV1,
    owned_field_children: &mut BTreeMap<
        hakorune_mir_defs::CanonicalObjectIdV1,
        Option<Box<[OwnedFieldChildV1]>>,
    >,
) -> Result<(), OrdinaryNewCoSealIssueV1> {
    for row in instance_constructors.rows() {
        let Ok(plan) = row.construction() else {
            continue;
        };
        for store in plan.stores() {
            let ConstructionStoreRhsV1::ProviderConstruction {
                site,
                class,
                object: Some(child),
                arguments,
                owned_fields,
                ..
            } = store.rhs()
            else {
                continue;
            };
            if owned_fields.is_empty() || owned_field_children.contains_key(&child.object()) {
                continue;
            }
            let owner = plan
                .constructor()
                .expect("provider store requires a constructor owner")
                .1;
            let owned_site = OwnedExprSiteV1::new(owner, site.clone());
            let child_source = match batch.ordinary_box_coverage().row_for(class) {
                Ok(Some(row)) => row,
                Ok(None) => {
                    return Err(OrdinaryNewCoSealIssueV1::OrdinaryBoxCoverageMissing {
                        site: owned_site,
                        class: class.clone(),
                    })
                }
                Err(_) => {
                    return Err(OrdinaryNewCoSealIssueV1::OrdinaryBoxCoverageDuplicate {
                        site: owned_site,
                        class: class.clone(),
                    })
                }
            };
            let (child_object, child_destruction) = instance_constructors
                .destruction_for(child_source)
                .map_err(|error| OrdinaryNewCoSealIssueV1::ConstructorLookup {
                    site: owned_site.clone(),
                    class: class.clone(),
                    error,
                })?;
            if child_object != child.object() {
                return Err(OrdinaryNewCoSealIssueV1::ConstructorRelationMismatch {
                    site: owned_site,
                    class: class.clone(),
                    arity: arguments.len(),
                });
            }
            let children = {
                let mut visiting = BTreeSet::new();
                owned_field_children_of(
                    &owned_site,
                    batch,
                    instance_constructors,
                    child_source,
                    child_destruction,
                    residences,
                    owned_field_children,
                    &mut visiting,
                )?
            };
            match owned_field_children.entry(child_object) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(children);
                }
                std::collections::btree_map::Entry::Occupied(entry) if *entry.get() == children => {
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    return Err(OrdinaryNewCoSealIssueV1::DuplicateSite { site: owned_site });
                }
            }
        }
    }
    Ok(())
}

/// Default-off (builder debug flag): why no stored-child receiver source was issued.
#[inline(never)]
fn stored_child_declined<T>(
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
    why: &str,
) -> Result<Option<T>, String> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[stored-child] no source owner={:?} site={:?} selector={}: {why}", call.owner(), call.site(), call.selector());
    }
    Ok(None)
}

/// Borrow original receiver identity and residence; issue no child inventory.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn stored_child_source_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    entry: Option<&crate::mir::resolved_semantics::VerifiedInstanceEntryHomeLoanV1>,
    slot: u32,
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
    residences: &field_write_claim::OwnedFieldResidencesV1,
    facts: &super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    candidates: &BTreeMap<
        u32,
        Result<Vec<super::super::super::candidate::OrdinaryNewCandidate>, OrdinaryNewCoSealIssueV1>,
    >,
) -> Result<Option<super::super::super::lexical_instance_call::StoredReceiverSourceV1>, String> {
    use crate::mir::resolved_semantics::{BodyExpressionShapeV1, BodyMeReceiverV1};
    let Some(shape) = input.body_shape() else {
        return stored_child_declined(call, "the function has no body shape");
    };
    let Some(BodyExpressionShapeV1::FieldAccess {
        object: parent_site,
        field: name,
        ..
    }) = shape.expression_shape(call.receiver_site())
    else {
        return stored_child_declined(call, "the receiver is not a field access");
    };
    let (parent_binding, parent_class, parent_new) = if let Some(BodyExpressionShapeV1::Me {
        receiver: BodyMeReceiverV1::Lexical(parent_binding),
        ..
    }) = shape.expression_shape(parent_site)
    {
        let Some((receiver, source)) = super::super::super::terminal_home::entry_receiver_box_proof(
            selected, batch, entry, slot,
        ) else {
            return stored_child_declined(call, "the entry receiver box proof is missing");
        };
        if receiver != *parent_binding
            || receiver.owner() != input.owner()
            || entry.is_none_or(|loan| loan.owner() != input.owner() || loan.batch_slot() != slot)
        {
            return stored_child_declined(call, "the entry receiver or home loan does not match this owner");
        }
        (*parent_binding, source.name().into(), None)
    } else {
        let Some(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) =
            input.function().variable_ref(parent_site)
        else {
            return stored_child_declined(call, "the field's parent is not a local binding");
        };
        let Some(rows) = candidates.get(&slot) else {
            return stored_child_declined(call, "no local `new` candidates for this slot");
        };
        let rows = rows.as_ref().map_err(|issue| {
            format!("[freeze:contract][stored-child/local-new-candidates]{issue:?}")
        })?;
        let mut rows = rows.iter().filter(|row| row.destination == binding);
        let Some(row) = rows.next() else {
            return stored_child_declined(call, "no local `new` row for the parent binding");
        };
        if rows.next().is_some() {
            return Err("[freeze:contract][stored-child/local-new-ambiguous]".into());
        }
        let root = super::super::super::LocalNewRootSourceV1::from_candidate(row);
        root.corroborate_input(input, parent_site)?;
        (binding, root.class().into(), Some((slot, root)))
    };
    let key = (parent_class, name.clone());
    let (class, provisional, guard) = match residences.get(&key) {
        Some(field_write_claim::OwnedFieldResidenceV1::Provider(class)) => (class.clone(), None, None),
        _ => {
            let dynamic = dynamic_stored_child_field_v1(
                batch, constructors, facts, &key.0, &key.1,
            )?;
            if let Some(dynamic) = dynamic {
                let guard = if dynamic.nullable() { stored_child_nonnull_guard_v1(
                    batch, constructors, input, call, parent_binding, parent_site,
                    &key.0, &dynamic,
                )? } else { None };
                if dynamic.nullable() && guard.is_none() {
                    return stored_child_declined(call, "the dynamic stored child fails its nonnull guard");
                }
                (dynamic.child_class().into(), None, guard)
            } else {
                let site = OwnedExprSiteV1::new(input.owner(), call.site().clone());
                let Some(source) = super::field_source::declared_stored_child_field_v1(
                    batch, constructors, facts, &key.0, &key.1, &site, true,
                )? else { return stored_child_declined(call, "the declared child source cohort is incomplete"); };
                // The receiver's complete source use set must remain local to
                // field accesses. This is only one obligation: the field value
                // and all incoming callers still need their own closed proofs.
                if parent_new.is_none() && crate::mir::normal_callable_semantic_package::instance_constructor_non_escape::verify_receiver_non_escape_v1(
                    input.function(), shape, input.forest(),
                ).is_err() { return stored_child_declined(call, "the parent receiver may escape"); }
                if parent_new.is_none() && !source.local_child_uses_v1(input, parent_binding) {
                    return stored_child_declined(call, "a paired child has an unproven use");
                }
                let guard = if source.nullable() { stored_child_nonnull_guard_v1(
                    batch, constructors, input, call, parent_binding, parent_site, &key.0, &source,
                )? } else { None };
                if source.nullable() && guard.is_none() { return stored_child_declined(call, "the declared child guard is unavailable"); }
                (source.child_class().into(), Some(std::rc::Rc::new(source)), guard)
            }
        }
    };
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[stored-child] source issued owner={:?} site={:?} selector={} class={class:?}", call.owner(), call.site(), call.selector());
    }
    Ok(Some(
        super::super::super::lexical_instance_call::StoredReceiverSourceV1 {
            origin: if let Some(source) = provisional {
                super::super::super::lexical_instance_call::StoredReceiverSourceOriginV1::ProvisionalDeclared(source)
            } else {
                super::super::super::lexical_instance_call::StoredReceiverSourceOriginV1::Ordinary
            },
            parent_new,
            parent_binding,
            parent_site: parent_site.clone(),
            parent_class: key.0,
            field_name: name.clone(),
            child_class: class,
            guard,
        },
    ))
}

/// Seal inventory only for an eligible source receiver through the existing issuer.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn stored_child_receiver_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    facts: &super::super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    reference: &super::super::super::lexical_instance_call::CallTargetReferenceV1,
    receiver: &super::super::super::lexical_instance_call::StoredReceiverSourceV1,
    original: Option<&super::super::super::lexical_instance_call::OriginalBorrowedFormalSourceV1>,
    writes: &field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    residences: &field_write_claim::OwnedFieldResidencesV1,
    owned: &mut BTreeMap<hakorune_mir_defs::CanonicalObjectIdV1, Option<Box<[OwnedFieldChildV1]>>>,
) -> Result<Option<super::super::super::lexical_instance_call::LexicalInstanceCallReceiverV1>, String>
{
    let site = &reference.call_site;
    let declared = if let super::super::super::lexical_instance_call::StoredReceiverSourceOriginV1::ProvisionalDeclared(source) = &receiver.origin {
        if source.child_class() != receiver.child_class.as_ref() || !source.recheck_v1(facts, &receiver.field_name) {
            return Err("[freeze:contract][stored-child/source-drift]".into());
        }
        if original.is_none_or(|original| !original.matches_declared_receiver_v1(reference, receiver, facts, batch, constructors)) { return Ok(None); }
        Some(source.as_ref().clone())
    } else { None };
    let class = &receiver.child_class;
    let name = &receiver.field_name;
    let source = batch
        .ordinary_box_coverage()
        .row_for(&receiver.parent_class)
        .map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))?
        .ok_or_else(|| "[freeze:contract][stored-child/parent-source-missing]".to_owned())?;
    let Some(child_source) = batch.ordinary_box_coverage().row_for(class).ok().flatten() else {
        return Ok(None);
    };
    let (child, _) = constructors
        .destruction_for(child_source)
        .map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))?;
    let (parent, destruction) = constructors
        .destruction_for(source)
        .map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))?;
    if receiver
        .parent_new
        .as_ref()
        .is_some_and(|(_, root)| !root.matches_definition(source, parent))
    {
        return Err("[freeze:contract][stored-child/local-new-definition-drift]".into());
    }
    let field = constructors
        .with_source_object_definition(source, |object, definition| {
            let mut fields = definition
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, row)| row.name == name.as_ref());
            let (ordinal, declaration) = fields.next()?;
            if fields.next().is_some() || declaration.is_weak
                || declaration.declared_type_name.as_deref().is_some_and(|declared|
                    !crate::mir::declared_type_storage::declared_object_field_matches_v1(Some(declared), Some(class)))
            {
                return None;
            }
            hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)
        })
        .map_err(|error| format!("[freeze:contract][stored-child/definition]{error:?}"))?;
    let Some(field) = field else {
        return Ok(None);
    };
    let dynamic_provider = writes.object_sources()
        .get(&(receiver.parent_class.clone(), receiver.field_name.clone()))
        .is_some_and(|source| source.class() == class.as_ref()
            && source.dynamic_provider_field_v1(&receiver.parent_class, name) == Some(field));
    let dynamic = if let Some(declared) = declared {
        if declared.field() != field || declared.child() != child || declared.child_class() != class.as_ref() { return Ok(None); }
        Some(declared)
    } else if residences.get(&(receiver.parent_class.clone(), receiver.field_name.clone()))
        .is_some_and(|row| matches!(row, field_write_claim::OwnedFieldResidenceV1::Provider(_))) {
        None
    } else {
        let Some(dynamic) = dynamic_stored_child_field_v1(
            batch, constructors, facts, &receiver.parent_class, &receiver.field_name,
        )? else { return Ok(None); };
        if dynamic.field() != field || dynamic.child() != child || dynamic.child_class() != class.as_ref() {
            return Ok(None);
        }
        Some(dynamic)
    };
    if receiver
        .corroborate_constructor_origin_v1(batch, constructors, site)?
        .is_some_and(|pair| pair != (field, child))
    {
        return Err("[freeze:contract][stored-child/constructor-field-drift]".into());
    }
    let inventory = {
        let mut visiting = BTreeSet::new();
        owned_field_children_of(
            site,
            batch,
            constructors,
            source,
            destruction,
            residences,
            owned,
            &mut visiting,
        )
    }
    .map_err(|error| format!("[freeze:contract][stored-child/residence]{error:?}"))?;
    let Some(inventory) = inventory else {
        return Ok(None);
    };
    let expected = if dynamic_provider || dynamic.as_ref().is_some_and(|source| !source.declared_v1()) {
        OwnedFieldChildKindV1::Residence(crate::mir::instruction::FieldResidenceEndModeV1::DynamicResidence)
    } else {
        OwnedFieldChildKindV1::Object(child)
    };
    if inventory.iter().filter(|row| row.field == field && row.kind == expected).count() != 1 {
        return Ok(None);
    }
    match owned.entry(parent) {
        std::collections::btree_map::Entry::Vacant(entry) => {
            entry.insert(Some(inventory));
        }
        std::collections::btree_map::Entry::Occupied(entry)
            if entry.get().as_deref() == Some(inventory.as_ref()) => {}
        _ => return Err("[freeze:contract][stored-child/residence-drift]".into()),
    }
    Ok(Some(super::super::super::lexical_instance_call::LexicalInstanceCallReceiverV1::StoredOwnedChild {
        parent_binding: receiver.parent_binding, parent_site: receiver.parent_site.clone(), field, child,
    }))
}

/// Borrow constructor field-call structure without claiming a live receiver.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn stored_constructor_child_source_v1(
    caller: crate::mir::normal_callable_semantic_package::original_call_source::OriginalCallSourceCallerV1<'_>,
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
) -> Result<Option<super::super::super::lexical_instance_call::StoredReceiverSourceV1>, String> {
    use super::super::super::lexical_instance_call::{
        StoredReceiverSourceOriginV1, StoredReceiverSourceV1,
    };
    use crate::mir::normal_callable_semantic_package::original_call_source::OriginalCallSourceCallerV1;
    let site = OwnedExprSiteV1::new(input.owner(), call.site().clone());
    caller.constructor_key_for_call(&site, call)?;
    let OriginalCallSourceCallerV1::Constructor {
        row,
        input: original,
    } = caller
    else {
        return Err("[freeze:contract][construction-call/source-caller]".into());
    };
    if !std::ptr::eq(original.function(), input.function()) {
        return Err("[freeze:contract][construction-call/source-input]".into());
    }
    let Ok(source) = row.construction_source() else {
        return Ok(None);
    };
    let Some(loan) = source.child_call_source_v1(&site)? else {
        return Ok(None);
    };
    let request = loan.call();
    let (_, _, class) = request
        .stored_child()
        .ok_or("[freeze:contract][construction-call/source-kind]")?;
    let shape = input
        .body_shape()
        .ok_or("[freeze:contract][construction-call/source-shape]")?;
    let mut fields = shape
        .expressions()
        .iter()
        .filter_map(|expression| match expression {
            crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                site,
                object,
                field,
            } if site == request.receiver_site() => Some((object, field)),
            _ => None,
        });
    let (parent_site, field) = fields
        .next()
        .ok_or("[freeze:contract][construction-call/source-field]")?;
    if fields.next().is_some()
        || source.object() != row.object()
        || source.constructor().is_none_or(|(source_id, owner)| {
            !source_id.same_as(row.source_id()) || *owner != input.owner()
        })
        || request.receiver_site() != call.receiver_site()
        || request
            .arguments()
            .iter()
            .ne(call.arguments().iter().map(|argument| argument.site()))
    {
        return Err("[freeze:contract][construction-call/source-identity]".into());
    }
    Ok(Some(StoredReceiverSourceV1 {
        parent_binding: request.receiver_binding(),
        parent_site: parent_site.clone(),
        parent_class: row.box_name().into(),
        field_name: field.clone(),
        child_class: class.into(),
        origin: StoredReceiverSourceOriginV1::Constructor(loan),
        parent_new: None,
        guard: None,
    }))
}
