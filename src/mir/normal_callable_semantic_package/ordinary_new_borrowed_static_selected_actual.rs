//! Source-only forwarding and the stronger selected-loop caller witness.
//! Neither source identity nor a forwarded root grants physical entry permission.

use super::super::borrowed_formal_source::StaticInputParticipationV1;
use super::*;
use crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Source-only decision 27. The selected read uses the resolver's reaching
/// definition; neither the caller's incoming domains nor its legacy draft are
/// an authority on the tag. The packet still checks the actual physical read.
pub(super) fn original_tagged_forward_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    original: &StaticIncomingSourceV1,
    candidate: &BorrowedCallActualCandidateV1,
) -> Option<BorrowedFormalActualSourceV1> {
    let (binding, formal) =
        original_tagged_forward_at_v1(prepared, original, candidate.ordinal, &candidate.site)?;
    let matches_read = match candidate.value {
        BorrowedCallActualValueV1::SelfRooted { binding: observed, root } => {
            observed == binding && root == formal
        }
        BorrowedCallActualValueV1::Scalar(observed, _) | BorrowedCallActualValueV1::Binding(observed) => {
            observed == binding
        }
        _ => false,
    };
    matches_read.then_some(BorrowedFormalActualSourceV1::Forwarded { binding, formal })
}

pub(in crate::mir::normal_callable_semantic_package) fn original_tagged_forward_at_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    original: &StaticIncomingSourceV1,
    ordinal: u32,
    site: &SourceExprSiteV1,
) -> Option<(BindingRefV1, BindingRefV1)> {
    if !prepared.has_tagged_static_input_v1(original.callee_owner(), original.parameters()) {
        return None;
    }
    let (binding, formal) = original_tagged_argument_read_v1(prepared, original, ordinal, site)?;
    Some((binding, formal?))
}

fn original_tagged_argument_read_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    original: &StaticIncomingSourceV1,
    ordinal: u32,
    site: &SourceExprSiteV1,
) -> Option<(BindingRefV1, Option<BindingRefV1>)> {
    let callee = original.parameters().get(ordinal as usize)?;
    if callee.kind != CallableParameterContractKindV1::OpaqueHandle
        || callee.demand != crate::mir::resolved_semantics::HomeDemandV1::Handle
        || callee.ordinal != ordinal
        || callee.binding.owner() != original.callee_owner()
        || original.argument_sites().get(ordinal as usize) != Some(site)
    {
        return None;
    }
    let caller = original.call_site().owner();
    let (binding, formal) = prepared
        .original_formal_uses_v1(caller)
        .ok()?
        .tagged_argument_read_v1(site)?;
    (binding.owner() == caller && formal.is_none_or(|formal| formal.owner() == caller))
        .then_some((binding, formal))
}

