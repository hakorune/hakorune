//! Exact returned-construction child provenance. Candidates carry no Home permission.
use super::call_witness::CallWitnessSourceV1;
use super::*;
use crate::ast::ASTNode;
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::compiler::source_view::ExprChildRoleV1;
use crate::mir::normal_callable_semantic_package::{
    instance_construction::ConstructionStoreRhsV1,
    instance_constructor_semantic::VerifiedInstanceConstructorSemanticBatchV1,
    BirthFormalUseCoverageV1,
};
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, OwnedExprSiteV1};
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
use std::rc::Rc;

#[derive(Debug)]
pub(crate) struct SourceConstructionChildRelationV1 {
    outer: OwnedExprSiteV1,
    field: CanonicalFieldRefV1,
    child: CanonicalObjectIdV1,
    unqualified_dynamic: bool,
    constructor_source: crate::parser::ConstructorSourceIdV1,
    constructor_owner: FunctionOwnerIdV1,
    /// The Birth formal that carried the child; `None` when the Birth body
    /// itself constructs the stored child (a provider `new`).
    formal: Option<(BindingRefV1, u32)>,
    actual: OwnedExprSiteV1,
    witnesses: Box<[Rc<ResultOriginWitnessV1>]>,
    store: crate::mir::resolved_semantics::ResolvedAssignmentSourceV1,
    store_source: Result<Option<super::super::field_write_claim::OriginalFieldWriteSourceLoanV1>, &'static str>,
}
// This source-issued immutable product has identity equality. Structurally
// equal facts from another issuance never replace the original relation loan.
impl PartialEq for SourceConstructionChildRelationV1 {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self, other) }
}
impl Eq for SourceConstructionChildRelationV1 {}
impl SourceConstructionChildRelationV1 {
    pub(crate) fn outer(&self) -> &OwnedExprSiteV1 {
        &self.outer
    }
    pub(crate) fn field(&self) -> CanonicalFieldRefV1 {
        self.field
    }
    pub(crate) fn child(&self) -> CanonicalObjectIdV1 {
        self.child
    }
    pub(crate) fn is_unqualified_dynamic_v1(&self) -> bool {
        self.unqualified_dynamic
    }
    pub(crate) fn constructor_source(&self) -> &crate::parser::ConstructorSourceIdV1 {
        &self.constructor_source
    }
    pub(crate) fn constructor_owner(&self) -> FunctionOwnerIdV1 {
        self.constructor_owner
    }
    pub(crate) fn formal_binding(&self) -> Option<BindingRefV1> {
        self.formal.map(|(binding, _)| binding)
    }
    pub(crate) fn formal_ordinal(&self) -> Option<u32> {
        self.formal.map(|(_, ordinal)| ordinal)
    }
    pub(crate) fn actual(&self) -> &OwnedExprSiteV1 {
        &self.actual
    }
    pub(crate) fn witnesses(&self) -> &[Rc<ResultOriginWitnessV1>] {
        &self.witnesses
    }

    /// Local New provenance remains in the source census; it is not an
    /// incoming argument loan or permission to transfer a Home.
    pub(crate) fn requires_argument_loan_v1(&self) -> bool {
        self.formal.is_some() && !matches!(self.witnesses.as_ref(), [witness]
            if witness.site() == &self.actual
                && matches!(witness.origin(), ResultValueOriginV1::Fresh(_))
                && matches!(witness.step(), ResultWitnessStepV1::LocalConstruction(source)
                    if source.read == self.actual))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn has_moved_local_origin_v1(&self) -> bool {
        self.witnesses.iter().any(|witness| {
            matches!(witness.step(), ResultWitnessStepV1::LocalConstruction(source)
                if source.read != self.actual)
        })
    }

    pub(crate) fn original_field_name_v1(&self) -> Result<&str, &'static str> {
        Ok(self.store_source.as_ref().map_err(|issue| *issue)?
            .as_ref().ok_or("returned-field/store-source-missing")?.write().field())
    }

