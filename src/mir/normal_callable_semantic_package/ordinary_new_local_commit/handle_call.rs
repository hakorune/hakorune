//! Handle-result local-call commit coordination on the shared ledger.
use super::*;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

impl OrdinaryNewClaimLedgerV1 {
    /// The new nullable receiver protocol borrows a root acquisition only.
    /// Keep nominal evidence independent: this checks the installed Home's scope.
    pub(in crate::mir::normal_callable_semantic_package) fn require_root_nullable_receiver_v1(
        &self, binding: BindingRefV1,
    ) -> Result<(), String> {
        for (site, row) in self.local_commits.borrow().iter() {
            if let LocalCommitV1::CallReceived(row) = row {
                if row.binding == binding && row.release == CallReceivedReleaseV1::Nullable
                    && !super::super::coseal_helpers::is_direct_local_initializer(site.site().node().segments()) {
                    return Err(freeze("root-instance-call-new-missing"));
                }
            }
        }
        Ok(())
    }

    /// Two references to the SAME physical packet supply one emitted unwind.
    /// After groups move into the final handoff, the commit retains that packet.
    pub(super) fn shared_received_call_sites_v1(
        &self,
        owner: FunctionOwnerIdV1,
        context: CallValidationContextV1<'_>,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<Vec<OwnedExprSiteV1>, String> {
        context.require_ledger(self)?;
        let rows = self.local_commits.borrow();
        context.with_local_call_group_tree_v2(owner, |groups| {
            let mut shared = Vec::new();
            for (site, row) in rows.iter().filter(|(_, row)| row.owner() == owner) {
                let LocalCommitV1::CallReceived(row) = row else {
                    continue;
                };
                let CallReceivedProgress::Emitted {
                    bindings,
                    packet: Some(packet),
                    ..
                } = &row.progress
                else {
                    continue;
                };
                if packet.call_site() != site {
                    return Err(freeze("received-call/shared-packet-site-drift"));
                }
                packet.validate_recorded(bindings)?;
                let mut matching = groups.iter().filter(|group| group.site() == site);
                let Some(group) = matching.next() else {
                    continue;
                };
                if matching.next().is_some() {
                    return Err(freeze("received-call/shared-packet-duplicate"));
                }
                group.corroborate_received_packet_v1(site, packet, bindings, projection)?;
                shared.push(site.clone());
            }
            Ok(shared)
        })
    }

    pub(crate) fn unit_discard_source_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&LocalCallObservationV1> {
        self.completion_for_owner(site.owner())
            .and_then(|c| c.cleanup().root_flow())
            .and_then(|flow| {
                flow.local_calls().iter().find(|call| {
                    call.site() == site
                        && call.owner() == site.owner()
                        && call.result() == LocalCallResultClassV1::Unit
                })
            })
    }

