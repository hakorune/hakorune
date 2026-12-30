//! Corroborate the retained terminal source/disposition against finished MIR.
//! This child issues no call target, result contract or cleanup obligation.
use super::*;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::ConstValue;
use crate::mir::resolved_semantics::home_new_prefix::RootHomeFlow;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::LifecycleEffectsV1;

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_call_entry(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
        function: &MirFunction,
        finishing: Option<&super::super::super::physical_boundary::FinishedBindings>,
        packet_finishing: Option<&super::super::super::physical_boundary::FinishedBindings>,
        pending_routes: &[OwnedExprSiteV1],
        entry: &RootHomeExitEntry,
        cleanup: &[(BasicBlockId, MirInstruction)],
    ) -> Result<(), String> {
        let Some(source) = self.verified_terminal_call_source_v1(owner, exit)? else {
            use crate::mir::resolved_semantics::home_new_prefix::{
                ObjectReturnAcquisitionV1, TerminalRelationV1, TerminalReturnedSourceV1,
            };
            if matches!(self.terminal_relation_for_owner_at(owner, exit),
                Some(TerminalRelationV1::Value(value))
                    if matches!(value.returned(), TerminalReturnedSourceV1::OwnedCall(call)
                        if matches!(call.acquisition(), ObjectReturnAcquisitionV1::Direct { .. })))
            {
                return Err(freeze("direct-result-source-missing"));
            }
            return match entry {
                RootHomeExitEntry::Plain { local_bindings } => {
                    // A source MapGet terminal owes its checked-read entry;
                    // a Plain exit can never carry it.
                    if self
                        .terminal_map_get_return_for_owner_at(owner, exit)
                        .is_some()
                    {
                        return Err(freeze("map-get-entry-missing"));
                    }
                    self.check_local_call_binding_groups_with_projections_v1(
                        CallValidationContextV1::Lowering(self),
                        owner,
                        exit,
                        function,
                        finishing,
                        finishing,
                        local_bindings,
                        pending_routes,
                    )
                }
                RootHomeExitEntry::Call { .. } => Err(freeze("call-source-missing")),
                RootHomeExitEntry::MapGet {
                    stored,
                    local_bindings,
                    invoke,
                    projection,
                    frame,
                } => self.validate_map_get_entry(
                    owner,
                    exit,
                    function,
                    finishing,
                    local_bindings,
                    invoke,
                    projection,
                    frame,
                    cleanup,
                    stored.as_deref(),
                    CallValidationContextV1::Lowering(self),
                ),
            };
        };
        let expected_kind = source.result();
        let RootHomeExitEntry::Call {
            local_bindings,
            row,
            arguments,
            invoke,
            projection,
            frame,
        } = entry
        else {
            let RootHomeExitEntry::Plain { local_bindings } = entry else {
                return Err(freeze("call-entry-missing"));
            };
            if source.legacy_terminal().is_none() {
                return Err(freeze("direct-result-entry-missing"));
            }
            self.check_local_call_binding_groups_with_projections_v1(
                CallValidationContextV1::Lowering(self),
                owner,
                exit,
                function,
                finishing,
                finishing,
                local_bindings,
                pending_routes,
            )?;
            return if self.root_instance_call_expected(owner) {
                // The source method is known, but its target result contract
                // is unavailable. Preserve the existing artifact stop rather
                // than manufacturing a direct-call entry.
                Ok(())
            } else {
                Err(freeze("call-entry-missing"))
            };
        };
        let expected = match row {
            RootCallDispositionV1::Lexical(packet) => {
                let source_arguments =
                    self.validate_lexical_terminal_packet(owner, exit, packet)?;
                let mut recorded = arguments.clone();
                recorded.extend_from_slice(cleanup);
                recorded.extend([invoke.clone(), projection.clone()]);
                packet.validate_recorded_projected(&recorded, packet_finishing)?;
                let (original_invoke, original_projection) = packet.outer_bindings()?;
                let mapped = |original: &(BasicBlockId, MirInstruction)| match packet_finishing {
                    Some(finishing) => finishing.required_binding(&original, || freeze("lexical-terminal/original-outer-drift")),
                    None => Ok(original.clone()),
                };
                if mapped(original_invoke)? != *invoke
                    || mapped(original_projection)? != *projection
                {
                    return Err(freeze("lexical-terminal/original-outer-drift"));
                }
                packet.call_with_ledger(owner, &source_arguments, self)?
            }
            _ => {
                let terminal = source
                    .legacy_terminal()
                    .ok_or_else(|| freeze("direct-result-legacy-row"))?;
                let row_argument_count = match row {
                    RootCallDispositionV1::Direct(row) => row.argument_sites().len(),
                    RootCallDispositionV1::Instance(row) => row.argument_sites().len(),
                    RootCallDispositionV1::Lexical(_) => {
                        return Err(freeze("lexical-terminal/strict-row"))
                    }
                };
                if arguments.len() != terminal.arguments().len()
                    || row_argument_count != arguments.len()
                {
                    return Err(freeze("call-argument-count"));
                }
                let mut values = Vec::with_capacity(arguments.len());
                for (ordinal, ((_, instruction), argument)) in
                    arguments.iter().zip(terminal.arguments()).enumerate()
                {
                    match (instruction, argument) {
                (
                    MirInstruction::Const {
                        dst,
                        value: ConstValue::Integer(value),
                    },
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::I64(
                        literal,
                    ),
                ) if value == literal => values.push(*dst),
                (
                    MirInstruction::InvokeNormalResult { dst, .. },
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::Map(
                        site,
                    ),
                ) => {
                    // The recorded projection must produce the exact lease
                    // the sealed CallArgument flow row emitted into this
                    // argument slot — never a re-read of the map site.
                    let rows = self.local_commits.borrow();
                    let Some(LocalCommitV1::Map(row)) = rows.get(site) else {
                        return Err(freeze("call-argument-drift"));
                    };
                    let flow = self.map_flow(site)?;
                    if site.owner() != owner
                        || row.binding.is_some()
                        || row.emitted_value() != Some(*dst)
                        || !matches!(
                            flow.destination(),
                            crate::mir::resolved_semantics::home_new_prefix::MapDestinationV1::CallArgument {
                                call,
                                ordinal: expected,
                            } if call.site() == terminal.call_site() && *expected == ordinal as u32
                        )
                    {
                        return Err(freeze("call-argument-drift"));
                    }
                    values.push(*dst);
                }
                _ => return Err(freeze("call-argument-drift")),
            }
                }
                let typed: Vec<_> = values
            .into_iter()
            .zip(terminal.arguments())
            .map(|(value, argument)| {
                let class = match argument {
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::I64(_) => {
                        crate::mir::resolved_semantics::ExactCallableParamAbiV1::I64
                    }
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::Map(_) => {
                        crate::mir::resolved_semantics::ExactCallableParamAbiV1::Map
                    }
                    crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1::Lexical(_) => return Err(freeze("call-lexical-argument")),
                };
                Ok((value, class))
            })
            .collect::<Result<_, String>>()?;
                match row {
                    RootCallDispositionV1::Direct(row) => row
                        .physical_emission()
                        .map_err(|_| freeze("direct-source-required"))?
                        .materialize_call_typed(None, typed)
                        .map_err(|_| freeze("call-projection-failed"))?,
                    RootCallDispositionV1::Lexical(_) => {
                        return Err(freeze("lexical-terminal/strict-row"))
                    }
                    RootCallDispositionV1::Instance(row) => {
                        // Literal actuals only: each typed argument is an I64 constant
                        // equal to the row's sealed literal, in source order.
                        if typed.len() != row.argument_literals().len()
                            || row.argument_sites().len() != typed.len()
                            || arguments.iter().zip(row.argument_literals()).any(|((_, instruction), literal)| {
                                !matches!(instruction, MirInstruction::Const { value: ConstValue::Integer(value), .. } if value == literal)
                            })
                            || typed.iter().any(|(_, class)| *class != crate::mir::resolved_semantics::ExactCallableParamAbiV1::I64)
                        {
                            return Err(freeze("instance-call-arguments"));
                        }
                        let argument_ids: Vec<_> = typed.iter().map(|(value, _)| *value).collect();
                        let receiver = self.resolve_instance_receiver(owner, row)?;
                        let MirInstruction::Invoke {
                            operation:
                                InvokeOperation::Call {
                                    call,
                                    result: InvokeCallResultKind::I64,
                                },
                            ..
                        } = &invoke.1
                        else {
                            return Err(freeze("instance-call-shape"));
                        };
                        if let crate::mir::definitions::Callee::SameModuleInstance {
                            receiver: actual_receiver,
                            ..
                        } = &call.callee
                        {
                            if *actual_receiver != receiver {
                                return Err(freeze("instance-call-receiver"));
                            }
                        }
                        if *call
                            != crate::mir::definitions::MirCall::new(
                                None,
                                crate::mir::definitions::Callee::SameModuleInstance {
                                    key: row.target().clone(),
                                    receiver,
                                },
                                argument_ids,
                            )
                        {
                            return Err(freeze("instance-call-target"));
                        }
                        call.clone()
                    }
                }
            }
        };
        if !matches!(&invoke.1, MirInstruction::Invoke {
            operation: InvokeOperation::Call { call, result }, ..
        } if *call == expected && *result == expected_kind)
        {
            return Err(freeze("call-target-drift"));
        }
        // The original root completion selects the owned frame at entry;
        // child callables borrow that same invocation frame through their ABI.
        let expected_mode = if self.root_owner() == Some(owner) {
            crate::mir::instruction::FaultFrameMode::RootOwned
        } else {
            crate::mir::instruction::FaultFrameMode::Borrowed
        };
        if !matches!((&invoke.1, &frame.1), (MirInstruction::Invoke { fault_frame, .. },
            MirInstruction::FaultFrameEnter { dst, mode })
                if fault_frame == dst && *mode == expected_mode)
        {
            return Err(freeze("call-frame-drift"));
        }
        for (id, instruction) in arguments.iter().chain([invoke, projection, frame]) {
            if !super::super::super::physical_boundary::check_binding(
                function,
                finishing,
                *id,
                instruction,
            )? {
                return Err(freeze("call-binding-drift"));
            }
        }
        self.check_local_call_binding_groups_with_projections_v1(
            CallValidationContextV1::Lowering(self),
            owner,
            exit,
            function,
            finishing,
            packet_finishing.or(finishing),
            local_bindings,
            pending_routes,
        )?;
        let mapped = |binding: &(BasicBlockId, MirInstruction)| match finishing {
            Some(p) => p
                .binding(binding.0, &binding.1)?
                .ok_or_else(|| freeze("call-binding-missing")),
            None => Ok(binding.clone()),
        };
        let cleanup = match finishing {
            Some(p) => p.bindings(cleanup)?,
            None => cleanup.to_vec(),
        };
        self.with_function_geometry_v1(function, |geometry| super::super::super::root_cleanup_graph::call::ingress(
            geometry,
            &cleanup,
            &mapped(invoke)?,
            &mapped(projection)?,
            expected_kind, &Default::default(),
        ))?;
        Ok(())
    }

    fn resolve_instance_receiver(
        &self,
        owner: FunctionOwnerIdV1,
        row: &crate::mir::normal_callable_semantic_package::RootInstanceCallDispositionRowV1,
    ) -> Result<ValueId, String> {
        if row.receiver_initializer().owner() != owner
            || row.receiver_binding().owner() != owner
            || row.receiver_origin().owner() != owner
        {
            return Err(freeze("instance-call-receiver-owner"));
        }
        let commits = self.local_commits.borrow();
        let local = commits
            .get(row.receiver_initializer())
            .ok_or_else(|| freeze("instance-call-new-local-missing"))?;
        if !local.installs(row.receiver_origin()) {
            return Err(freeze("instance-call-new-local-binding"));
        }
        let object = match local {
            LocalCommitV1::CallReceived(received) if received.owner == owner => received.object,
            _ => local
                .ordinary_object()
                .ok_or_else(|| freeze("instance-call-new-local-kind"))?,
        };
        if object != row.receiver_object() {
            return Err(freeze("instance-call-receiver-object"));
        }
        local
            .local()
            .ok_or_else(|| freeze("instance-call-new-local-value"))
    }

    #[cfg(test)]
    pub(crate) fn resolve_root_instance_receiver_for_test(
        &self,
        owner: FunctionOwnerIdV1,
        row: &crate::mir::normal_callable_semantic_package::RootInstanceCallDispositionRowV1,
        actual: ValueId,
    ) -> Result<(), String> {
        if self.resolve_instance_receiver(owner, row)? != actual {
            return Err(freeze("instance-call-receiver"));
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn expected_local_call_binding_sources_for_key_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1,
        pending_routes: &[OwnedExprSiteV1],
    ) -> Result<Vec<LifecyclePrefixSourceV1>, String> {
        let completion = self
            .completion_for_owner(owner)
            .ok_or_else(|| freeze("local-call-source-missing"))?;
        let flow = completion
            .cleanup()
            .root_flow()
            .ok_or_else(|| freeze("local-call-source-missing"))?;
        if !matches!(flow.exit_row_v1(exit), Some(Ok(_))) {
            return Err(freeze("local-call-source-missing"));
        }
        let flat = self.flat_local_call_binding_sources_v1(owner)?;
        let executed = flow
            .executed_prefixes_v1(self.active_lifecycle_effects_v1(&flat), exit)
            .ok_or_else(|| freeze("local-call-source-missing"))?;
        Ok(executed
            .into_iter()
            .filter(|source| !pending_routes.contains(source.site()))
            .collect())
    }

    /// Select this exit's claimed binding-group rows from the recorded pool.
    /// The pending map stays whole: a call site covered by several exits
    /// must be claimable by each of them, and `local_call_bindings_consumed`
    /// is the final arbiter that nothing recorded was left unclaimed.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn select_local_call_binding_groups(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
    ) -> Result<Vec<RootLifecyclePrefixBindingGroupV1>, String> {
        self.select_local_call_binding_groups_for_key_v1(owner, &exit.clone().into())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn select_local_call_binding_groups_for_key_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1,
    ) -> Result<Vec<RootLifecyclePrefixBindingGroupV1>, String> {
        let expected = self.expected_local_call_binding_sources_for_key_v1(owner, exit, &[])?;
        let pending = self.root_local_call_bindings.borrow();
        let roots = pending.get(&owner).cloned().unwrap_or_default();
        drop(pending);
        let recorded = super::source_loop_projection::snapshot_group_tree_v2(&roots);
        let mut selected = Vec::with_capacity(expected.len());
        for site in &expected {
            let mut matching = recorded
                .iter()
                .filter(|recorded| recorded.matches_source(site));
            let Some(group) = matching.next() else {
                if crate::config::env::builder_debug_local_calls() {
                    eprintln!(
                        "[local-call-bindings] missing={:?} recorded={:?}",
                        site.site(),
                        recorded
                            .iter()
                            .map(RootLifecyclePrefixBindingGroupV1::site)
                            .collect::<Vec<_>>()
                    );
                }
                return Err(freeze("local-call-binding-sequence"));
            };
            if matching.next().is_some() {
                if crate::config::env::builder_debug_local_calls() {
                    eprintln!("[local-call-bindings] duplicate={:?}", site.site());
                }
                return Err(freeze("local-call-binding-sequence"));
            }
            selected.push(group.clone());
        }
        Ok(selected)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_local_call_binding_groups_with_pending(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
        groups: &[RootLifecyclePrefixBindingGroupV1],
        pending_routes: &[OwnedExprSiteV1],
    ) -> Result<(), String> {
        self.validate_local_call_binding_groups_for_key_v1(
            owner,
            &exit.clone().into(),
            groups,
            pending_routes,
        )
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_local_call_binding_groups_for_key_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1,
        groups: &[RootLifecyclePrefixBindingGroupV1],
        pending_routes: &[OwnedExprSiteV1],
    ) -> Result<(), String> {
        let expected =
            self.expected_local_call_binding_sources_for_key_v1(owner, exit, pending_routes)?;
        let sequence_error = || {
            if crate::config::env::builder_debug_local_calls() {
                eprintln!(
                    "[local-call-bindings] validation expected={} actual={}",
                    expected.len(),
                    groups.len()
                );
            }
            freeze("local-call-binding-sequence")
        };
        if groups.len() != expected.len() {
            return Err(sequence_error());
        }
        for (group, expected) in groups.iter().zip(expected.iter()) {
            if group.site().owner() != owner
                || !group.matches_source(expected)
                || group.bindings().is_empty() && !group.permits_empty_bindings_v1(self)?
            {
                return Err(sequence_error());
            }
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn check_local_call_binding_groups_with_projections_v1(
        &self,
        context: CallValidationContextV1<'_>,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
        function: &MirFunction,
        storage_projection: Option<&super::super::physical_boundary::FinishedBindings>,
        proof_projection: Option<&super::super::physical_boundary::FinishedBindings>,
        groups: &[RootLifecyclePrefixBindingGroupV1],
        pending_routes: &[OwnedExprSiteV1],
    ) -> Result<(), String> {
        if !std::ptr::eq(context.ledger(), self) {
            return Err(freeze("local-call-binding-sequence"));
        }
        self.validate_local_call_binding_groups_with_pending(owner, exit, groups, pending_routes)?;
        for group in groups {
            if proof_projection.is_none() || context.is_finalized() || group.is_rebound() {
                group.validate_recorded_in_context(context, function, proof_projection)?;
            }
            group.check_physical_bindings_v1(function, if group.is_rebound() {
                storage_projection
            } else {
                proof_projection.or(storage_projection)
            })?;
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn expected_local_call_binding_sources(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Vec<LifecyclePrefixSourceV1>, String> {
        let flat = self.flat_local_call_binding_sources_v1(owner)?;
        Ok(LifecyclePrefixSourceV1::direct_children(self.active_lifecycle_effects_v1(&flat), None)
            .cloned().collect())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn active_lifecycle_effects_v1<'a>(
        &'a self, effects: &'a [LifecyclePrefixSourceV1],
    ) -> impl Iterator<Item = &'a LifecyclePrefixSourceV1> + 'a {
        let routes = self.lifecycle_local_call_sites.borrow();
        effects.iter().filter(move |source| match source {
            LifecyclePrefixSourceV1::Call { site, requires_local_route: true, .. } =>
                routes.is_local(site),
            LifecyclePrefixSourceV1::BoolCondition { frame, .. } => {
                use crate::mir::resolved_semantics::ResolvedLiteralSourceV1;
                use crate::mir::resolved_value_profile::expression_plan::{ExpressionNodeSourceV1, ExpressionPlanRootV1};
                !matches!(frame.source().root(), ExpressionPlanRootV1::LoopCondition { .. })
                    || !matches!(frame.source().nodes().first().map(|node| node.source()),
                        Some(ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Bool(true))))
            }
            _ => true,
        })
    }

    pub(super) fn flat_local_call_binding_sources_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Rc<[LifecyclePrefixSourceV1]>, String> {
        let completion = self
            .completion_for_owner(owner)
            .ok_or_else(|| freeze("local-call-source-missing"))?;
        let flow = completion
            .cleanup()
            .root_flow()
            .ok_or_else(|| freeze("local-call-source-missing"))?;
        let retained = self.lifecycle_local_call_sites.borrow().effects.get(&owner).cloned();
        let flat = retained.ok_or_else(|| freeze("local-call-source-missing"))??;
        // Loop qualification can consult groups opened since co-seal.
        self.validate_lifecycle_argument_sources_v1(owner, flow)?;
        flat.map_err(freeze)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn collect_lifecycle_effects_v1(
        &self, owner: FunctionOwnerIdV1, flow: &RootHomeFlow,
    ) -> LifecycleEffectsV1 {
        // Include Return and New arguments while borrowing the original evaluations.
        let mut expression_calls = std::collections::BTreeSet::new();
        self.visit_expression_evaluations_v1(owner, &mut |evaluation| {
            expression_calls.extend(evaluation.calls().iter().map(|call| call.site().clone()));
            Ok(true)
        })?;
        for terminal in self.terminal_relations_for_owner(owner) {
            let Some(evaluation) =
                self.return_expression_evaluation_v1(owner, terminal.return_site())?
            else {
                continue;
            };
            for call in evaluation.calls() {
                if !flow.local_calls().contains(call) {
                    return Err(freeze("local-call-source-missing"));
                }
            }
        }
        let routes = self.lifecycle_local_call_sites.borrow();
        Ok(flow.lifecycle_effects_v1(|site| routes.is_local(site), &expression_calls).map(Rc::from))
    }

    fn validate_lifecycle_argument_sources_v1(
        &self, owner: FunctionOwnerIdV1, flow: &RootHomeFlow,
    ) -> Result<(), String> {
        for frame in flow
            .expression_plans()
            .iter()
            .filter_map(|plan| plan.argument_frame())
        {
            if frame.evaluation().calls().is_empty() {
                continue;
            }
            let Some((call, ordinal)) = frame.source().root().call_argument() else { return Err(freeze("local-call-source-missing")) };
            let site = frame
                .source()
                .nodes()
                .first()
                .ok_or_else(|| freeze("local-call-source-missing"))?
                .site();
            let call_site = OwnedExprSiteV1::new(call.owner(), call.site().clone());
            let canonical =
                self.qualified_argument_expression_frame_v1(&call_site, *ordinal, site)?;
            if frame.source().owner() != owner || !std::rc::Rc::ptr_eq(frame, &canonical) {
                return Err(freeze("local-call-source-missing"));
            }
        }
        Ok(())
    }

    /// Test-only sole-exit shorthand — production resolves through
    /// `terminal_call_arguments_for_owner_at`.
    #[cfg(test)]
    pub(crate) fn terminal_call_arguments(
        &self,
    ) -> Option<&[crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1]> {
        self.call_source_completion()
            .map(|(_, terminal)| terminal.arguments())
    }

    /// Borrow the terminal Call seated at this exact exit site. A sibling
    /// exit's Call relation is never a substitute — the argument evidence is
    /// bound to its own `return` statement.
    pub(crate) fn terminal_call_arguments_for_owner_at(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Option<&[crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1]> {
        self.call_source_completion_for_owner_at(owner, site)
            .map(|(_, terminal)| terminal.arguments())
    }
}