    /// Exact immutable Provided residence; separate from the child's value class.
    pub(crate) fn provided_field_source_v1(
        &self, owner_box: &str,
    ) -> Result<&super::super::field_write_claim::OriginalFieldWriteSourceLoanV1, &'static str> {
        if self.unqualified_dynamic {
            return Err("returned-field/store-source-unqualified");
        }
        // This preflight projection has no Normal acquisition or argument
        // loan. The moved read stays in the source cohort for identity and
        // the later exact argument join.
        if self.has_moved_local_origin_v1() {
            return Err("returned-field/store-source-incomplete");
        }
        let source = self.store_source.as_ref().map_err(|issue| *issue)?
            .as_ref().ok_or("returned-field/store-source-missing")?;
        let corroborated = match (self.formal, self.witnesses.as_ref()) {
            (Some(_), _) => source.corroborates_sole_provided_birth_v1(owner_box, &self.constructor_source,
                self.constructor_owner, &self.store),
            // A Birth-constructed child: the sole writer is that Birth's own `new`.
            (None, [witness]) => matches!(witness.origin(), ResultValueOriginV1::Fresh(class)
                if source.corroborates_sole_construction_provider_v1(owner_box, source.write().field(),
                    &self.constructor_source, self.actual.site(), class)),
            (None, _) => false,
        };
        if !corroborated {
            return Err("returned-field/store-source-incomplete");
        }
        Ok(source)
    }

    pub(crate) fn unqualified_field_source_v1(
        &self, owner_box: &str,
    ) -> Result<&super::super::field_write_claim::OriginalFieldWriteSourceLoanV1, &'static str> {
        if !self.unqualified_dynamic {
            return Err("returned-field/store-source-qualified");
        }
        let source = self.store_source.as_ref().map_err(|issue| *issue)?
            .as_ref().ok_or("returned-field/store-source-missing")?;
        if !source.corroborates_sole_provided_birth_v1(owner_box, &self.constructor_source,
            self.constructor_owner, &self.store) {
            return Err("returned-field/store-source-incomplete");
        }
        Ok(source)
    }
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn attach_source_child_relations_v1(
    facts: &mut OrdinaryNewResultClassClaimsV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &super::super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    app_main: Option<&crate::mir::normal_callable_semantic_package::ordinary_new_coseal::BorrowedAppMainSourceLoanV1<'_>>,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    fields: &super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    parameters: &super::super::super::model::OwnedCallableParameterContractsV1,
) -> Result<(), super::super::OrdinaryNewCoSealIssueV1> {
    facts.attach_field_inventory_v1(fields);
    let mut dynamic_classes = BTreeMap::<CanonicalFieldRefV1, BTreeSet<CanonicalObjectIdV1>>::new();
    let mut expected_dynamic_sites = BTreeMap::<CanonicalObjectIdV1, BTreeSet<OwnedExprSiteV1>>::new();
    let mut sites_complete = true;
    let mut new_sites = Vec::new();
    let result_construction_sites: BTreeSet<_> = facts.source_rows().flat_map(|(_, rows)| rows.iter())
        .flat_map(|row| row.witnesses())
        .filter_map(|witness| witness.construction_site_v1().cloned())
        .chain(facts.map_install_constructions_v1())
        .collect();
    for declaration in batch.declarations() {
        let slot = declaration.batch_slot();
        let key = match selected.key_for_batch_slot(slot) {
            Some(SelectedNormalCallableKeyV1::Cataloged(key)) => Some(key.clone()),
            _ => app_main.filter(|main| main.batch_slot() == slot
                && main.matches_function(declaration.owner(), slot, main.catalog_key())
                && parameters.iter().filter(|row| row.owner == declaration.owner()
                    && main.matches_contract(row)).count() == 1)
                .map(|main| main.catalog_key().clone()),
        };
        batch.with_lowering_input(slot, |input| {
            for construction in input.function().expression_source().constructions() {
                let outer = OwnedExprSiteV1::new(input.owner(), construction.site().clone());
                let Some(parent_object) = parent_object_for_outer(&outer, input, batch, constructors) else {
                    // An unresolved ordinary declaration cannot disappear from
                    // a proof that claims to cover every construction.
                    if !hakorune_runtime::box_trait::is_builtin_box(construction.class())
                        || batch.ordinary_box_coverage().row_for(construction.class()).is_err()
                        || batch.ordinary_box_coverage().row_for(construction.class()).ok().flatten().is_some() {
                        sites_complete = false;
                    }
                    continue;
                };
                expected_dynamic_sites.entry(parent_object).or_default().insert(outer.clone());
                if birth_owner_for_outer(&outer, input, batch, constructors).is_some() {
                    if let Some(key) = &key {
                        for (field, child) in dynamic_child_classes_for_outer(
                            &outer, input, slot, key, facts, batch, selected, constructors, fields, parameters,
                        ) {
                            dynamic_classes.entry(field).or_default().insert(child);
                        }
                    }
                }
                new_sites.push((slot, key.clone(), outer.clone(), result_construction_sites.contains(&outer)));
            }
            // Nested owners are not joined above. A construction there must
            // keep the provisional cohort incomplete rather than disappear.
            if input.forest().semantic_owners().any(|(owner, nested)| owner != input.owner()
                && owner_has_construction_v1(nested)) {
                sites_complete = false;
            }
        }).map_err(|_| super::super::OrdinaryNewCoSealIssueV1::BatchLoan)?;
    }
    // Join original Birth-root New sites into the same census. An expected
    // site grants no field relation: missing argument/field proofs still fail
    // that class's complete (site, field) coverage below.
    for row in constructors.rows().iter().filter(|row| row.kind() == crate::parser::ConstructorSourceKindV1::Birth) {
        let input = row.lowering_input(batch.source_ast())
            .map_err(|_| super::super::OrdinaryNewCoSealIssueV1::BatchLoan)?;
        for construction in input.function().expression_source().constructions() {
            let outer = OwnedExprSiteV1::new(input.owner(), construction.site().clone());
            if let Some(object) = parent_object_for_outer(&outer, input, batch, constructors) {
                if expected_dynamic_sites.values().any(|sites| sites.contains(&outer)) {
                    sites_complete = false;
                    continue;
                }
                expected_dynamic_sites.entry(object).or_default().insert(outer);
            } else if !hakorune_runtime::box_trait::is_builtin_box(construction.class())
                || batch.ordinary_box_coverage().row_for(construction.class()).is_err()
                || batch.ordinary_box_coverage().row_for(construction.class()).ok().flatten().is_some() {
                sites_complete = false;
            }
        }
        if input.forest().semantic_owners().any(|(owner, nested)| owner != input.owner()
            && owner_has_construction_v1(nested)) { sites_complete = false; }
    }

    let dynamic_classes: BTreeMap<_, _> = dynamic_classes.into_iter()
        .filter_map(|(field, classes)| (classes.len() == 1).then(|| (field, *classes.first().unwrap())))
        .collect();
    let mut relations = BTreeMap::new();
    for (slot, key, outer, is_result_construction) in new_sites {
        let Some(key) = key else { continue; };
        batch.with_lowering_input(slot, |input| {
            for relation in join_outer(
                &outer,
                input,
                slot,
                &key,
                facts,
                batch,
                selected,
                constructors,
                fields,
                parameters,
                &dynamic_classes,
            ) {
                // Dynamic relations retain their existing result-only scope.
                // Typed relations may also describe an original local New.
                if !is_result_construction && relation.unqualified_dynamic { continue; }
                relations.insert((relation.outer.clone(), relation.field), relation);
            }
        }).map_err(|_| super::super::OrdinaryNewCoSealIssueV1::BatchLoan)?;
    }

    // Per (site, field): 0 = only Null, 1 = only Fresh child, 2 = Null or Fresh child.
    let mut dynamic_fields = BTreeMap::<
        CanonicalObjectIdV1,
        BTreeMap<OwnedExprSiteV1, BTreeMap<CanonicalFieldRefV1, Option<u8>>>,
    >::new();
    for relation in relations.values().filter(|relation| relation.unqualified_dynamic) {
        let witnesses = relation.witnesses();
        let all_valid = !witnesses.is_empty() && witnesses.iter().all(|witness| match witness.origin() {
            ResultValueOriginV1::Null => true,
            ResultValueOriginV1::Fresh(class) => batch.ordinary_box_coverage()
                .row_for(class).ok().flatten()
                .and_then(|source| constructors.object_for(&source).ok()) == Some(relation.child()),
            _ => false,
        });
        let nulls = witnesses.iter().filter(|witness| matches!(witness.origin(), ResultValueOriginV1::Null)).count();
        let category = all_valid.then(|| if nulls == 0 { 1 } else if nulls == witnesses.len() { 0 } else { 2 });
        dynamic_fields.entry(relation.field.object()).or_default()
            .entry(relation.outer.clone()).or_default().insert(relation.field, category);
    }
    let rejected_dynamic_objects: BTreeSet<_> = expected_dynamic_sites.iter().filter_map(|(object, sites)| {
        let fields = dynamic_fields.get(object);
        let mut expected_fields: Option<BTreeSet<CanonicalFieldRefV1>> = None;
        let complete = !sites.is_empty() && sites.iter().all(|site| {
            let Some(current) = fields.and_then(|rows| rows.get(site)) else { return false; };
            if current.is_empty() || current.values().any(|category| category.is_none())
                || current.values().copied().flatten().collect::<BTreeSet<_>>().len() != 1 { return false; }
            let current_fields: BTreeSet<_> = current.keys().copied().collect();
            match expected_fields.as_ref() {
                Some(expected) => expected == &current_fields,
                None => { expected_fields = Some(current_fields); true }
            }
        });
        (!complete).then_some(*object)
    }).collect();
    relations.retain(|_, relation| !relation.unqualified_dynamic
        || !rejected_dynamic_objects.contains(&relation.field.object()));
    facts.attach_child_relations(relations, expected_dynamic_sites, sites_complete);
    Ok(())
}

