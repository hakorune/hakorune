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
}

pub(super) fn closed_groups(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    ordinary: &ParserOrdinaryBoxSourceCoverageV1,
    brands: &VerifiedBrandProgramDeclarationCatalogV1,
    eligible: &impl Fn(&NamedArrayConstructionSourceV1) -> bool,
) -> impl Iterator<
    Item = Vec<(
        NamedArrayConstructionSourceV1,
        BTreeSet<SourceExprSiteV1>,
        BTreeSet<SourceExprSiteV1>,
    )>,
> {
    let mut allocations: BTreeMap<_, _> = ledger
        .initializer_relations()
        .filter_map(|row| {
            let source = NamedArrayConstructionSourceV1::issue_allocation_v1(
                ledger,
                row.binding(),
                ordinary,
                brands,
            )
            .ok()?;
            Some((source.construction().clone(), source))
        })
        .collect();
    if allocations.is_empty() || shape.owner() != ledger.owner() {
        return Vec::new().into_iter();
    }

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
        uses.incomplete |= exact.is_none();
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

    let mut write = |binding, value: Option<&SourceExprSiteV1>, plain| {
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
        uses.incomplete |= !proved;
        if let Some(source) = source {
            let uses = bindings.entry(source).or_default();
            if proved {
                uses.shares.extend(value.cloned());
            }
        }
    };
    for local in ledger.initializer_relations() {
        write(local.binding(), local.initializer_site(), true);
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
        let mut reads = BTreeMap::<_, BTreeSet<_>>::new();
        let mut shares = BTreeSet::new();
        while let Some(binding) = queue.pop() {
            if !members.insert(binding) {
                continue;
            }
            let uses = bindings.remove(&binding).unwrap_or_default();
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
        if incomplete || !roots.iter().all(eligible) {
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