impl PreparedBorrowedFormalIngressV1 {
    /// Ownership proof of one synchronous, non-consuming read. The lowerer
    /// still checks the actual call's original tag, SSA payload and order.
    pub(in crate::mir::normal_callable_semantic_package) fn proves_tagged_static_argument_use_v1(
        &self,
        input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        read: &OwnedExprSiteV1,
        binding: BindingRefV1,
        formal: BindingRefV1,
    ) -> Result<bool, String> {
        use crate::mir::resolved_semantics::{SourceNodeSiteV1, SourcePathSegmentV1};

        let Some((SourcePathSegmentV1::Argument(ordinal), parent)) =
            read.site().node().segments().split_last()
        else {
            return Ok(false);
        };
        let site = SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(parent.to_vec()));
        let Some(method) = input.function().method_call_source_v1(&site) else {
            return Ok(false);
        };
        let call = OwnedExprSiteV1::new(input.owner(), site);
        let original = super::static_source::original_static_source_v1(self, &call)?;
        Ok(original.is_some_and(|original| {
            std::sync::Arc::ptr_eq(method, original.method_source())
                && original_tagged_forward_at_v1(self, original, *ordinal, read.site())
                    == Some((binding, formal))
        }))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn static_checked_join_actual_v1(
        &self,
        site: &OwnedExprSiteV1,
        actual: &PreparedBorrowedFormalActualV1,
        binding: BindingRefV1,
    ) -> Result<Option<&crate::mir::resolved_semantics::home_new_prefix::CurrentScalarReadV1>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        let Some(Ok(prepared)) = &self.borrowed_formal_source else {
            return Ok(None);
        };
        let Some(rows) = self.borrowed_formal_actuals.get(site) else {
            return Ok(None);
        };
        let observed = rows.as_ref().map_err(Clone::clone)?;
        let original = match &observed.phase {
            BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(finish) => {
                finish.original_observation_v1()
            }
            _ => observed.source_static_snapshot_v1(),
        };
        let Some(rows) = original else {
            return Ok(None);
        };
        let BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) = &rows.phase else {
            return Err(freeze("borrowed-static/source-phase-required"));
        };
        let index = actual.ordinal as usize;
        if identity.argument_transport.get(index) != Some(&StaticArgumentTransportV1::I64)
            || !matches!(identity.candidates.get(index), Some(candidate)
                if &candidate.site == &actual.site && matches!(candidate.value,
                    BorrowedCallActualValueV1::Scalar(original, SourceScalarKind::Integer) if original == binding))
        {
            return Ok(None);
        }
        let Some(model::ArgumentExpressionV1::Qualified(frame)) =
            identity.argument_sources.get(&actual.ordinal)
        else {
            return Ok(None);
        };
        let Some(Reference::Scalar(read)) = frame.evaluation().references().get(&0) else {
            return Ok(None);
        };
        let Some(read) = read.original_read().filter(|read|
            frame.is_i64() && read.binding() == binding && read.read() == &actual.site
                && read.has_checked_integer_join())
        else {
            return Ok(None);
        };
        let identity = super::static_source::validate_static_source_actuals_v1(
            prepared,
            rows,
            site,
            identity.source.required_i64_arguments(),
        )?;
        if identity
            .source
            .parameters()
            .get(index)
            .is_none_or(|formal| formal.binding != actual.formal)
        {
            return Err(freeze("borrowed-static/source-projection-identity"));
        }
        Ok(Some(read))
    }

    pub(in crate::mir) fn static_scalar_actual_rebound_v1(
        &self,
        call: &OwnedExprSiteV1,
        actual: &PreparedBorrowedFormalActualV1,
        binding: BindingRefV1,
    ) -> Result<bool, String> {
        let Some(Ok(source)) = &self.borrowed_formal_source else {
            return Ok(false);
        };
        let Some(original) = super::static_source::original_static_source_v1(source, call)? else {
            return Ok(false);
        };
        if original.parameters().get(actual.ordinal as usize)
            .is_none_or(|formal| formal.binding != actual.formal)
            || !matches!(original_tagged_argument_read_v1(source, original, actual.ordinal, &actual.site),
                Some((current, None)) if current == binding)
        {
            return Ok(false);
        }
        let uses = source.original_formal_uses_v1(call.owner())?;
        Ok(uses.corroborates_non_entry_source_read_v1(
            &actual.site, binding, uses.roots(), &|_| false,
        ))
    }
}

impl PreparedBorrowedFormalIngressV1 {
    /// Resolve the source origin before Home walks can demand a borrowed entry.
    pub(in crate::mir::normal_callable_semantic_package) fn select_static_input_sources_v1(&mut self) {
        let owners = self.static_input_source_owners_v1();
        *self.static_input_owners.get_mut() = (self.source_incoming.revision_v1(), owners);
    }

    fn static_input_source_owners_v1(&self) -> BTreeMap<FunctionOwnerIdV1, StaticInputParticipationV1> {
        let mut owners = BTreeMap::<_, StaticInputParticipationV1>::new();
        for owner in self.static_tagged_forward_owners_v1() {
            owners.entry(owner).or_default().tagged = true;
        }
        for owner in self.signed_static_expression_owners_v1() {
            owners.entry(owner).or_default().signed_expression = true;
        }
        owners
    }