fn owner_has_construction_v1(owner: &crate::mir::resolved_semantics::VerifiedSemanticOwnerProductV1) -> bool {
    use crate::mir::resolved_semantics::VerifiedSemanticOwnerProductV1;
    match owner {
        VerifiedSemanticOwnerProductV1::Function(function) => function.expression_source().constructions().next().is_some(),
        VerifiedSemanticOwnerProductV1::Script(script) => script.expression_source().constructions().next().is_some(),
    }
}

fn join_outer(
    outer: &OwnedExprSiteV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    slot: u32,
    key: &CanonicalSameModuleCallableKeyV1,
    facts: &OrdinaryNewResultClassClaimsV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &super::super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    fields: &super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    parameters: &super::super::super::model::OwnedCallableParameterContractsV1,
    dynamic_classes: &BTreeMap<CanonicalFieldRefV1, CanonicalObjectIdV1>,
) -> Vec<SourceConstructionChildRelationV1> {
    let mut result = Vec::new();
    if outer.owner() != input.owner() {
        return result;
    }
    let Ok(located) = input.source().expr_at(outer) else {
        return result;
    };
    let ASTNode::New {
        class,
        arguments,
        field_initializers,
        ..
    } = located.node()
    else {
        return result;
    };
    if !field_initializers.is_empty() {
        return result;
    }
    let Ok(Some(parent)) = batch.ordinary_box_coverage().row_for(class) else {
        return result;
    };
    let Ok(Some(birth)) = constructors.birth_for(&parent, arguments.len()) else {
        return result;
    };
    let Ok(plan) = birth.construction_source() else {
        return result;
    };
    let Some((source, owner)) = plan.constructor() else {
        return result;
    };
    let [root] = birth.forest().roots() else {
        return result;
    };
    if !source.same_as(birth.source_id())
        || owner != root
        || owner.compilation_brand() != input.owner().compilation_brand()
        || plan.object() != birth.object()
        || constructors.object_for(&parent).ok() != Some(plan.object())
    {
        return result;
    }
    for store in plan.stores() {
        if let ConstructionStoreRhsV1::ProviderConstruction { site, class: provider_class, object: Some(provider_child), .. } = store.rhs() {
            // The Birth body constructs the stored child itself: its Fresh
            // construction is the whole provenance, with no caller actual.
            let sole = plan.stores().iter().filter(|other| other.field() == store.field()).count() == 1;
            let same_class = batch.ordinary_box_coverage().row_for(provider_class).ok().flatten()
                .and_then(|row| constructors.object_for(&row).ok()) == Some(provider_child.object());
            let declared = matches!(store.mode(), Ok(crate::mir::instruction::FieldSetModeV1::ExactSlot));
            let Some(assignment) = store.assignment() else { continue; };
            if !sole || !same_class || !declared || store.field().object() != plan.object() {
                note_relation_declined(outer, store.field(), 96);
                continue;
            }
            let actual = OwnedExprSiteV1::new(*owner, site.clone());
            result.push(SourceConstructionChildRelationV1 {
                outer: outer.clone(),
                field: store.field(),
                child: provider_child.object(),
                unqualified_dynamic: false,
                constructor_source: source.clone(),
                constructor_owner: *owner,
                formal: None,
                actual: actual.clone(),
                witnesses: Box::new([Rc::new(ResultOriginWitnessV1 {
                    site: actual,
                    origin: ResultValueOriginV1::Fresh(provider_class.clone()),
                    step: super::witness::ResultWitnessStepV1::FreshConstruction,
                })]),
                store: assignment.clone(),
                store_source: fields.original_write_source_v1(*owner, assignment.target_site()),
            });
            continue;
        }
        let ConstructionStoreRhsV1::Parameter { site, binding, provided } = store.rhs() else {
            note_relation_declined(outer, store.field(), 99);
            continue;
        };
        if plan
            .stores()
            .iter()
            .filter(|other| other.field() == store.field())
            .count()
            != 1
        {
            continue;
        }
        if store.field().object() != plan.object() || binding.owner() != *owner {
            continue;
        }
        let Some(formal) = birth
            .formal_contracts()
            .iter()
            .find(|formal| formal.binding() == *binding)
        else {
            note_relation_declined(outer, store.field(), 99);
            continue;
        };
        let (child, unqualified_dynamic) = match (provided, formal.uses()) {
            (Some(child), BirthFormalUseCoverageV1::ObjectFieldStores { sites }) if sites.contains(site) => (*child, false),
            (None, BirthFormalUseCoverageV1::UnqualifiedFieldStores { sites }) if sites.contains(site) => {
                let Some(child) = dynamic_classes.get(&store.field()).copied() else { note_relation_declined(outer, store.field(), 98); continue; };
                (child, true)
            }
            _ => { note_relation_declined(outer, store.field(), 97); continue; }
        };
        let Ok(actual) = input
            .source()
            .child_expr_from_expr(&located, ExprChildRoleV1::CallArgument(formal.ordinal()))
        else {
            note_relation_declined(outer, store.field(), 99);
            continue;
        };
        let actual = OwnedExprSiteV1::new(actual.owner(), actual.site().clone());
        if actual.owner() != input.owner() {
            continue;
        }
        let Some(witnesses) = actual_witnesses(
            &actual, formal.is_take() && formal.declares_exact_object(),
            input, slot, key, facts, batch, selected, fields, parameters,
        ) else {
            note_relation_declined(outer, store.field(), 99);
            continue;
        };
        if witnesses.is_empty()
            || !witnesses.iter().all(|witness| {
                class_agrees(
                    witness.origin(),
                    child,
                    input,
                    slot,
                    batch,
                    constructors,
                    parameters,
                )
            })
        {
            continue;
        }
        let Some(assignment) = store.assignment() else { continue; };
        result.push(SourceConstructionChildRelationV1 {
            outer: outer.clone(),
            field: store.field(),
            child,
            unqualified_dynamic,
            constructor_source: source.clone(),
            constructor_owner: *owner,
            formal: Some((*binding, formal.ordinal())),
            actual,
            witnesses: witnesses.into_boxed_slice(),
            store: assignment.clone(),
            store_source: fields.original_write_source_v1(*owner, assignment.target_site()),
        });
    }
    result
}