    /// The sealed handle-result local call at this expression site: the
    /// caller receives an owned transferred object at the Return edge.
    pub(crate) fn handle_call_source(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&LocalCallObservationV1> {
        self.completion_for_owner(site.owner())
            .and_then(|c| c.cleanup().root_flow())
            .and_then(|flow| {
                flow.local_calls().iter().find(|call| {
                    call.site() == site
                        && call.owner() == site.owner()
                        && call.result() == LocalCallResultClassV1::Handle
                })
            })
    }

    /// Prior-home unwind operands for a Handle local call's fault landing:
    /// every Home recorded live before the call must still be installed
    /// and releasable, released newest-first like every other selected
    /// unwind chain. A lexical receiver call can never strand a live
    /// prior Home.
    pub(crate) fn handle_call_prior_home_unwind(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let call = self
            .handle_call_source(site)
            .ok_or_else(|| freeze("handle-call-source-missing"))?;
        self.prior_home_unwind(call.prior_homes())
            .ok_or_else(|| freeze("handle-call-prior-home-unavailable"))
    }

    /// The sealed i64-result lexical instance call at this expression
    /// site: the caller-side scan minted the claim only for a claim-local
    /// receiver whose selected callee returns only literals — the minted
    /// disposition row corroborates `I64` at emission.
    pub(crate) fn lexical_i64_call_source(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&LocalCallObservationV1> {
        self.completion_for_owner(site.owner())
            .and_then(|c| c.cleanup().root_flow())
            .and_then(|flow| {
                flow.local_calls().iter().find(|call| {
                    call.site() == site
                        && call.owner() == site.owner()
                        && (call.result() == LocalCallResultClassV1::I64 ||
                            call.result() == LocalCallResultClassV1::Bool && (call.result_source().is_none() || call.borrowed_scalar().is_some()
                                || matches!(call.result_source(), Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::Ordinary(source))
                                    if source.result() == LocalCallResultClassV1::Bool)))
                })
            })
    }

    /// K7: the observation a typed static execution carries at this site: the
    /// scalar sources of `lexical_i64_call_source`, or a received box handle that
    /// has no result source of its own. The scalar accessor stays scalar-only (K5).
    pub(crate) fn static_carried_call_source(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&LocalCallObservationV1> {
        self.lexical_i64_call_source(site).or_else(|| {
            self.completion_for_owner(site.owner())
                .and_then(|c| c.cleanup().root_flow())
                .and_then(|flow| {
                    flow.local_calls().iter().find(|call| {
                        call.site() == site
                            && call.owner() == site.owner()
                            && matches!(call.result(), LocalCallResultClassV1::Handle | LocalCallResultClassV1::Nullable)
                            && call.result_source().is_none()
                    })
                })
        })
    }

    /// Newest-first live-Home unwind for one sealed prior-Home list —
    /// statement calls pass their observation's list, argument-position
    /// calls pass the enclosing call's live set (the same program point).
    /// `Err` when any prior Home lost its installed row or end
    /// operations.
    pub(crate) fn prior_home_unwind_for(
        &self,
        prior_homes: &[LiveHomeV1],
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        self.prior_home_unwind(prior_homes)
            .ok_or_else(|| freeze("lexical-call-prior-home-unavailable"))
    }

    /// Shared newest-first live-Home unwind for one sealed prior-Home
    /// list — `None` when any prior Home lost its installed row or end
    /// operations, which the caller names per lane.
    fn prior_home_unwind(&self, prior_homes: &[LiveHomeV1]) -> Option<Vec<HomeCleanupActionV1>> {
        let rows = self.local_commits.borrow();
        let mut operations = Vec::new();
        for binding in prior_homes.iter().rev() {
            match self.take_entry_home_end_plan_v1(binding) {
                Ok(Some(plans)) => {
                    operations.extend(plans.into_iter().map(|(_, operation)| operation.into()));
                    continue;
                }
                Ok(None) => {}
                Err(issue) => {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[prior-home] take entry unavailable home={binding:?}: {issue}");
                    }
                    return None;
                }
            }
            match installed_source_home(&rows, binding) {
                Ok(row) if row.end_available() => {
                    operations.extend(row.end_operations());
                }
                other => {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[prior-home] unavailable home={binding:?}: {}", match &other {
                            Ok(row) => format!("end operations unavailable: {}", row.end_unavailable_reason()),
                            Err(issue) => format!("not installed: {issue:?}"),
                        });
                    }
                    return None;
                }
            }
        }
        Some(operations)
    }

    /// One canonical identity across pending result claims and transferred commits.
    pub(in crate::mir::normal_callable_semantic_package) fn canonical_received_object_v1(
        &self, class: &str,
    ) -> Result<CanonicalObjectIdV1, String> {
        let claims = self.result_claims.borrow();
        let commits = self.local_commits.borrow();
        let mut objects = claims
            .values()
            .filter(|claim| claim.core().class() == class)
            .map(|claim| claim.core().object())
            .chain(commits.values().filter_map(|row| match row {
                LocalCommitV1::Result(result) if result.box_source.name() == class => {
                    Some(result.object())
                }
                _ => None,
            })).chain(self.original_object_sources.iter().flat_map(|rows| rows.iter())
                .filter(|(source, _)| source.name() == class).map(|(_, object)| *object));
        let object = objects
            .next()
            .ok_or_else(|| freeze("nullable-result-object-missing"))?;
        if objects.any(|other| other != object) {
            return Err(freeze("nullable-result-object-drift"));
        }
        Ok(object)
    }

    /// The sealed nullable-result receiver call at this expression site:
    /// the callee's claim is `NullableObject` — the caller owns the result
    /// only when it is not the `Void` sentinel.
    pub(crate) fn nullable_call_source(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&LocalCallObservationV1> {
        self.completion_for_owner(site.owner())
            .and_then(|c| c.cleanup().root_flow())
            .and_then(|flow| {
                flow.local_calls().iter().find(|call| {
                    call.site() == site
                        && call.owner() == site.owner()
                        && call.result() == LocalCallResultClassV1::Nullable
                })
            })
    }

    /// The sealed `local x = me.m(..)` class observation at one exact call
    /// site — callee key, agreed class, and typed argument evidence.
    pub(crate) fn receiver_call_observation(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<&crate::mir::normal_callable_semantic_package::ReceiverCallClassObservationV1> {
        self.receiver_call_observations.get(site)
    }

    /// Begin emission for a nullable-result receiver call: the sealed
    /// local-call relation is sole membership, the callee's `NullableObject`
    /// claim names the class, and the result claims for that class mint
    /// the canonical object the live arm of the result carries. The `Void`
    /// sentinel arm mints no object — the exit release is checked.
    pub(crate) fn begin_nullable_call_emission(
        &self,
        site: &OwnedExprSiteV1,
        callee: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    ) -> Result<(), String> {
        let call = self
            .nullable_call_source(site)
            .ok_or_else(|| freeze("nullable-call-source-missing"))?;
        let (declaration, binding) = call
            .local_binding()
            .ok_or_else(|| freeze("nullable-call-destination-drift"))?;
        if !matches!(declaration, SourceBindingSiteV1::Local { .. }) {
            return Err(freeze("nullable-call-declaration-drift"));
        }
        let class = match self.callable_result_classes.get(callee) {
            Some(
                crate::mir::normal_callable_semantic_package::OrdinaryNewResultClassV1::NullableObject(
                    class,
                ),
            ) => class.clone(),
            _ => return Err(freeze("nullable-result-class-mismatch")),
        };
        // Object identity is per-class canonical: every result claim naming
        // this class — whichever `new` site minted it — must agree on the
        // same object. An already-lowered `return new` site moves its row
        // from `result_claims` to the `Result` commit, so the lookup covers
        // both stores. No claims or a drifted set freezes rather than
        // borrowing an arbitrary site's identity.
        let object = self.canonical_received_object_v1(&class)?;
        let mut rows = self.local_commits.borrow_mut();
        if rows.contains_key(site) {
            return Err(freeze("nullable-duplicate-emission"));
        }
        rows.insert(
            site.clone(),
            LocalCommitV1::CallReceived(CallReceivedCommitV1 {
                owner: site.owner(),
                binding,
                declaration: declaration.clone(),
                object,
                release: CallReceivedReleaseV1::Nullable,
                // A `Void` sentinel carries no readable field residence: an
                // owned-ArrayBox callee object cannot be discharged through
                // the checked release, so its children stay unproven here
                // even when the residence claim exists.
                end_children: self.owned_field_children.get(&object).map(|_| None),
                field_support_parents: None,
                progress: CallReceivedProgress::Emitting,
            }),
        );
        Ok(())
    }

    /// The same completed Object packet supplies the acquired Home's teardown.
    /// No class lookup or partially unavailable child plan is an authority here.
    pub(crate) fn begin_object_packet_call_emission(
        &self,
        row: &super::super::lexical_instance_call::LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String> {
        let site = row.call_site();
        let (call, release) = match row.result() {
            Some(InvokeCallResultKind::Handle) => {
                (self.handle_call_source(site), CallReceivedReleaseV1::Handle)
            }
            Some(InvokeCallResultKind::NullableHandle) => (
                self.nullable_call_source(site),
                CallReceivedReleaseV1::Nullable,
            ),
            _ => return Err(freeze("object-packet/result-mismatch")),
        };
        let call = call.ok_or_else(|| freeze("object-packet/local-source-missing"))?;
        let (declaration, binding) = call
            .local_binding()
            .ok_or_else(|| freeze("object-packet/destination-drift"))?;
        if call.owner() != site.owner()
            || binding.owner() != site.owner()
            || !matches!(declaration, SourceBindingSiteV1::Local { .. })
        {
            return Err(freeze("object-packet/declaration-drift"));
        }
        let packet = self.borrowed_object_call_packet_v1(row)?;
        let descriptor = packet.teardown();
        let object = packet.object();
        let end_children = descriptor
            .and_then(|descriptor| descriptor.owned_children())
            .map(|children| Some(children.into()));
        let field_support_parents = self.object_packet_field_support_parents_v1(row)?;
        let mut rows = self.local_commits.borrow_mut();
        if rows.contains_key(site) {
            return Err(freeze("handle-duplicate-emission"));
        }
        rows.insert(
            site.clone(),
            LocalCommitV1::CallReceived(CallReceivedCommitV1 {
                owner: site.owner(),
                binding,
                declaration: declaration.clone(),
                object,
                release,
                end_children,
                field_support_parents,
                progress: CallReceivedProgress::Emitting,
            }),
        );
        Ok(())
    }

    /// The canonical object the callee's result claim/commit minted for a
    /// `return new` site — the identity a caller-side received handle keeps.
    pub(crate) fn result_object(&self, site: &OwnedExprSiteV1) -> Option<CanonicalObjectIdV1> {
        if let Some(LocalCommitV1::Result(row)) = self.local_commits.borrow().get(site) {
            return Some(row.object());
        }
        self.result_claims
            .borrow()
            .get(site)
            .map(|claim| claim.core().object())
    }

    /// Begin emission for a handle-result local `Call`: the sealed
    /// local-call relation is sole membership, the callee's retained
    /// `Value(Construction)` terminal is the sole result-kind authority,
    /// and its minted object is the identity the received handle keeps.
    pub(crate) fn begin_handle_call_emission(
        &self,
        site: &OwnedExprSiteV1,
        callee: FunctionOwnerIdV1,
    ) -> Result<(), String> {
        let call = self
            .handle_call_source(site)
            .ok_or_else(|| freeze("handle-call-source-missing"))?;
        let (declaration, binding) = call
            .local_binding()
            .ok_or_else(|| freeze("handle-call-destination-drift"))?;
        if !matches!(declaration, SourceBindingSiteV1::Local { .. }) {
            return Err(freeze("handle-call-declaration-drift"));
        }
        // Every exit of the callee must be a `return new` construction
        // owned by the callee, and all of them must mint the same
        // canonical object — the class-level identity the received
        // handle keeps. The Handle result class already requires one
        // agreed class across exits (`construction_result_callee`), so
        // a uniform-object multi-exit callee like `make` admits; a
        // mixed callee stays unadmitted rather than borrowing an
        // arbitrary site's object.
        let mut object = None;
        for relation in self.terminal_relations_for_owner(callee) {
            let TerminalRelationV1::Value(row) = relation else {
                return Err(freeze("handle-result-terminal-mismatch"));
            };
            if row.owner() != callee {
                return Err(freeze("handle-result-terminal-mismatch"));
            }
            let TerminalReturnedSourceV1::Construction(owned) = row.returned() else {
                return Err(freeze("handle-result-terminal-mismatch"));
            };
            if owned.owner() != callee {
                return Err(freeze("handle-result-terminal-mismatch"));
            }
            let site_object = self
                .result_object(owned)
                .ok_or_else(|| freeze("handle-result-object-missing"))?;
            match &object {
                None => object = Some(site_object),
                Some(existing) if *existing == site_object => {}
                Some(_) => return Err(freeze("handle-result-terminal-mismatch")),
            }
        }
        let object = object.ok_or_else(|| freeze("handle-result-terminal-missing"))?;
        let mut rows = self.local_commits.borrow_mut();
        if rows.contains_key(site) {
            return Err(freeze("handle-duplicate-emission"));
        }
        rows.insert(
            site.clone(),
            LocalCommitV1::CallReceived(CallReceivedCommitV1 {
                owner: site.owner(),
                binding,
                declaration: declaration.clone(),
                object,
                release: CallReceivedReleaseV1::Handle,
                end_children: self.owned_field_children.get(&object).cloned(),
                field_support_parents: None,
                progress: CallReceivedProgress::Emitting,
            }),
        );
        Ok(())
    }

    pub(crate) fn record_handle_call_emission(
        &self,
        site: &OwnedExprSiteV1,
        result: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        self.record_call_received_emission(site, result, bindings, None)
    }

    /// Retain the same emitted Object packet after its group moves to artifact.
    pub(crate) fn record_object_packet_call_emission_v1(
        &self,
        site: &OwnedExprSiteV1,
        result: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        packet: std::rc::Rc<EmittedLexicalCallProjectionV1>,
    ) -> Result<(), String> {
        let source = packet.original_row()?;
        if packet.call_site() != site || !self.uses_object_packet_protocol_v1(source)? {
            return Err(freeze("receiver-object/record-source-drift"));
        }
        let arguments = self.object_packet_arguments_v1(source)?;
        if packet.value_with_ledger(site.owner(), arguments, self)? != result {
            return Err(freeze("receiver-object/record-result-drift"));
        }
        packet.validate_recorded(&bindings)?;
        CallValidationContextV1::Lowering(self).with_local_call_group_tree_v2(site.owner(), |groups| {
            let mut matching = groups.iter().filter(|group| group.site() == site)
                .filter_map(|group| group.lexical());
            if matching.next().is_none_or(|original| !std::ptr::eq(original, packet.as_ref()))
                || matching.next().is_some() {
                return Err(freeze("receiver-object/record-packet-drift"));
            }
            Ok(())
        })?;
        self.record_call_received_emission(site, result, bindings, Some(packet))
    }

    fn record_call_received_emission(
        &self,
        site: &OwnedExprSiteV1,
        result: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        packet: Option<std::rc::Rc<EmittedLexicalCallProjectionV1>>,
    ) -> Result<(), String> {
        let field_support_parents = match &packet {
            Some(packet) => packet.validate_received_field_support_v1(
                CallValidationContextV1::Lowering(self),
                None,
            )?,
            None => None,
        };
        let mut rows = self.local_commits.borrow_mut();
        let Some(LocalCommitV1::CallReceived(row)) = rows.get_mut(site) else {
            return Err(freeze("handle-record-without-begin"));
        };
        if !matches!(row.progress, CallReceivedProgress::Emitting) || bindings.is_empty() {
            return Err(freeze("handle-emission-state-drift"));
        }
        if row.field_support_parents != field_support_parents {
            return Err(freeze("field-end/record-support-drift"));
        }
        if let Some(packet) = &packet {
            let source = packet.original_row()?;
            let expected = match row.release {
                CallReceivedReleaseV1::Handle => InvokeCallResultKind::Handle,
                CallReceivedReleaseV1::Nullable => InvokeCallResultKind::NullableHandle,
                CallReceivedReleaseV1::Mixed { .. } => {
                    return Err(freeze("mixed-call/dedicated-record-required"))
                }
            };
            let destination = if source.source_target().is_self_receiver() {
                let observation = self
                    .receiver_call_observation(site)
                    .ok_or_else(|| freeze("receiver-object/record-observation-missing"))?;
                if source.target() != observation.callee() {
                    return Err(freeze("receiver-object/record-target-drift"));
                }
                Some(observation.destination())
            } else {
                self.local_call_for_owner(site.owner(), site.site())
                    .and_then(|call| call.local_binding())
                    .map(|(_, binding)| binding)
            };
            if row.owner != site.owner()
                || destination != Some(row.binding)
                || source.result() != Some(expected)
            {
                return Err(freeze("receiver-object/record-destination-drift"));
            }
        }
        row.progress = CallReceivedProgress::Emitted {
            result,
            bindings,
            packet,
            phase: CallReceivedPhase::ExpressionCompleted,
        };
        Ok(())
    }
}
