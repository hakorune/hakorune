//! Complete selected Static incoming identity before executable actuals.

use super::*;
use crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1;
use std::rc::Rc;

impl PreparedBorrowedFormalIngressV1 {
    /// A borrowed Return extends only a complete finite source cohort.
    /// Existing scalar and tagged input protocols keep their original uses.
    pub(in crate::mir::normal_callable_semantic_package) fn can_extend_static_return_v1(
        &self,
        original: &StaticIncomingSourceV1,
    ) -> bool {
        let owner = original.callee_owner();
        let parameters = original.parameters();
        parameters.iter().any(|formal| formal.kind == CallableParameterContractKindV1::OpaqueHandle)
            && !self.has_tagged_static_input_v1(owner, parameters)
            && !self.is_scalar_only_static_input_v1(owner)
            && original.required_i64_arguments().iter()
                .chain(original.source_result().required_i64_arguments().unwrap_or_default())
                .all(|ordinal| {
                    parameters.get(*ordinal as usize).is_some_and(|formal| formal.kind.is_i64_actual_v1())
                })
            && self.lend_original_input_sums_v1(parameters).is_some_and(|sums| {
                sums.iter().all(|sum| sum.finite_input())
            })
    }

    /// A source forwarding purpose into the existing finite Text input family.
    /// The caller keeps its own SUM; this lends no Text view or executable input.
    pub(in crate::mir::normal_callable_semantic_package) fn original_finite_forward_input_request_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> bool {
        // Use the same original formal-use shape at observation, entry and
        // finishing. Existing Mul/compare protocols keep their own authority.
        if !self.source_only_definitions.get(&owner).is_some_and(forward_only_static_input_v1) { return false; }
        self.static_arguments.values().filter(|fact| fact.call().owner() == owner).any(|fact| {
            let Some(sums) = self.lend_original_input_sums_v1(fact.call_source().parameters()) else { return false };
            sums.iter().all(|sum| sum.finite_input()) && sums.iter().any(|sum|
                sum.alternatives().contains(&SourceValueAlternativeV1::Text))
        })
    }

    /// Original scalar protocol membership, before any actual or Completion proof.
    /// Share this selection with entry staging so a newer input family cannot
    /// take an existing scalar owner's source uses into a different protocol.
    pub(in crate::mir::normal_callable_semantic_package) fn is_scalar_only_static_input_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> bool {
        self.source_only_definitions.get(&owner).is_some_and(|draft| {
            let mul = draft.uses.iter().any(|row| matches!(row.kind,
                BorrowedFormalUseDraftKindV1::MulOperand { .. }));
            // Keep existing Mul/compare owners. Only the forward-only protocol
            // chooses its family from the original destination input domain.
            mul || (forward_only_static_input_v1(draft)
                && !self.original_finite_forward_input_request_v1(owner))
                || self.is_compare_only_static_input_v1(owner)
        })
    }

    /// Keep the original Return observation whenever it forwards a borrowed
    /// input, and keep the Return of a caller that uses that forwarding entry.
    /// Both will borrow the existing ordered packet proof after completion.
    pub(in crate::mir::normal_callable_semantic_package) fn requires_static_forwarding_return_walk_v1(
        &self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
        plan: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    ) -> bool {
        let Some(root) = plan.nodes().first() else { return false; };
        let site = OwnedExprSiteV1::new(input.owner(), root.site().clone());
        let Ok(Some(original)) = super::borrowed_formal_actuals::original_static_source_v1(self, &site)
            else { return false; };
        if !original.is_return_root_v1(plan) {
            return false;
        }
        if forwards_original_formal_v1(input.function(), original, contracts) {
            return true;
        }
        batch.with_lowering_input(original.target_batch_slot(), |target| {
            let callee = target.function();
            callee.owner() == original.callee_owner() && self.source_incoming.source_rows_v1().any(|row| {
                use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;
                use crate::mir::resolved_semantics::{ResolvedExitOriginV1, SourcePathV1, SourcePathSegmentV1};

                if row.call.owner() != callee.owner() {
                    return false;
                }
                let BorrowedIncomingSourceV1::Static(outgoing) = &row.source else { return false; };
                let site = row.call.site();
                let Some(statement) = callee.source_site_inventory().containing_statement(site) else { return false; };
                SourcePathV1::from_node(statement.node()).child(SourcePathSegmentV1::Value).expr() == *site
                    && callee.resolved_exit(&statement.clone().into())
                        .is_some_and(|exit| exit.origin() == ResolvedExitOriginV1::ExplicitReturn)
                    && forwards_original_formal_v1(callee, outgoing, contracts)
            })
        }).unwrap_or(false)
    }