fn birth_owner_for_outer(
    outer: &OwnedExprSiteV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
) -> Option<FunctionOwnerIdV1> {
    if outer.owner() != input.owner() { return None; }
    let located = input.source().expr_at(outer).ok()?;
    let ASTNode::New { class, arguments, field_initializers, .. } = located.node() else { return None; };
    if !field_initializers.is_empty() { return None; }
    let parent = batch.ordinary_box_coverage().row_for(class).ok().flatten()?;
    let birth = constructors.birth_for(&parent, arguments.len()).ok().flatten()?;
    let source = birth.construction_source().as_ref().ok()?;
    let (constructor, owner) = source.constructor()?;
    let [root] = birth.forest().roots() else { return None; };
    (constructor.same_as(birth.source_id()) && *owner == *root && source.object() == birth.object()
        && constructors.object_for(&parent).ok() == Some(source.object())).then_some(*owner)
}

fn parent_object_for_outer(
    outer: &OwnedExprSiteV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
) -> Option<CanonicalObjectIdV1> {
    if outer.owner() != input.owner() { return None; }
    let located = input.source().expr_at(outer).ok()?;
    let ASTNode::New { class, .. } = located.node() else { return None; };
    let parent = batch.ordinary_box_coverage().row_for(class).ok().flatten()?;
    constructors.object_for(&parent).ok()
}

