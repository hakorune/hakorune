//! Original call-argument roots that require the existing checked carrier entry.
use super::*;

/// Source-only demand by original formal and its original I64 requirement.
/// The original actual or its reaching initializer establishes a possible
/// carrier. The checked execution cohort still corroborates each acquisition.
pub(super) fn original_carrier_inputs_v1(
    inventory: &BorrowedIncomingInventoryV1,
    seed_rows: &[OriginalCallSeedsV1],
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
    // These seeds request the existing carrier entry check. They grant no
    // transport: the exact argument frame still has to prove the owned Sub.
    let computed_carriers: BTreeSet<_> = seed_rows.iter().flat_map(|row| {
        row.incoming.arguments.iter().zip(row.seeds.iter()).filter_map(|((_, site, _), seed)| {
            let OriginalFormalActualSeedV1::Binary { owner, source, .. } = seed else {
                return None;
            };
            if *owner != row.incoming.call.owner() || source.site() != site
                || source.operator() != crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Subtract
            {
                return None;
            }
            let left = OwnedExprSiteV1::new(*owner, source.lhs().clone());
            (carrier_roots.contains(&left) || local_carrier(*owner, source.lhs()).is_some())
                .then(|| OwnedExprSiteV1::new(*owner, site.clone()))
        })
    }).collect();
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
                let actual = OwnedExprSiteV1::new(row.call.owner(), site.clone());
                if eligible_parameter(original, *ordinal, *formal)
                    && (local_carrier(row.call.owner(), site).is_some()
                        || carrier_roots.contains(&actual) || computed_carriers.contains(&actual))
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