    /// Numeric incoming transport is independently proved. Equality itself
    /// grants no signed view to downstream uses on either branch.
    pub(in crate::mir::normal_callable_semantic_package) fn static_compare_argument_i64_v1(&self, formal: BindingRefV1) -> bool {
        self.checked_static_input(formal)
            || self.lend_source_value_sum_v1(formal).is_some_and(|sum| sum.signed_only())
    }

    /// Candidate source family only; executable entry still needs the whole
    /// original input cohort, signature, result and Completion.
    pub(in crate::mir::normal_callable_semantic_package) fn is_compare_only_static_input_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> bool {
        use BorrowedFormalUseDraftKindV1 as Use;
        self.source_only_definitions.get(&owner).is_some_and(|draft| {
            draft.uses.iter().any(|row| matches!(row.kind,
                Use::CompareOperand { .. } | Use::DynamicComparisonOperand { .. }))
                && draft.uses.iter().all(|row| {
                    matches!(row.kind, Use::Copy { .. } | Use::CompareOperand { .. }
                        | Use::DynamicComparisonOperand { .. })
                        && draft.origins.get(&row.binding) == Some(&row.formal)
                        && self.static_compare_argument_i64_v1(row.formal)
                })
        })
    }
    /// The selected-caller inventory's whole-callee projection retains vetoes.
    /// This receipt is source-only: no actual, carrier or call coordinate.
    pub(in crate::mir::normal_callable_semantic_package) fn static_incoming_cohort_v1(
        &self,
        selected: &Rc<StaticIncomingSourceV1>,
    ) -> Result<Box<[Rc<StaticIncomingSourceV1>]>, String> {
        let owners = BTreeSet::from([selected.callee_owner()]);
        // Original scan participation selects the protocol before projection.
        // LegacyOnly and SourceOnly are distinct scopes, not weaker/stronger
        // views; neither a refusal nor missing evidence may switch them.
        let rows = if self.source_incoming.registered_owners_v1().contains(&selected.callee_owner()) {
            self.source_incoming.project(&owners)
        } else {
            self.source_incoming.project_source_v1(&owners)
        }.map_err(|error| format!("{}: {error:?}", freeze("static-cohort/incoming-veto")))?;
        let mut sites = BTreeSet::new();
        let mut includes_selected = false;
        let mut original = Vec::with_capacity(rows.len());
        for row in rows {
            let BorrowedIncomingSourceV1::Static(source) = row.source else {
                return Err(freeze("static-cohort/nonstatic-incoming"));
            };
            if row.callee != selected.callee_owner()
                || source.callee_owner() != row.callee
                || source.call_site() != &row.call
                || source.target() != selected.target()
                || source.target_batch_slot() != selected.target_batch_slot()
                || source.argument_sites().len() != selected.target().arity() as usize
                || !sites.insert(row.call)
            {
                return Err(freeze("static-cohort/original-drift"));
            }
            includes_selected |= Rc::ptr_eq(&source, selected);
            original.push(source);
        }
        if !includes_selected {
            return Err(freeze("static-cohort/selected-missing"));
        }
        Ok(original.into_boxed_slice())
    }
}