/// Gather exact non-null class anchors from all direct result constructions.
/// Null-only sites are completed by the same field's source-ordered Births
/// after this cohort fold; each site still retains its own argument witness.
#[allow(clippy::too_many_arguments)]
fn dynamic_child_classes_for_outer(
    outer: &OwnedExprSiteV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    slot: u32,
    key: &CanonicalSameModuleCallableKeyV1,
    facts: &OrdinaryNewResultClassClaimsV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &super::super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    fields: &super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    parameters: &super::super::super::model::OwnedCallableParameterContractsV1,
) -> Vec<(CanonicalFieldRefV1, CanonicalObjectIdV1)> {
    let mut result = Vec::new();
    let Some(_owner) = birth_owner_for_outer(outer, input, batch, constructors) else { return result; };
    let Ok(located) = input.source().expr_at(outer) else { return result; };
    let ASTNode::New { class, arguments, .. } = located.node() else { return result; };
    let Ok(Some(parent)) = batch.ordinary_box_coverage().row_for(class) else { return result; };
    let Ok(Some(birth)) = constructors.birth_for(&parent, arguments.len()) else { return result; };
    let Ok(source) = birth.construction_source() else { return result; };
    if source.constructor().map(|(constructor, source_owner)| (constructor.same_as(birth.source_id()), *source_owner))
        != Some((true, _owner)) { return result; }

    for store in source.stores() {
        let ConstructionStoreRhsV1::Parameter { site, binding, provided: None } = store.rhs() else { continue; };
        if store.field().object() != source.object() || binding.owner() != _owner
            || source.stores().iter().filter(|other| other.field() == store.field()).count() != 1 { continue; }
        let Some(formal) = birth.formal_contracts().iter().find(|formal| formal.binding() == *binding) else { continue; };
        let BirthFormalUseCoverageV1::UnqualifiedFieldStores { sites } = formal.uses() else { continue; };
        if !sites.contains(site) { continue; }
        let Ok(actual) = input.source().child_expr_from_expr(
            &located, ExprChildRoleV1::CallArgument(formal.ordinal()),
        ) else { continue; };
        let actual = OwnedExprSiteV1::new(actual.owner(), actual.site().clone());
        if actual.owner() != input.owner() { continue; }
        let Some(witnesses) = actual_witnesses(
            &actual, false, input, slot, key, facts, batch, selected, fields, parameters,
        ) else { note_relation_declined(outer, store.field(), 200); continue; };
        let mut children = BTreeSet::new();
        let valid = !witnesses.is_empty() && witnesses.iter().all(|witness| match witness.origin() {
            ResultValueOriginV1::Null => true,
            ResultValueOriginV1::Fresh(child_class) => batch.ordinary_box_coverage().row_for(child_class)
                .ok().flatten().and_then(|source| constructors.object_for(&source).ok())
                .is_some_and(|child| { children.insert(child); true }),
            _ => false,
        });
        if valid && children.len() == 1 {
            result.push((store.field(), *children.first().unwrap()));
        }
    }
    result
}

