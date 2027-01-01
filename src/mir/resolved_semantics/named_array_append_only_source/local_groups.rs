//! Connected local residences of the original Array constructions.

use super::*;
use crate::mir::resolved_semantics::{
    source_value_flow::SourceValueOriginV1, BindingRefV1, ResolvedAssignmentFormV1,
    ResolvedAssignmentTargetV1, VerifiedResolvedBodyShapeInventoryV1,
};
use std::collections::BTreeMap;

/// Reads are kept per reaching construction from the start, so a closed
/// group hands each root exactly its own reads without a second pass.
#[derive(Default)]
struct LocalUses {
    neighbours: BTreeSet<BindingRefV1>,
    reads: BTreeMap<SourceExprSiteV1, BTreeSet<SourceExprSiteV1>>,
    shares: BTreeSet<SourceExprSiteV1>,
    incomplete: bool,
    changes_home: bool,
}

pub(super) fn closed_groups<'core>(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    ordinary: &ParserOrdinaryBoxSourceCoverageV1,
    brands: &VerifiedBrandProgramDeclarationCatalogV1,
    eligible: &impl Fn(&NamedArrayConstructionSourceV1) -> bool,
    core: &impl Fn(&SourceExprSiteV1) -> Option<&'core crate::mir::resolved_semantics::VerifiedResolverCoreMethodCallableContractV1>,
    original_results: crate::mir::resolved_semantics::callable_source_ledger::CallableValueResultSourcesV1<'_, '_>,
) -> impl Iterator<
    Item = Vec<(
        NamedArrayConstructionSourceV1,
        BTreeSet<SourceExprSiteV1>,
        BTreeSet<SourceExprSiteV1>,
    )>,