impl PreparedBorrowedFormalIngressV1 {
    /// Dispatch can query membership without exposing the private source row.
    pub(in crate::mir::normal_callable_semantic_package) fn has_scalar_qualified_source_call_v1(
        &self,
        call: &OwnedExprSiteV1,
    ) -> Result<bool, String> {
        self.scalar_qualified_source_call_v1(call)
            .map(|row| row.is_some())
    }

    /// Select source argument observation for a Qualified sibling of the
    /// existing source-only scalar owner. This does not select entry or a
    /// physical packet; the whole input cohort still has to finish.
    pub(in crate::mir::normal_callable_semantic_package) fn scalar_qualified_source_call_v1(
        &self,
        call: &OwnedExprSiteV1,
    ) -> Result<Option<&BorrowedIncomingCallDraftV1>, String> {
        let mut originals = self
            .source_incoming
            .exact_rows()
            .filter(|row| &row.call == call);
        let Some(row) = originals.next() else {
            return Ok(None);
        };
        if originals.next().is_some() {
            return Err(freeze("static-scalar/source-call-duplicate"));
        }
        let BorrowedIncomingSourceV1::Static(original) = &row.source else {
            return Ok(None);
        };
        let compare_only = self.is_compare_only_static_input_v1(row.callee);
        if original.qualified_scalar_result_v1().is_none()
            || self.definitions.contains_key(&row.callee)
            || self.target_static.contains_key(&row.callee)
            || (!compare_only && !self
                .source_only_definitions
                .get(&row.callee)
                .is_some_and(|draft| {
                    draft.uses.iter().any(|use_| {
                        matches!(use_.kind, BorrowedFormalUseDraftKindV1::MulOperand { .. })
                    })
                }))
            || original.parameters().len() != 1
            || !original.parameters()[0].kind.is_ordinary_borrowed_handle()
            || (original.required_i64_arguments() != [0]
                && !(compare_only && original.required_i64_arguments().is_empty()))
        {
            return Ok(None);
        }
        let cohort = self.static_incoming_cohort_v1(original)?;
        if !cohort
            .iter()
            .any(|member| member.is_current_owner_i64_source_v1())
            && !compare_only
        {
            return Ok(None);
        }
        Ok(Some(row))
    }
}

fn forwards_original_formal_v1(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    original: &StaticIncomingSourceV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> bool {
    use crate::mir::resolved_semantics::ResolvedLexicalRefV1;

    if original.call_site().owner() != function.owner() {
        return false;
    }
    let Ok(contract) = contracts.unique_for_owner(function.owner(), || (), || ()) else {
        return false;
    };
    let Some(flow) = function.expression_source().value_flow() else { return false; };
    original.argument_sites().iter().zip(original.parameters()).any(|(site, formal)| {
        if !formal.kind.is_ordinary_borrowed_handle() {
            return false;
        }
        let Some(ResolvedLexicalRefV1::Local(binding)) = function.variable_ref(site) else { return false; };
        flow.read(site, binding)
            .and_then(|value| flow.alias_entry_origin(value, |site| function.variable_ref(site)))
            .is_some_and(|root| contract.parameters.iter().any(|parameter| {
                parameter.binding == root && parameter.kind.is_ordinary_borrowed_handle()
            }))
    })
}

/// The existing forward-only source family, shared before protocol selection.
fn forward_only_static_input_v1(draft: &BorrowedFormalUsesDraftV1) -> bool {
    draft.uses.iter().filter(|row| matches!(row.kind,
        BorrowedFormalUseDraftKindV1::UnresolvedArgument { ordinal: 0, .. })).count() == 1
        && draft.uses.iter().all(|row| matches!(row.kind,
            BorrowedFormalUseDraftKindV1::Copy { .. }
                | BorrowedFormalUseDraftKindV1::UnresolvedArgument { ordinal: 0, .. }))
}