fn actual_witnesses(
    actual: &OwnedExprSiteV1,
    owns_child: bool,
    input: ResolvedFunctionLoweringInputV1<'_>,
    slot: u32,
    caller: &CanonicalSameModuleCallableKeyV1,
    facts: &OrdinaryNewResultClassClaimsV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &super::super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    fields: &super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    parameters: &super::super::super::model::OwnedCallableParameterContractsV1,
) -> Option<Vec<Rc<ResultOriginWitnessV1>>> {
    let function = input.function();
    if matches!(
        function.expression_source().literal(actual.site()),
        Some(ResolvedLiteralSourceV1::Null)
    ) {
        return Some(vec![Rc::new(ResultOriginWitnessV1 {
            site: actual.clone(),
            origin: ResultValueOriginV1::Null,
            step: ResultWitnessStepV1::NullLiteral,
        })]);
    }
    let shape = input.body_shape()?;
    // For an original take formal, the move's operand gives the child's
    // source class. The witness still names the whole actual, and the move
    // must go through the ordinary argument loan.
    let read = if owns_child {
        function.expression_source().stored_value_operand(actual.site())
    } else {
        actual.site()
    };
    let forwarded = if let Some(ResolvedLexicalRefV1::Local(binding)) = function.variable_ref(read) {
        match function.binding(binding)?.kind() {
            BindingKindV1::Parameter { index } if read == actual.site() => {
                let parameter = parameter_contract(parameters, slot, binding)?;
                if parameter.ordinal != index || !binding_is_unrebound(function, binding)
                    || !matches!(parameter.kind, crate::mir::callable_parameter_contract::CallableParameterContractKindV1::DeclaredObject(_)) { return None; }
                return Some(
                    [
                        ResultValueOriginV1::Null,
                        ResultValueOriginV1::ForwardFormal { ordinal: index },
                    ]
                    .into_iter()
                    .map(|origin| {
                        Rc::new(ResultOriginWitnessV1 {
                            site: actual.clone(),
                            origin,
                            step: ResultWitnessStepV1::Formal {
                                binding,
                                ordinal: index,
                            },
                        })
                    })
                    .collect(),
                );
            }
            BindingKindV1::Local { .. } => {
                let read_site = OwnedExprSiteV1::new(actual.owner(), read.clone());
                if let Some(source) = super::witness::capture_local_construction_result_v1(input, binding, &read_site) {
                    return Some(vec![Rc::new(ResultOriginWitnessV1 {
                        site: actual.clone(),
                        origin: ResultValueOriginV1::Fresh(source.construction.class().into()),
                        step: ResultWitnessStepV1::LocalConstruction(source),
                    })]);
                }
                if read != actual.site() { return None; }
                let call =
                    OwnedExprSiteV1::new(input.owner(), sole_initializer_site(function, binding)?);
                let source = facts
                    .original_local_call_source_v1(batch, selected, fields, &call, binding, parameters, None)
                    .ok()??;
                return source.compose_at_v1(actual, facts, batch, parameters).ok();
            }
            _ => return None,
        }
    } else {
        let (key, actuals) = resolve_call_key(
            actual.site(),
            function,
            shape,
            caller,
            batch,
            selected,
            fields,
        )?;
        PendingExitV1::Fwd {
            call_site: actual.clone(),
            key,
            actuals,
            receiver: super::call_witness::original_receiver_actual_v1(function, shape, actual.site()),
        }
    };
    let PendingExitV1::Fwd {
        call_site,
        key,
        actuals,
        receiver,
    } = forwarded
    else {
        return None;
    };
    let source = CallWitnessSourceV1::verify(actual, &call_site, &key, &actuals)?;
    source.with_receiver(receiver.as_ref()).compose(facts.outcomes(&key)?, parameters, slot)
}

