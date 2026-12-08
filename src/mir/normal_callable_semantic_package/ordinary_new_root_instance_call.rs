//! Root lexical instance-call crosswalk for the bounded ordinary-New cohort.
//!
//! The resolver owns the MethodCall and initializer facts. This module only
//! joins those facts with an already selected instance declaration and its
//! result/signature products. It never resolves a name from MIR or C input.

use crate::mir::normal_callable_semantic_package::direct_call_loan::lifecycle::nullable_exits_hold;
use super::OrdinaryNewClaimLedgerV1;
use crate::mir::builder::SelectedNormalCallableKeyV1;
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1;
use crate::mir::normal_callable_semantic_package::physical_signature::{
    PhysicalCallableLaneRoleV1, VerifiedCallablePhysicalSignatureCohortV1,
};
use crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractCohortV1;
use crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1;
use crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, ResolvedAssignmentTargetV1,
    ResolvedLexicalRefV1, ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1,
};
use hakorune_mir_defs::{
    CanonicalObjectIdV1, CanonicalSameModuleCallableKeyV1, SameModuleCallableNamespaceV1,
};

#[derive(Debug)]
pub(crate) struct RootInstanceCallDispositionRowV1 {
    call_site: OwnedExprSiteV1,
    receiver_site: SourceExprSiteV1,
    receiver_binding: BindingRefV1,
    receiver_origin: BindingRefV1,
    receiver_initializer: OwnedExprSiteV1,
    receiver_object: CanonicalObjectIdV1,
    target: CanonicalSameModuleCallableKeyV1,
    target_batch_slot: u32,
    argument_sites: Box<[SourceExprSiteV1]>,
    /// Integer-literal actuals, one per argument site, each landing in an
    /// `OrdinaryScalar` lane of the callee's physical signature.
    argument_literals: Box<[i64]>,
    result: crate::mir::instruction::InvokeCallResultKind,
}

impl RootInstanceCallDispositionRowV1 {

    pub(crate) fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.receiver_site
    }

    pub(crate) const fn receiver_binding(&self) -> BindingRefV1 {
        self.receiver_binding
    }

    pub(crate) const fn receiver_origin(&self) -> BindingRefV1 {
        self.receiver_origin
    }

    pub(crate) fn receiver_initializer(&self) -> &OwnedExprSiteV1 {
        &self.receiver_initializer
    }

    pub(crate) const fn receiver_object(&self) -> CanonicalObjectIdV1 {
        self.receiver_object
    }

    pub(crate) fn target(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.target
    }

    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        &self.argument_sites
    }

    pub(crate) fn argument_literals(&self) -> &[i64] {
        &self.argument_literals
    }

    /// The callee's source-issued result class, sealed at issue time from
    /// the callee's own terminal relation. `I64` remains the default for
    /// every scalar-admitted row; a Map-source callee yields `Map`.
    pub(crate) const fn result(&self) -> crate::mir::instruction::InvokeCallResultKind {
        self.result
    }
}