    pub(super) fn has_signed_static_expression_input_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.static_input_owner_v1(owner).signed_expression
    }

    pub(in crate::mir::normal_callable_semantic_package) fn has_tagged_static_input_v1(
        &self,
        owner: FunctionOwnerIdV1,
        parameters: &[crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1],
    ) -> bool {
        let mut borrowed = parameters.iter().filter(|formal| formal.kind.is_ordinary_borrowed_handle());
        borrowed.clone().next().is_some()
            && borrowed.all(|formal| {
                formal.kind == CallableParameterContractKindV1::OpaqueHandle
                    && formal.demand == crate::mir::resolved_semantics::HomeDemandV1::Handle
            })
            && self.static_tagged_forward_owner_v1(owner)
            // A declared destination must own a checked conversion of the
            // entry read. The general transport supplies no such conversion.
            && self.original_formal_uses_v1(owner)
                .is_ok_and(|uses| !uses.has_declared_entry_initializer_v1())
            // The general lane can replace an older scalar entry when all
            // source uses already have a checked, read-only tagged meaning.
            && (!self.incoming.iter().any(|row| {
                row.callee == owner
                    && matches!(&row.source, super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(_))
            }) || self.legacy_static_input_has_tagged_uses_v1(owner))
            // Keep the original finite Text entry proof when it owns the
            // complete cohort. Its per-operation facts remain needed even
            // though an argument still travels in the existing tagged form.
            && !self.lend_original_input_sums_v1(parameters).is_some_and(|sums| {
                sums.iter().all(|sum| sum.finite_input())
                    && sums.iter().any(|sum| sum.alternatives().contains(
                        &super::super::borrowed_formal_source::SourceValueAlternativeV1::Text,
                    ))
            })
    }

    fn legacy_static_input_has_tagged_uses_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;

        // An original instance caller still uses its receiver-bound entry
        // contract. The source-only tagged lane cannot replace that contract.
        if self.incoming.iter().filter(|row| row.callee == owner).any(|row| {
            !matches!(&row.source, BorrowedIncomingSourceV1::Static(original)
                if original.caller().namespace()
                    == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod)
        }) {
            return false;
        }
        // An unresolved argument is only an observed read. Its original
        // destination must also support tagged reads before displacing an
        // existing whole-callee entry (for example, a signed provider).
        fn closes(
            source: &PreparedBorrowedFormalIngressV1,
            owner: FunctionOwnerIdV1,
            open: &mut BTreeSet<FunctionOwnerIdV1>,
        ) -> bool {
            use super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1 as Use;

            if !open.insert(owner) {
                return false;
            }
            let closed = source.source_definition_for(owner).is_some_and(|definition| {
                definition.uses.iter().all(|row| match &row.kind {
                    Use::Copy { .. }
                    | Use::DynamicComparisonOperand { .. }
                    | Use::CompareOperand { .. }
                    | Use::IntegerReturn { .. } => true,
                    Use::UnresolvedArgument { call, ordinal } => {
                        super::static_source::original_static_source_v1(source, call)
                            .ok()
                            .flatten()
                            .is_some_and(|original| {
                                original_tagged_argument_read_v1(
                                    source, original, *ordinal, row.site.site(),
                                ) == Some((row.binding, Some(row.formal)))
                                    && closes(source, original.callee_owner(), open)
                            })
                    }
                    _ => false,
                })
            });
            open.remove(&owner);
            closed
        }
        closes(self, owner, &mut BTreeSet::new())
    }

    /// A tagged argument requires a borrowed entry at both ends. Reuse the
    /// participation query until the original inventory is changed.
    fn static_tagged_forward_owner_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.static_input_owner_v1(owner).tagged
    }

    fn static_input_owner_v1(&self, owner: FunctionOwnerIdV1) -> StaticInputParticipationV1 {
        if !self.corroborated_original_v1() {
            return StaticInputParticipationV1::default();
        }
        let revision = self.source_incoming.revision_v1();
        let mut participation = self.static_input_owners.borrow_mut();
        if participation.0 == 0 {
            *participation = (revision, self.static_input_source_owners_v1());
        }
        if participation.0 != revision {
            return StaticInputParticipationV1::default();
        }
        participation.1.get(&owner).copied().unwrap_or_default()
    }

    fn static_tagged_forward_owners_v1(&self) -> BTreeSet<FunctionOwnerIdV1> {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;

        let incoming_owners = self
            .source_incoming
            .source_rows_v1()
            .map(|row| row.callee)
            .collect::<BTreeSet<_>>();
        let selected_calls = self
            .incoming
            .iter()
            .map(|row| &row.call)
            .collect::<BTreeSet<_>>();
        self.source_incoming
            .source_rows_v1()
            .filter_map(|row| {
                let BorrowedIncomingSourceV1::Static(original) = &row.source else {
                    return None;
                };
                // Retain source participation independently of an older
                // signed entry when the same callee has checked tagged uses.
                if !incoming_owners.contains(&row.call.owner())
                    || (selected_calls.contains(&row.call)
                        && !self.legacy_static_input_has_tagged_uses_v1(row.callee))
                {
                    return None;
                }
                original
                    .parameters()
                    .iter()
                    .zip(original.argument_sites())
                    .any(|(formal, site)| {
                        original_tagged_argument_read_v1(
                                self,
                                original,
                                formal.ordinal,
                                site,
                            )
                            .is_some()
                    })
                    .then_some([row.callee, row.call.owner()])
            })
            .flatten()
            .collect()
    }
}