pub(super) fn class_agrees(
    origin: &ResultValueOriginV1,
    child: CanonicalObjectIdV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    slot: u32,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    parameters: &super::super::super::model::OwnedCallableParameterContractsV1,
) -> bool {
    use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
    let name = match origin {
        ResultValueOriginV1::MapHeld { .. } | ResultValueOriginV1::BorrowedReceiver { .. } => return false,
        ResultValueOriginV1::Null => return true,
        ResultValueOriginV1::Fresh(name) => name,
        ResultValueOriginV1::ForwardFormal { ordinal } => {
            let Some(parameter) = parameters
                .iter()
                .find(|row| row.batch_slot == slot && row.owner == input.owner())
                .and_then(|row| {
                    row.parameters
                        .iter()
                        .find(|parameter| parameter.ordinal == *ordinal)
                })
            else {
                return false;
            };
            if parameter.binding.owner() != input.owner()
                || !matches!(input.function().binding(parameter.binding).map(|record| record.kind()), Some(BindingKindV1::Parameter { index }) if index == *ordinal)
            {
                return false;
            }
            let CallableParameterContractKindV1::DeclaredObject(name) = &parameter.kind else {
                return false;
            };
            name
        }
    };
    batch
        .ordinary_box_coverage()
        .row_for(name)
        .ok()
        .flatten()
        .and_then(|source| constructors.object_for(&source).ok())
        == Some(child)
}

#[cfg(test)]
#[path = "child_relation_tests.rs"]
mod tests;

/// Default-off (builder debug flag): a store of a construction was not joined to a child relation.
#[inline(never)]
fn note_relation_declined(outer: &OwnedExprSiteV1, field: CanonicalFieldRefV1, check: u32) {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[child-relation] declined outer={outer:?} field={field:?} check={check}");
    }
}