pub(super) type RootInstanceCallDispositionSlotV1 =
    crate::mir::normal_callable_semantic_package::disposition_slot::DispositionSlotV1<
        RootInstanceCallDispositionRowV1,
    >;

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn issue_root_instance_call_dispositions(
        &mut self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        selected: &VerifiedSelectedCallableBatchMapV1,
        batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
        results: &VerifiedCallableResultContractCohortV1,
        signatures: &VerifiedCallablePhysicalSignatureCohortV1,
    ) -> Result<(), String> {
        let owner = input.owner();
        for relation in self.terminal_relation.values() {
            let TerminalRelationV1::Call(terminal) = relation else {
                continue;
            };
            if terminal.owner() != owner {
                return Err(freeze("root-instance-call-owner"));
            }
            let Some((site, call)) = input
                .function()
                .method_calls()
                .find(|(site, _)| *site == terminal.call_site())
            else {
                continue;
            };
            if call.receiver() == ResolvedMethodCallReceiverSourceV1::CurrentOwner {
                // Resolve classified this as a static call. Its source site
                // belongs to the shared static publication ingress.
                continue;
            }
            if self
                .borrowed_terminal_arguments_v1(owner, terminal.return_site())?
                .is_some()
            {
                // Same source/actual/result owner; lexical issuance later corroborates
                // and arms its sole affine row. Do not issue a second root row.
                continue;
            }
            let static_site =
                crate::mir::resolved_semantics::OwnedExprSiteV1::new(owner, site.clone());
            if self
                .selected_static_local_source_v1(&static_site)?
                .is_some()
            {
                // The checked Static packet owns this exact terminal. A
                // source-only observation never selects this exclusion.
                continue;
            }
            self.root_instance_call_expected.borrow_mut().insert(owner);
            // The sole consumer (`prepare_root_home_exit`) can take this row only
            // when every terminal home reaches `end_available`: an Ordinary row
            // needs `PlainI64NoHook` destruction plus an emission-eligible claim
            // (construction plan and home prefix both present). A home whose
            // sealed claim can never release makes a `Ready` row un-takeable by
            // construction — withhold it; the `Plain`-exit +
            // `root_instance_call_expected` path already covers the call.
            let Some(completion) = self.completion_for_owner(owner) else {
                return Err(freeze("root-instance-call-completion"));
            };
            let Some(flow) = completion.cleanup().root_flow() else {
                return Err(freeze("root-instance-call-homes"));
            };
            // The exit this Call terminal belongs to carries the homes the
            // emitted row must be able to release — never a sibling exit's.
            let Some(Ok(exit_row)) = flow.exit_row(terminal.return_site()) else {
                return Err(freeze("root-instance-call-homes"));
            };
            let homes = exit_row.homes();
            {
                let claims = self.claims.borrow();
                let unreleasable = homes.iter().any(|binding| {
                    claims
                        .values()
                        .find(|claim| claim.destination == binding.binding())
                        .is_some_and(|claim| {
                            // Parity with `LocalCommitV1::end_available`: a
                            // Plain home releases directly; an owned-field
                            // home releases through its sealed children
                            // inventory — `Some` never degrades to plain.
                            let releasable = claim.core().destruction()
                                .supports_complete_execution(claim.core().children().is_some());
                            !releasable
                                || claim.core().construction().is_err()
                                || claim.home_prefix().is_err()
                        })
                });
                if unreleasable {
                    continue;
                }
            }
            let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
                call.receiver()
            else {
                return Err(freeze("root-instance-call-receiver"));
            };
            if binding.owner() != owner {
                return Err(freeze("root-instance-call-binding-owner"));
            }
            // A moved Home keeps its original acquisition while its receiver
            // is the current binding.  Use the exit's checked Home rather than
            // interpreting the move initializer as a second allocation.
            let origin = homes.iter().find(|home| home.binding() == binding)
                .and_then(|home| home.stable_origin())
                .unwrap_or(binding);
            let initializer_site = if let Some(exact) = homes.iter().find_map(|home| match home {
                crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Acquired { binding: home, site } if *home == binding => Some(site.site()),
                _ => None,
            }) {
                if input.function().local_result_read(call.receiver_site(), binding) != Some(exact) {
                    return Err(freeze("root-instance-call-reassignment"));
                }
                exact
            } else {
                if input.function().assignment_targets().any(|(_, target)| {
                    matches!(target, ResolvedAssignmentTargetV1::BindingRebind(rebound) if *rebound == binding)
                }) {
                    return Err(freeze("root-instance-call-reassignment"));
                }
                let mut initializers = input
                    .function()
                    .expression_source()
                    .initializers()
                    .filter(|initializer| initializer.binding() == origin);
                let initializer = initializers
                    .next()
                    .ok_or_else(|| freeze("root-instance-call-initializer-missing"))?;
                if initializers.next().is_some() {
                    return Err(freeze("root-instance-call-initializer-duplicate"));
                }
                initializer
                    .initializer_site()
                    .ok_or_else(|| freeze("root-instance-call-initializer-absent"))?
            };
            let owned_initializer = OwnedExprSiteV1::new(owner, initializer_site.clone());
            let claims = self.claims.borrow();
            let (receiver_class, receiver_object) = if let Some(claim) = claims.get(&owned_initializer) {
                if claim.destination != origin {
                    return Err(freeze("root-instance-call-new-binding"));
                }
                (claim.core().class().to_owned(), claim.core().object())
            } else {
                // A sealed Map construction is a Map Home, not an ordinary object:
                // a method call on it that no shared Core operation covers is the
                // uncovered call itself, not a missing `new` claim.
                if input.body_shape().is_some_and(|shape| matches!(
                    shape.expression_shape(initializer_site),
                    Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::MapLiteral { .. })
                )) {
                    return Err(freeze("root-instance-call-map-local-method-uncovered"));
                }
                if !super::coseal_helpers::is_direct_local_initializer(initializer_site.node().segments()) {
                    return Err(freeze("root-instance-call-new-missing"));
                }
                let lexical = self.lexical_source_targets.as_ref().map(|targets|
                    crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::original_lexical_target_at_v1(targets, &owned_initializer))
                    .transpose()?.flatten();
                let static_source = if lexical.is_none() { self.selected_static_local_source_v1(&owned_initializer)? } else { None };
                let (target, slot) = match (lexical, static_source.as_ref()) {
                    (Some(source), None) => (source.target(), source.target_batch_slot()),
                    (None, Some(source)) => (source.target(), source.target_batch_slot()),
                    _ => return Err(freeze("root-instance-call-new-missing")),
                };
                let kind = self.result_kind_catalog_v1().and_then(|catalog| catalog.kind(target));
                let class = match &kind {
                    Some(crate::mir::normal_callable_semantic_package::callee_result_kind::CalleeResultKindV1::Handle(class)
                        | crate::mir::normal_callable_semantic_package::callee_result_kind::CalleeResultKindV1::Nullable(class)) => class.clone(),
                    _ => return Err(freeze("root-instance-call-result-kind-unavailable")),
                };
                if matches!(kind, Some(crate::mir::normal_callable_semantic_package::callee_result_kind::CalleeResultKindV1::Nullable(_)))
                    && !nullable_exits_hold(batch, slot) {
                    return Err(freeze("root-instance-call-result-kind-unavailable"));
                }
                let acquisition = flow.local_calls().iter().find(|call| call.site() == &owned_initializer
                    && call.owner() == owner && call.local_binding().is_some_and(|(_, binding)| binding == origin))
                    .ok_or_else(|| freeze("root-instance-call-initializer-missing"))?;
                if !matches!(acquisition.result(), crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Handle
                    | crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Nullable) {
                    return Err(freeze("root-instance-call-result-kind-unavailable"));
                }
                let object = self.canonical_received_object_v1(&class)?;
                (class.into(), object)
            };
            let target_matches = selected
                .keys()
                .filter_map(|selected_key| {
                    let SelectedNormalCallableKeyV1::Cataloged(key) = selected_key else {
                        return None;
                    };
                    if key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod
                        && key.owner() == receiver_class
                        && key.name() == call.selector()
                        && key.arity() == call.arity()
                    {
                        selected
                            .batch_slot(selected_key)
                            .map(|slot| (key.clone(), slot))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let [(target, target_batch_slot)] = target_matches.as_slice() else {
                return Err(freeze("root-instance-call-target-selection"));
            };
            let Some(selected_identity) = selected.identity_for_batch_slot(*target_batch_slot)
            else {
                return Err(freeze("root-instance-call-target-identity"));
            };
            let Some(result) = results.row(*target_batch_slot) else {
                // A selected target without a package-owned result row remains
                // source-unavailable. The root terminal must not fabricate an
                // i64 ABI from the method body or MIR observation.
                continue;
            };
            if result.result().is_none() || !result.borrow().completion().returns_value() {
                continue;
            }
            if result.owner() == owner
                || !result.identity().same_as(selected_identity)
                || result.result() != Some(ExactTrivialScalarAbiV1::I64)
            {
                return Err(freeze("root-instance-call-result-contract"));
            }
            let signature = signatures
                .row(*target_batch_slot)
                .ok_or_else(|| freeze("root-instance-call-signature-missing"))?;
            if !signature.matches_source_shape(crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod, call.arity() as usize)
            || signature.owner() != result.owner()
        {
            return Err(freeze("root-instance-call-signature-contract"));
        }
            // Only Integer-literal actuals into `OrdinaryScalar` formals: the
            // terminal's own `I64` arguments, one per source argument.
            let argument_literals = terminal
                .arguments()
                .iter()
                .map(|argument| match argument {
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::I64(value) => Some(*value),
                    _ => None,
                })
                .collect::<Option<Box<[i64]>>>()
                .filter(|literals| literals.len() == call.arguments().len())
                .ok_or_else(|| freeze("root-instance-call-arguments-unsupported"))?;
            if signature.lanes().iter().skip(1).any(|lane| {
                lane.role() != PhysicalCallableLaneRoleV1::OrdinaryScalar
                    || lane.logical_ordinal().is_none_or(|ordinal| ordinal as usize >= argument_literals.len())
            }) || signature.lanes().len() != argument_literals.len() + 1
            {
                return Err(freeze("root-instance-call-arguments-unsupported"));
            }
            // An opaque-call terminal callee proves no result class; it cannot
            // be an instance-call target until its return is decomposed.
            let call_result = self.result_kind_catalog_v1().ok_or_else(|| freeze("root-instance-call-result-catalog"))?
                .corroborated_invoke_result(target, result.terminal_invoke_result_v1()
                    .filter(|kind| !matches!(kind, crate::mir::instruction::InvokeCallResultKind::OwnedString
                        | crate::mir::instruction::InvokeCallResultKind::NullableText
                        | crate::mir::instruction::InvokeCallResultKind::OwnedDynamicCarrier)))?
                .ok_or_else(|| freeze("root-instance-call-result-kind-unavailable"))?;
            drop(claims);
            let mut rows = self.root_instance_calls.borrow_mut();
            let call_site = OwnedExprSiteV1::new(owner, site.clone());
            if rows
                .insert(
                    call_site.clone(),
                    RootInstanceCallDispositionSlotV1::Ready(RootInstanceCallDispositionRowV1 {
                        call_site,
                        receiver_site: call.receiver_site().clone(),
                        receiver_binding: binding,
                        receiver_origin: origin,
                        receiver_initializer: owned_initializer,
                        receiver_object,
                        target: target.clone(),
                        target_batch_slot: *target_batch_slot,
                        argument_sites: call
                            .arguments()
                            .iter()
                            .map(|argument| argument.site().clone())
                            .collect(),
                        argument_literals,
                        result: call_result,
                    }),
                )
                .is_some()
            {
                return Err(freeze("root-instance-call-duplicate"));
            }
        }
        Ok(())
    }

    pub(crate) fn take_root_instance_call(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
    ) -> Result<Option<RootInstanceCallDispositionRowV1>, String> {
        let key = OwnedExprSiteV1::new(owner, site.clone());
        let mut rows = self.root_instance_calls.borrow_mut();
        let Some(slot) = rows.get_mut(&key) else {
            return Ok(None);
        };
        match std::mem::replace(slot, RootInstanceCallDispositionSlotV1::Taken) {
            RootInstanceCallDispositionSlotV1::Ready(row) => Ok(Some(row)),
            RootInstanceCallDispositionSlotV1::Taken => {
                Err(freeze("root-instance-call-already-taken"))
            }
        }
    }

    pub(crate) fn take_root_instance_call_for_return(
        &self,
        owner: FunctionOwnerIdV1,
        return_site: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<Option<RootInstanceCallDispositionRowV1>, String> {
        let stmt_site =
            crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(return_site.clone());
        let Some((completion, terminal)) =
            self.call_source_completion_for_owner_at(owner, &stmt_site)
        else {
            return Ok(None);
        };
        if !completion.explicit_sites().contains(&stmt_site)
            || terminal.return_site().node() != return_site
        {
            return Err(freeze("root-instance-call-return-site"));
        }
        self.take_root_instance_call(owner, terminal.call_site())
    }

    pub(crate) fn root_instance_call_is_empty(&self) -> bool {
        self.root_instance_calls
            .borrow()
            .values()
            .all(|slot| matches!(slot, RootInstanceCallDispositionSlotV1::Taken))
    }

    pub(crate) fn root_instance_call_expected(&self, owner: FunctionOwnerIdV1) -> bool {
        self.root_instance_call_expected.borrow().contains(&owner)
    }
}

fn freeze(reason: &str) -> String {
    format!("[freeze:contract][ordinary-new/{reason}]")
}