/// Adapt the retained source-use fact, without granting a checked input domain.
/// Revalidation uses the saved SourceStatic snapshot, not the live finished phase.
pub(super) fn original_static_forwarded_source_actual_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    snapshot: &PreparedBorrowedCallActualsV1,
    original: &Rc<StaticIncomingSourceV1>,
    ordinal: u32,
) -> Result<PreparedBorrowedFormalActualV1, String> {
    use super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1;
    let reason = "borrowed-static/source-identity";
    let reject = || freeze(reason);
    let actual = checked_original_static_forward_v1(prepared, snapshot, original, ordinal, reason)?;
    let BorrowedFormalActualSourceV1::Forwarded { binding, formal } = actual.source else {
        return Err(reject());
    };
    let draft = prepared
        .source_definition_for(original.call_site().owner())
        .ok_or_else(reject)?;
    let mut uses = draft.uses.iter().filter(|row| {
        matches!(&row.kind,
            BorrowedFormalUseDraftKindV1::UnresolvedArgument { call, ordinal: observed }
                if call == original.call_site() && *observed == ordinal)
    });
    let use_row = uses.next().ok_or_else(reject)?;
    if uses.next().is_some()
        || use_row.site.owner() != original.call_site().owner()
        || use_row.site.site() != &actual.site
        || use_row.binding != binding
        || use_row.formal != formal
    {
        return Err(reject());
    }
    Ok(actual)
}

/// Match the original forwarded argument before a consumer applies its own use
/// or entry obligation. Neither the callee ordinal nor the caller root is inferred.
pub(super) fn checked_original_static_forward_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    snapshot: &PreparedBorrowedCallActualsV1,
    original: &Rc<StaticIncomingSourceV1>,
    ordinal: u32,
    reason: &str,
) -> Result<PreparedBorrowedFormalActualV1, String> {
    let reject = || freeze(reason);
    let BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) = &snapshot.phase else {
        return Err(reject());
    };
    let (formal, candidate) = static_source::original_static_borrowed_argument_v1(
        original, identity, snapshot, ordinal,
    )
    .ok_or_else(reject)?;
    let fact = prepared
        .static_arguments
        .get(&(original.call_site().clone(), ordinal))
        .ok_or_else(reject)?;
    let BorrowedCallActualValueV1::SelfRooted { binding, root } = candidate.value else {
        return Err(reject());
    };
    let caller = original.call_site().owner();
    if !Rc::ptr_eq(fact.retained_call_source(), original)
        || !formal.kind.is_ordinary_borrowed_handle()
        || fact.call() != original.call_site()
        || fact.ordinal() != ordinal
        || fact.use_site().owner() != caller
        || fact.use_site().site() != &candidate.site
        || fact.binding() != binding
        || fact.formal() != root
        || fact.target_formal() != formal.binding
        || binding.owner() != caller
        || root.owner() != caller
        || prepared
            .source_definition_for(caller)
            .and_then(|draft| draft.origins.get(&binding))
            != Some(&root)
        || !snapshot.opaque_actuals.is_empty()
    {
        return Err(reject());
    }
    Ok(super::static_input_validation::static_argument_actual_v1(
        formal.binding,
        candidate,
        BorrowedFormalActualSourceV1::Forwarded {
            binding,
            formal: root,
        },
    ))
}
