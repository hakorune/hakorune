//! Independent validation of emitted root Home exits.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    /// Validate the emitted root Home exits and record, for the owner,
    /// whether every explicit exit was matched. An exit or a whole owner the
    /// validation could not reach stays unconfirmed with its reason.
    pub(in super::super) fn validate_root_home_exit(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        let row = self.validate_root_home_exit_rows(owner, function, projection)?;
        self.exit_ownership_rows.borrow_mut().insert(owner, row);
        Ok(())
    }

    fn validate_root_home_exit_rows(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<Result<(), (Option<SourceStmtSiteV1>, &'static str)>, String> {
        self.validate_implicit_root_progress_v1(owner, function, projection)?;
        if !self.object_return_construction_ready_v1(owner)? {
            return Ok(Err((None, "object-return-construction-unready")));
        }
        let Some(completion) = self.completion_for_owner(owner) else {
            return Ok(Err((None, "root-completion-missing")));
        };
        let Some(flow) = completion.cleanup().root_flow() else {
            return Ok(Err((None, "root-home-flow-missing")));
        };
        if !self.root_home_flow_ready_v1(completion)? {
            return Ok(Err((None, "root-home-flow-unready")));
        }
        let mut unconfirmed = None;
        let exits = self.root_exits.borrow();
        for expected_exit in completion.explicit_sites() {
            let Some(exit_row) = self.normal_exit_projection_v1(owner, expected_exit)? else {
                return Err(format!("{}: owner={owner:?} exit={expected_exit:?} dispositions={} flow_exit={} terminal={:?}",
                    freeze("root-exit-source-missing"), self.normal_return_dispositions.is_some(),
                    flow.exit_row(expected_exit).is_some(), self.terminal_relation_for_owner_at(owner, expected_exit)));
            };
            let expected_homes = exit_row.homes();
            let progress = exits.get(&(owner, expected_exit.clone().into()));
            let (order, origins, bindings, entry) = match progress {
                Some(RootHomeExitProgress::Unavailable) => {
                    unconfirmed.get_or_insert((Some(expected_exit.clone()), "root-exit-unavailable"));
                    continue;
                }
                Some(RootHomeExitProgress::Emitted { order, origins, bindings, entry }) =>
                    (order, origins.as_slice(), bindings.as_slice(), entry),
                _ => return Err(freeze("root-exit-unconsumed")),
            };
            {
                if order.normal()
                    != origins
                        .iter()
                        .map(|row| row.origin.clone())
                        .collect::<Vec<_>>()
                {
                    return Err(freeze("root-exit-origin-order"));
                }
                self.validate_call_entry(
                    owner,
                    expected_exit,
                    function,
                    projection,
                    None,
                    &[],
                    entry,
                    bindings,
                )?;
                if projection
                    .is_some_and(|p| bindings.iter().any(|(id, _)| p.destination(*id).is_none()))
                {
                    return Err(freeze("root-cleanup-graph/residual-node"));
                }
                let mapped = projection.map(|p| p.bindings(bindings)).transpose()?;
                if let (RootHomeExitEntry::Plain { .. }, Some(projection), Some(mapped)) =
                    (entry, projection, mapped.as_ref())
                {
                    if let Some((entry, _)) = bindings.last() {
                        let borrowed = order
                            .borrowed_expression_fault_v1()
                            .map(|(fault, original)| {
                                Ok::<_, String>((
                                    projection.destination(fault).ok_or_else(|| {
                                        freeze("root-cleanup-graph/residual-node")
                                    })?,
                                    projection.bindings(original)?,
                                ))
                            })
                            .transpose()?;
                        self.with_function_geometry_v1(function, |geometry| super::super::root_cleanup_graph::validate_projected_ingress(
                            geometry,
                            mapped,
                            projection
                                .destination(*entry)
                                .expect("checked root mapping"),
                            borrowed
                                .as_ref()
                                .map(|(entry, rows)| (*entry, rows.as_slice())),
                        ))?;
                    }
                }
                // Read the original Normal Home slice. Its anchors must
                // also be present on this edge, independently of Fault Homes.
                let mut expected = RootHomeCleanupOrderV1::from_home_end_plans(
                    self,
                    &self.local_commits.borrow(),
                    expected_exit,
                    expected_homes,
                    expected_homes,
                )?
                .ok_or_else(|| freeze("root-home-end-unavailable"))?;
                self.complete_root_home_ends_v1(owner, &expected_exit.clone().into(), &mut expected)?;
                let expected = expected.normal();
                if origins.len() != expected.len() {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[root-home] origin-count exit={expected_exit:?} emitted={:?} expected={expected:?}",
                                origins.iter().map(|emitted| emitted.origin.subject()).collect::<Vec<_>>());
                    }
                    return Err(freeze("root-exit-origin-count"));
                }
                for (emitted, expected) in origins.iter().zip(expected) {
                    let check_home_operation = !matches!(
                        expected.subject(),
                        RootHomeReleaseSubjectV1::ArgumentMap { .. }
                            | RootHomeReleaseSubjectV1::TextCarrier(_)
                    );
                    if emitted.origin.subject() != expected.subject()
                        || (check_home_operation && emitted.origin.operation() != expected.operation())
                        || emitted.origin.exit() != expected_exit
                    {
                        return Err(freeze("root-exit-origin-drift"));
                    }
                    if !emitted
                        .origin
                        .operation()
                        .matches_instruction(&emitted.instruction)
                    {
                        return Err(freeze("root-exit-operation-drift"));
                    }
                    if bindings
                        .iter()
                        .filter(|(id, instruction)| {
                            *id == emitted.block && *instruction == emitted.instruction
                        })
                        .count()
                        != 1
                    {
                        return Err(freeze("root-exit-origin-binding-drift"));
                    }
                    let (actual_block, expected_instruction) = match projection {
                        Some(p) => p
                            .binding(emitted.block, &emitted.instruction)?
                            .ok_or_else(|| freeze("root-exit-origin-binding-drift"))?,
                        None => (emitted.block, emitted.instruction.clone()),
                    };
                    if !function.blocks.get(&actual_block).is_some_and(|block| {
                        block
                            .all_instructions()
                            .any(|actual| emitted.origin.operation().matches_instruction(actual))
                    }) {
                        return Err(freeze("root-exit-operation-drift"));
                    }
                    if !function.blocks.get(&actual_block).is_some_and(|block| {
                        block
                            .all_instructions()
                            .any(|actual| actual == &expected_instruction)
                    }) {
                        return Err(freeze("root-exit-origin-binding-drift"));
                    }
                }
                for (id, expected) in bindings {
                    if !super::super::physical_boundary::check_binding(
                        function, projection, *id, expected,
                    )? {
                        return Err(freeze("root-exit-binding-drift"));
                    }
                }
                order.validate_direct_entry(
                    self,
                    owner,
                    expected_exit,
                    entry,
                    bindings,
                    projection,
                )?;
                order.validate_null_return(entry, bindings, projection, projection)?;
                if let Some(producers) = self.validate_return_expression_producer_v1(
                    CallValidationContextV1::Lowering(self),
                    owner,
                    expected_exit,
                    order,
                    entry,
                    bindings,
                    projection,
                    projection,
                    Some(function),
                )? {
                    for producer in producers {
                        if !super::super::physical_boundary::check_binding(
                            function,
                            None,
                            producer.0,
                            &producer.1,
                        )? {
                            return Err(freeze("root-exit-binding-drift"));
                        }
                    }
                }
                if let Some(producer) = self.validate_received_return_producer_v1(
                    owner,
                    expected_exit,
                    entry,
                    bindings,
                    projection,
                    projection,
                )? {
                    // Projection precedes validate_complete's registration.
                    // Final collector checks mandatory membership after that
                    // existing owner has installed the recorded bindings.
                    if !super::super::physical_boundary::check_binding(
                        function,
                        None,
                        producer.0,
                        &producer.1,
                    )? {
                        return Err(freeze("received-return/producer-actual-drift"));
                    }
                }
                self.validate_fresh_return_producer_v1(
                    owner,
                    expected_exit,
                    entry,
                    bindings,
                    projection,
                    projection,
                    Some(function),
                )?;
                if let Some(projection) = projection {
                    self.with_function_geometry_v1(function, |geometry| super::super::root_cleanup_graph::validate_projected_exit_v1(
                        geometry, bindings, entry, order, projection, projection,
                        &self.planned_text_array_releases(owner),
                        &BodyFaultPath::projected(self, function, owner, Some(projection))?,
                    ))?;
                } else {
                    super::super::root_cleanup_graph::ordered_paths::validate(
                        function, bindings, entry, order, None,
                        &self.planned_text_array_releases(owner),
                        &BodyFaultPath::projected(self, function, owner, None)?,
                    )?;
                }
                let _ = mapped;
            }
        }
        if let (Some(projection), None) = (projection, &unconfirmed) {
            let expected = completion.explicit_sites().iter().cloned().map(RootHomeExitKeyV1::Explicit)
                .chain(completion.implicit_body_end().map(|_| RootHomeExitKeyV1::ImplicitBodyEnd));
            let mut returns = self.with_function_geometry_v1(function, |geometry| {
                geometry.reachable().iter().copied().filter(|block| {
                    matches!(function.blocks[block].terminator, Some(MirInstruction::Return { .. }))
                }).collect::<std::collections::HashSet<_>>()
            });
            let refuse = || freeze("root-exit-return-census");
            let emitted = exits.iter().filter(|((exit_owner, _), progress)| {
                *exit_owner == owner && matches!(progress, RootHomeExitProgress::Emitted { .. })
            }).count();
            let written = function.blocks.values().filter(|block| {
                matches!(block.terminator, Some(MirInstruction::Return { .. }))
            }).count();
            if emitted != returns.len() || written != returns.len() { return Err(refuse()); }
            for key in expected {
                let Some(RootHomeExitProgress::Emitted { bindings, .. }) = exits.get(&(owner, key)) else {
                    return Err(refuse());
                };
                let mut blocks = bindings.iter().filter_map(|(from, row)| {
                    matches!(row, MirInstruction::Return { .. }).then_some(*from)
                });
                let block = blocks.next().and_then(|from| projection.destination(from)).ok_or_else(refuse)?;
                if blocks.next().is_some() || !returns.remove(&block) { return Err(refuse()); }
            }
            if !returns.is_empty() { return Err(refuse()); }
        }
        Ok(unconfirmed.map_or(Ok(()), Err))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    /// Loop groups complete at the function's physical census. Other groups
    /// still need a matching emitted exit or a retained unavailable exit.
    pub(in crate::mir::normal_callable_semantic_package) fn local_call_bindings_consumed(
        &self,
    ) -> bool {
        let pending = self.root_local_call_bindings.borrow();
        let exits = self.root_exits.borrow();
        pending.iter().all(|(owner, groups)| {
            groups.iter().all(|group| {
                if group.source_loop_rc().is_some() {
                    return group.require_sealed_condition_v1().is_ok();
                }
                let site = group.site();
                let Some(completion) = self.completion_for_owner(*owner) else {
                    return false;
                };
                let Some(flow) = completion.cleanup().root_flow() else {
                    return false;
                };
                let expected = match self.expected_local_call_binding_sources(*owner) {
                    Ok(expected) => expected,
                    Err(_) => return false,
                };
                let Some(source) = expected.iter().find(|source| group.matches_source(source))
                else {
                    return false;
                };
                let exits_to_check = completion
                    .explicit_sites()
                    .iter()
                    .cloned()
                    .map(RootHomeExitKeyV1::Explicit)
                    .chain(
                        completion
                            .implicit_body_end()
                            .map(|_| RootHomeExitKeyV1::ImplicitBodyEnd),
                    )
                    .collect::<Vec<_>>();
                let consumed = exits_to_check.iter().any(|exit| {
                    let covers = flow
                        .exit_row_v1(exit)
                        .and_then(|row| row.ok())
                        .is_some_and(|row| source.covered_by(row));
                    if !covers {
                        return false;
                    }
                    match exits.get(&(*owner, exit.clone())) {
                        Some(RootHomeExitProgress::Emitted { entry, .. }) => entry
                            .local_call_groups()
                            .iter()
                            .any(|group| group.site() == site),
                        Some(RootHomeExitProgress::Unavailable)
                        | Some(RootHomeExitProgress::Finalized(_)) => true,
                        _ => false,
                    }
                });
                consumed
            })
        })
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in super::super) fn validate_root_cleanup_shape(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
    ) -> Result<(), String> {
        let exits = self.root_exits.borrow();
        for (key, progress) in exits.iter() {
            if key.0 != owner {
                continue;
            }
            let RootHomeExitProgress::Emitted {
                bindings,
                entry,
                order,
                ..
            } = progress
            else {
                continue;
            };
            super::super::root_cleanup_graph::ordered_paths::validate(
                function, bindings, entry, order, None,
                &self.planned_text_array_releases(owner),
                &BodyFaultPath::projected(self, function, owner, None)?,
            )?;
            self.with_function_geometry_v1(function, |geometry| super::super::root_cleanup_graph::ordered_structure::validate_original_with_wrapper(
                geometry,
                bindings,
                entry,
                order.ingress_result_for_entry(entry),
                &self.main_arguments_release_suffix_v1(owner, function)?,
                order.borrowed_expression_fault_v1(),
                &BodyFaultPath::projected(self, function, owner, None)?,
            ))?;
        }
        Ok(())
    }
}