> {
    let mut allocations: BTreeMap<_, _> = ledger.local_value_writes_v1(shape)
        .filter_map(|write| {
            let source = NamedArrayConstructionSourceV1::issue_write_allocation_v1(
                ledger, write, ordinary, brands,
            )
            .ok()?;
            Some((source.construction().clone(), source))
        })
        .collect();
    if allocations.is_empty() || shape.owner() != ledger.owner() {
        return Vec::new().into_iter();
    }

    let non_array_value = |site: &SourceExprSiteV1| {
        let array_holder = ledger.method_call_source_v1(site).and_then(|call| {
            let read = call.receiver_site();
            let ResolvedLexicalRefV1::Local(binding) = ledger.variable_ref(read)? else {
                return None;
            };
            let origins = ledger.lexical_read_origins_v1(read, binding)?;
            let origin = SourceValueOriginV1::single_expression_v1(&origins)?;
            allocations.contains_key(origin).then_some(binding)
        });
        let result_sources = crate::mir::resolved_semantics::callable_source_ledger::CallableValueResultSourcesV1 {
            array_holder,
            ..original_results
        };
        ledger.value_source_at(site, core, result_sources)
            .is_some_and(|value| value.scalar_kind().is_some() || value.is_text() || value.is_plain_carrier())
    };
    let mut bindings = BTreeMap::<BindingRefV1, LocalUses>::new();
    let mut read_roots = BTreeSet::new();
    for (site, reference) in ledger.variable_refs() {
        let ResolvedLexicalRefV1::Local(binding) = *reference else {
            continue;
        };
        if matches!(ledger.assignment_target(site),
            Some(ResolvedAssignmentTargetV1::BindingRebind(target)) if *target == binding)
        {
            continue;
        }
        let origins = ledger.lexical_read_origins_v1(site, binding);
        let exact = origins.as_deref()
            .and_then(SourceValueOriginV1::single_expression_v1)
            .and_then(|origin| allocations.get(origin));
        let uses = bindings.entry(binding).or_default();
        uses.incomplete |= exact.is_none() && !origins.as_deref()
            .and_then(SourceValueOriginV1::single_expression_v1).is_some_and(non_array_value);
        if let Some(construction) = exact {
            uses.reads.entry(construction.construction().clone()).or_default().insert(site.clone());
            read_roots.insert(site);
        }
        for origin in origins.iter().flatten() {
            if let SourceValueOriginV1::Expression(origin) = origin {
                if let Some(source) = allocations.get(origin) {
                    uses.neighbours.insert(source.binding());
                }
            }
        }
    }

    let mut write = |binding, value: Option<&SourceExprSiteV1>, plain: bool, changes_home: bool| {
        let uses = bindings.entry(binding).or_default();
        let source = value.and_then(|site| match ledger.variable_ref(site) {
            Some(ResolvedLexicalRefV1::Local(source)) => Some(source),
            _ => None,
        });
        if let Some(source) = source {
            uses.neighbours.insert(source);
        }
        let proved = plain
            && value.is_some_and(|site| {
                if let Some(source) = allocations.get(site) {
                    source.binding() == binding
                } else {
                    read_roots.contains(site)
                }
            });
        uses.changes_home |= changes_home;
        uses.incomplete |= !proved && !changes_home;
        if let Some(source) = source {
            let uses = bindings.entry(source).or_default();
            if proved {
                uses.shares.extend(value.cloned());
            }
        }
    };
    for local in ledger.initializer_relations() {
        write(local.binding(), local.initializer_site(), true,
            local.initializer_site().is_some_and(non_array_value));
    }
    let assignments: BTreeMap<_, _> = shape
        .assignment_sources()
        .iter()
        .map(|row| (row.target_site(), row))
        .collect();
    for (site, target) in ledger.assignment_targets() {
        let ResolvedAssignmentTargetV1::BindingRebind(binding) = target else {
            continue;
        };
        let assignment = assignments.get(site);
        write(
            *binding,
            assignment.map(|row| row.value_site()),
            assignment.is_some_and(|row| row.form() == ResolvedAssignmentFormV1::Plain),
            assignment.is_some_and(|row| row.form() == ResolvedAssignmentFormV1::Plain
                && crate::mir::resolved_semantics::SourcePathSegmentV1::root_statement(row.statement_site().node().segments())
                    .is_some_and(|(_, nested)| nested.is_empty())
                && (non_array_value(row.value_site()) || allocations.contains_key(row.value_site()))),
        );
    }

    let links: Vec<_> = bindings
        .iter()
        .flat_map(|(&binding, uses)| uses.neighbours.iter().map(move |&other| (other, binding)))
        .collect();
    for (binding, other) in links {
        bindings
            .entry(binding)
            .or_default()
            .neighbours
            .insert(other);
    }

    let mut groups = Vec::new();
    while let Some((_, construction)) = allocations.pop_first() {
        let mut queue = vec![construction.binding()];
        let mut members = BTreeSet::new();
        let mut incomplete = false;
        let mut changes_home = false;
        let mut reads = BTreeMap::<_, BTreeSet<_>>::new();
        let mut shares = BTreeSet::new();
        while let Some(binding) = queue.pop() {
            if !members.insert(binding) {
                continue;
            }
            let uses = bindings.remove(&binding).unwrap_or_default();
            changes_home |= uses.changes_home;
            incomplete |= uses.incomplete || !ledger.uncaptured_binding(binding);
            queue.extend(uses.neighbours);
            for (construction, sites) in uses.reads {
                reads.entry(construction).or_default().extend(sites);
            }
            shares.extend(uses.shares);
        }
        let mut roots = vec![construction];
        allocations.retain(|_, source| {
            if members.contains(&source.binding()) {
                roots.push(source.clone());
                false
            } else {
                true
            }
        });
        if incomplete || changes_home && !shares.is_empty() || !roots.iter().all(eligible) {
            continue;
        }
        // Each accepted use has one reaching allocation. A join of distinct
        // placements belongs to its connected group but has no usable Home.
        groups.push(
            roots
                .into_iter()
                .map(|root| {
                    let uses = reads.remove(root.construction()).unwrap_or_default();
                    (root, uses, shares.clone())
                })
                .collect(),
        );
    }
    groups.into_iter()
}
