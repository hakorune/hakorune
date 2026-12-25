//! Original input selection and closed domain queries.
use super::static_input_finish::{StaticInputEvidenceV1, StaticInputFinishV1};
use super::*;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use std::collections::BTreeSet;
use std::rc::Rc;

impl PreparedBorrowedFormalIngressV1 {
    /// The declaration owes an entrance because its result borrows a formal.
    /// The owner selection and the finite entry structure read this answer.
    pub(in crate::mir::normal_callable_semantic_package) fn declares_borrowed_return_entry_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.original_formal_uses_v1(owner).is_ok_and(|uses| uses.plans_borrowed_return_v1())
    }

    pub(super) fn uses_checked_forward_inputs_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.checked_forward_input_counts.contains_key(&owner)
    }

    /// An entry without an earlier local draft reads its original ordered
    /// inputs when finite formals have expression uses. Entry staging and the
    /// input cohort share this answer, so no call position picks its own road.
    pub(in crate::mir::normal_callable_semantic_package) fn selects_original_expression_input_v1(
        &self,
        owner: FunctionOwnerIdV1,
        is_static: bool,
        sums: &[Rc<super::super::borrowed_formal_source::SourceValueSumV1>],
    ) -> bool {
        !self.definitions.contains_key(&owner)
            && !self.target_static.contains_key(&owner)
            && !(is_static && self.is_scalar_only_static_input_v1(owner))
            && !sums.is_empty()
            && sums.iter().all(|sum| sum.finite_input())
            && (self.original_finite_forward_input_request_v1(owner)
                || self.original_formal_uses_v1(owner)
                    .is_ok_and(|uses| uses.scalar_expression_use_requested_v1()))
    }

    pub(super) fn static_input_rows_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Box<[super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1]>, String> {
        let owners = BTreeSet::from([owner]);
        if let Some(expected) = self.checked_forward_input_counts.get(&owner) {
            let rows = self.source_incoming.project(&owners)
                .map_err(|issue| format!("{}: {issue:?}", freeze("static-cohort/incoming-veto")))?;
            if rows.len() != *expected {
                return Err(freeze("static-one/whole-cohort"));
            }
            return Ok(rows);
        }
        self.source_incoming.project_entry_v1(&owners)
            .map_err(|issue| format!("{}: {issue:?}", freeze("static-input/source-cohort-veto")))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn static_input_source_evidence_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        contract: &OwnedCallableParameterContractDeclarationV1,
        note_missing_read: &mut impl FnMut(BindingRefV1, &SourceExprSiteV1),
    ) -> Result<Option<(Option<Rc<super::borrowed_formal_uses::OriginalFormalUseSourceV1>>,
        Box<[super::super::borrowed_formal_entry::BorrowedFormalDomainV1]>)>, String> {
        // Transport-owned formals already keep their original use proof in the entry
        // structure. The input row only loans that structure's ordered actuals.
        if source.uses_checked_forward_inputs_v1(contract.owner) {
            return Ok(Some((None, Box::new([]))));
        }
        // Exact i64 formals do not use a borrowed entry. Other formals
        // owe coverage of the original reads before we close their domains.
        let uses = if contract.parameters.iter().all(|formal| formal.kind.is_i64_actual_v1()) {
            Some(None)
        } else {
            self.checked_input_use_noting_missing_read_v1(contract, note_missing_read)?.map(Some)
        };
        Ok(uses.zip(self.static_input_domains_v1(source, contract)))
    }

    fn observed_static_result_v1(
        &self,
        original: &Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
    ) -> Option<crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1> {
        use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1;

        let site = original.call_site();
        self.local_call_for_owner(site.owner(), site.site())
            .filter(|call| {
                call.arguments().len() == original.argument_sites().len()
                    && matches!(call.result_source(), Some(LocalCallResultSourceV1::Ordinary(loan))
                        if loan.static_source().is_some_and(|source| Rc::ptr_eq(source, original)))
            })
            .map(|call| call.result())
    }

    fn observes_borrowed_static_return_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        original: &Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
    ) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1;
        let site = original.call_site();
        source.can_extend_static_return_v1(original)
            && self.observed_static_result_v1(original) == Some(LocalCallResultClassV1::I64)
            && self.local_call_for_owner(site.owner(), site.site())
                .and_then(|call| self.borrow_return_expression_evaluation_v1(site.owner(), call.statement()).ok().flatten())
                .is_some_and(|evaluation| original.is_scalar_return_source_v1(evaluation.source()))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
    fn has_borrowed_static_return_inputs_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        source.source_incoming.source_rows_v1().any(|row| {
            row.callee == owner && matches!(&row.source,
                super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original)
                    if self.observes_borrowed_static_return_v1(source, original))
        })
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn allows_general_tagged_static_input_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        // A downstream forwarding read cannot establish this entry's input
        // protocol. Every issued entry row must have its source snapshot.
        let mut callers = source.source_incoming.entry_rows_v1()
            .filter(|row| row.callee == owner).peekable();
        !source.uses_checked_forward_inputs_v1(owner)
            && callers.peek().is_some()
            && callers.all(|row| {
                self.borrowed_formal_actuals
                    .get(&row.call)
                    .and_then(|row| row.as_ref().ok())
                    .and_then(PreparedBorrowedCallActualsV1::source_static_snapshot_v1)
                    .is_some()
            })
    }

    /// The same source rows can prepare an opaque entry when they retain a
    /// completed carrier borrow. Every live caller and ordinal still owes
    /// the normal entry-use and call-actual corroboration.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn uses_carrier_static_inputs_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;

        let mut has_carrier = false;
        let complete = source.source_incoming.entry_rows_v1()
            .filter(|row| row.callee == owner)
            .all(|row| {
                let BorrowedIncomingSourceV1::Static(original) = &row.source else {
                    return false;
                };
                let Some(Ok(snapshot)) = self.borrowed_formal_actuals.get(&row.call) else {
                    return false;
                };
                let Some(snapshot) = snapshot.source_static_snapshot_v1() else {
                    return false;
                };
                let BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) = &snapshot.phase else {
                    return false;
                };
                if !Rc::ptr_eq(original, &identity.source)
                    || identity.argument_transport.len() != original.parameters().len()
                {
                    return false;
                }
                original.parameters().iter().enumerate().all(|(index, formal)| {
                    if formal.kind.is_i64_actual_v1() {
                        return true;
                    }
                    if formal.kind != CallableParameterContractKindV1::OpaqueHandle {
                        return false;
                    }
                    let requires_i64 = original.required_i64_arguments().contains(&formal.ordinal);
                    if identity.argument_transport[index] == StaticArgumentTransportV1::BorrowedCarrier {
                        if requires_i64 && !source.requires_carrier_integer_check_v1(formal.binding) {
                            return false;
                        }
                        let qualified = matches!(
                            identity.argument_sources.get(&formal.ordinal),
                            Some(super::ArgumentExpressionV1::Qualified(frame)) if frame.is_borrowed_carrier_v1()
                        );
                        has_carrier |= qualified;
                        return qualified;
                    }
                    if requires_i64 {
                        return identity.argument_transport[index] == StaticArgumentTransportV1::I64;
                    }
                    identity.candidates.get(index).is_some_and(|candidate| matches!(
                        candidate.value,
                        BorrowedCallActualValueV1::Integer(_) | BorrowedCallActualValueV1::Null
                            | BorrowedCallActualValueV1::Bool(_) | BorrowedCallActualValueV1::Scalar(_, _)
                    )) || matches!(
                        identity.argument_sources.get(&formal.ordinal),
                        Some(super::ArgumentExpressionV1::Qualified(frame))
                            if frame.static_transport_v1()
                                == Some(crate::mir::resolved_semantics::home_new_prefix::CheckedStaticArgumentTransportV1::Text)
                                && frame.matches_argument_site_v1(
                                    &row.call, formal.ordinal, &original.argument_sites()[index])
                    )
                })
            });
        complete && has_carrier
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_checked_carrier_integer_entry_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        formal: BindingRefV1,
    ) -> bool {
        source.requires_carrier_integer_check_v1(formal)
            && self.uses_carrier_static_inputs_v1(source, formal.owner())
    }

    pub(super) fn uses_tagged_static_inputs_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> bool {
        self.uses_carrier_static_inputs_v1(source, contract.owner)
            || source.has_tagged_static_input_v1(contract.owner, &contract.parameters)
                && self.allows_general_tagged_static_input_v1(source, contract.owner)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn is_static_expression_input_owner_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        let signed_expression = source.has_signed_static_expression_input_v1(owner);
        source.source_incoming.entry_rows_v1().filter(|row| row.callee == owner).any(|row| {
            let source_input = match &row.source {
                super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) => {
                    let text_source = original.parameters().iter().any(|formal| {
                        formal.kind.is_exact_text_v1() || matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle)
                            && source
                                .source_value_sum_v1(formal.binding)
                                .is_some_and(|sum| {
                                    sum.alternatives().contains(
                                        &super::super::borrowed_formal_source::SourceValueAlternativeV1::Text,
                                    )
                                })
                    });
                    let exact_input_text = original.is_i64_input_text_v1()
                        || original.has_exact_i64_inputs_v1()
                            && self.observed_static_result_v1(original).is_some_and(|result| {
                                use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1;
                                result == LocalCallResultClassV1::Text || result.is_carrier()
                            });
                    // A call with no input and an I64 result also closes here once its
                    // original row exists; no separate zero-input protocol remains.
                    source.declares_borrowed_return_entry_v1(owner)
                        || source.has_tagged_static_input_v1(owner, original.parameters())
                        || self.uses_carrier_static_inputs_v1(source, owner)
                        || source.lend_original_input_sums_v1(original.parameters())
                            .is_some_and(|sums| source.selects_original_expression_input_v1(owner, true, &sums))
                        || text_source || signed_expression || exact_input_text
                        || self.observes_borrowed_static_return_v1(source, original)
                        || original.is_zeroarg_i64_v1()
                        || original.parameters().iter().any(|formal| formal.takes_declared_object_v1())
                }
                _ => false,
            };
            let snapshot = self.borrowed_formal_actuals.get(&row.call).is_some_and(|rows|
                rows.as_ref().is_ok_and(|rows| rows.source_static_snapshot_v1().is_some()));
            if crate::config::env::builder_debug_enabled() {
                let local_call = self.local_call_for_owner(row.call.owner(), row.call.site()).is_some();
                eprintln!("[static-input/owner] owner={owner:?} call={:?} source-input={source_input} snapshot={snapshot} local-call={local_call}", row.call);
            }
            source_input && snapshot
        })
    }

    pub(super) fn static_input_domains_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> Option<Box<[super::super::borrowed_formal_entry::BorrowedFormalDomainV1]>> {
        if self.uses_tagged_static_inputs_v1(source, contract) {
            return Some(self.tagged_static_input_domains_v1(source, contract));
        }
        contract
            .parameters
            .iter()
            .filter(|formal| formal.kind.is_ordinary_borrowed_handle() || formal.kind.is_exact_text_v1())
            .map(|formal| {
                source
                    .lend_source_value_sum_v1(formal.binding)
                    .filter(|sum| !sum.alternatives().is_empty() && (!formal.takes_declared_object_v1()
                        || matches!(&formal.kind, CallableParameterContractKindV1::DeclaredObject(expected)
                            if sum.nullable_object_class_v1() == Some((expected.as_ref(), false)))))
                    .map(|sum| {
                        super::super::borrowed_formal_entry::BorrowedFormalDomainV1::from_source_v1(
                            formal.ordinal,
                            formal.binding,
                            sum,
                        )
                    })
            })
            .collect::<Option<Vec<_>>>()
            .map(Vec::into_boxed_slice)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn tagged_static_input_domains_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> Box<[super::super::borrowed_formal_entry::BorrowedFormalDomainV1]> {
        use super::super::{borrowed_formal_entry::BorrowedFormalDomainV1 as Domain,
            borrowed_formal_uses::BorrowedIncomingSourceV1};

        use crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1;
        let carrier = self.uses_carrier_static_inputs_v1(source, contract.owner);
        // The callee's own Return plan states which entry reads it consumes as
        // a scalar result.
        let results: Vec<_> = self.terminal_relations_for_owner(contract.owner).iter()
            .filter_map(|relation| match relation {
                TerminalRelationV1::Scalar(row) => row.entry_read().map(|read| read.requirement().formal()),
                _ => None,
            }).collect();
        contract.parameters.iter().filter_map(|formal| {
            if carrier && source.requires_carrier_integer_check_v1(formal.binding) {
                return Some(Domain::from_checked_carrier_entry_v1(formal.ordinal, formal.binding));
            }
            // Any tagged entry keeps the view of an ordinal that every caller
            // reaches with the kind its own uses consume, so the read and its
            // view share a root. No caller, or an opaque carrier on one,
            // proves nothing.
            let sum = source.lend_source_value_sum_v1(formal.binding).filter(|sum| sum.text_only()
                || sum.signed_only() && results.contains(&(formal.ordinal, formal.binding)))?;
            let mut callers = source.source_incoming.entry_rows_v1()
                .filter(|row| row.callee == contract.owner).peekable();
            let proven = callers.peek().is_some() && callers.all(|row| {
                let BorrowedIncomingSourceV1::Static(original) = &row.source else {
                    return false;
                };
                self.borrowed_formal_actuals.get(&row.call)
                    .and_then(|snapshot| snapshot.as_ref().ok())
                    .and_then(PreparedBorrowedCallActualsV1::source_static_snapshot_v1)
                    .is_some_and(|snapshot| match &snapshot.phase {
                        BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) =>
                            Rc::ptr_eq(original, &identity.source)
                                && identity.argument_transport.get(formal.ordinal as usize)
                                    .is_some_and(|transport| *transport != StaticArgumentTransportV1::BorrowedCarrier),
                        _ => false,
                    })
            });
            proven.then(|| Domain::from_source_v1(formal.ordinal, formal.binding, sum))
        }).collect()
    }

    /// A final entry borrows completed domains; passive staging has none. Any
    /// completed sibling demands the entire original cohort before this loan.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn checked_static_input_domains_for_owner_v1(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    ) -> Result<Box<[super::super::borrowed_formal_entry::BorrowedFormalDomainV1]>, String> {
        let Some(Ok(source)) = self.borrowed_formal_source.as_ref() else {
            return Ok(Box::new([]));
        };
        for call in source
            .source_incoming
            .entry_rows_v1()
            .filter(|call| call.callee == owner)
        {
            if !self
                .borrowed_formal_actuals
                .get(&call.call)
                .is_some_and(|row| {
                    row.as_ref().is_ok_and(|row| {
                        matches!(
                            &row.phase,
                            BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(
                                StaticInputFinishV1 {
                                    evidence: StaticInputEvidenceV1::Qualified { .. },
                                    ..
                                }
                            )
                        )
                    })
                })
            {
                continue;
            }
            let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) =
                &call.source
            else {
                return Err(freeze("static-input/domain-source"));
            };
            let completed = self
                .checked_completed_static_expression_input_v1(original)?
                .ok_or_else(|| freeze("static-input/domain-unfinished"))?;
            let BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(proof) = &completed.phase
            else {
                unreachable!()
            };
            let StaticInputEvidenceV1::Qualified { domains, .. } = &proof.evidence else {
                unreachable!()
            };
            return Ok(domains.clone());
        }
        Ok(Box::new([]))
    }
}

#[cfg(test)]
#[path = "ordinary_new_borrowed_call_position_tests.rs"]
mod call_position_tests;
