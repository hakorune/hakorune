//! Independent expression terminal cleanup.
use super::*;

impl ExpressionPhysicalProjectionRefV1<'_> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_effective_root_v1(
        &self,
        value: ValueId,
        text: bool,
        materializes: bool,
        acquisition: Option<&[Binding; 2]>,
    ) -> Result<(), String> {
        let expected = match self.frame.root_class() {
            crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
                crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Bool) =>
                    EvaluatedExpressionValueV1::Bool(value),
            crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
                crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic) =>
                    EvaluatedExpressionValueV1::Operand(if self.frame.holds_carrier_root_v1() {
                        Operand::DynamicCarrier(value)
                    } else {
                        Operand::Dynamic(value)
                    }),
            crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
                crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::BoxReference) =>
                    EvaluatedExpressionValueV1::borrowed_reference_v1(value, self.frame.references().get(&0)
                        .ok_or_else(|| freeze("expression/reference-source-node"))?)?,
            _ if self.frame.is_text_constant_v1() => Operand::TextOperand(value).into(),
            _ => (if text { Operand::OwnedString(value) } else { Operand::NormalInteger(value) }).into(),
        };
        match acquisition {
            Some([invoke, normal]) if materializes && text => {
                let Some(Some(input)) = self.values.first() else {
                    return Err(freeze("rebind-expression/materialize-input"));
                };
                let input = input.as_operand()?;
                let snapshot = matches!(input, Operand::DynamicCarrier(_))
                    && self.frame.text_snapshot_root_v1().is_some_and(|node| {
                        self.values
                            .get(node)
                            .and_then(Option::as_ref)
                            .and_then(|value| value.as_operand().ok())
                            == Some(input)
                    });
                if !(input.is_text() || snapshot)
                    || !materialize_pair_matches(self.original, invoke, normal, value, Some(input))
                {
                    return Err(freeze("rebind-expression/materialize-result"));
                }
            }
            Some([invoke, normal]) if self.frame.materializes_dynamic_root_v1() && !materializes && !text => {
                let Some(Some(input)) = self.values.first() else {
                    return Err(freeze("expression/return-carrier-origin"));
                };
                let expected = input.owned_carrier_operand_v1(&self.frame)?;
                if !matches!(&invoke.1, MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicMaterializeBorrowed { operand }, normal_landing, ..
                } if *operand == expected && *normal_landing == normal.0)
                    || normal.1 != (MirInstruction::InvokeNormalResult { invoke_block: invoke.0, dst: value })
                    || !self.original.contains(invoke) || !self.original.contains(normal)
                {
                    return Err(freeze("expression/return-carrier-origin"));
                }
            }
            Some([invoke, normal]) if !materializes && !text
                && matches!(self.frame.root_class(),
                    crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
                        crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic)) =>
            {
                let Some(Some(input)) = self.values.first() else {
                    return Err(freeze("rebind-expression/purpose-result"));
                };
                let Operand::DynamicCarrier(carrier) = input.as_operand()? else {
                    return Err(freeze("rebind-expression/purpose-result"));
                };
                if !matches!(&invoke.1, MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicCarrierInteger { carrier: bound },
                    normal_landing, .. } if bound == carrier && *normal_landing == normal.0)
                    || normal.1 != (MirInstruction::InvokeNormalResult { invoke_block: invoke.0, dst: value })
                    || !self.original.contains(invoke) || !self.original.contains(normal)
                {
                    return Err(freeze("rebind-expression/purpose-result"));
                }
            }
            None if !materializes && self.values.first() == Some(&Some(expected)) => {}
            _ => return Err(freeze("rebind-expression/purpose-result")),
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit)
    fn validate_continuation_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::super::physical_boundary::FinishedBindings>,
        terminal: &Option<Binding>,
        continuation: &Option<Binding>,
        policy: ExpressionContinuationPolicyV1<'_, '_>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        let ExpressionContinuationPolicyV1 {
            entry, residence, inherited, defer_owned_argument, displaced, replaces_carrier,
            purpose_acquisition, forwarded_dynamic_carrier, mut normal_end_bindings,
        } = policy;
        if let Some(entry) = entry {
            self.validate_local_delimiters_v1(
                context, function, finishing, entry, terminal, continuation,
            )?;
        }
        let (Some(terminal), Some(continuation)) = (terminal, continuation) else {
            if terminal.is_some()
                || continuation.is_some()
                || residence.is_some()
                || defer_owned_argument
                || displaced.is_some()
                || purpose_acquisition.is_some()
                || forwarded_dynamic_carrier.is_some()
            {
                return Err(freeze("expression/inline-delimiter-drift"));
            }
            return self.validate_original_scope(
                context,
                function,
                &std::collections::BTreeSet::new(),
                &None,
                terminal,
                continuation,
                &self.ordered_bindings_in_context(context)?,
                finishing,
            );
        };
        if self.inline_range.is_some()
            || !context
                .ledger()
                .expression_requires_fault_frame_v1(self.frame)?
        {
            return Err(freeze("expression/inline-delimiter-drift"));
        }
        let text_arrays = context.ledger().planned_text_array_releases(self.frame.source().owner());
        let ledger = context.ledger();
        let fault_exit = BodyFaultPath::projected(ledger, function, self.frame.source().owner(), finishing)?;
        use super::super::super::root_cleanup_graph::ordered_paths as paths;
        self.validate_source(context)?;
        self.validate_reference_dependencies(context, function, finishing)?;
        let mapped = |original: &Binding| match finishing {
            Some(projection) => projection.binding(original.0, &original.1)?.ok_or_else(|| {
                format!(
                    "{} owner={:?} source={:?} original={original:?}",
                    freeze("print-expression/required-producer-removed"),
                    self.frame.source().owner(),
                    self.frame.source().root().expression_site()
                )
            }),
            None => Ok(original.clone()),
        };
        for read in self.path_reads {
            for original in read.original_copy_dependencies_v1()? {
                let actual = match finishing {
                    Some(projection) => projection.relation_binding(function, original)?,
                    None => Some(original.clone()),
                };
                if let Some((block, instruction)) = actual {
                    if !super::super::super::physical_boundary::check_binding(
                        function,
                        None,
                        block,
                        &instruction,
                    )? {
                        return Err(freeze("print-expression/path-copy-missing"));
                    }
                }
            }
        }
        for (_, node) in self
            .frame
            .source()
            .nodes()
            .iter()
            .enumerate()
            .filter(|(node, _)| self.node_selected(*node))
        {
            for original in ledger.checked_field_copy_dependencies_v1(
                &OwnedExprSiteV1::new(self.frame.source().owner(), node.site().clone()),
                context,
            )? {
                let actual = match finishing {
                    Some(projection) => projection.relation_binding(function, &original)?,
                    None => Some(original),
                };
                if let Some((block, instruction)) = actual {
                    if !super::super::super::physical_boundary::check_binding(
                        function,
                        None,
                        block,
                        &instruction,
                    )? {
                        return Err(freeze("print-expression/field-copy-missing"));
                    }
                }
            }
        }
        let mut original_order = self.ordered_bindings_in_context(context)?;
        if let Some(pair) = purpose_acquisition {
            original_order.extend(pair.iter().cloned());
        }
        let (normal, fault_frame) = match &terminal.1 {
            MirInstruction::Invoke { operation, fault_frame, .. } => {
                if !matches!(operation, InvokeOperation::ArrayElementWrite { kind: crate::mir::ArrayElementWriteKind::LiteralAppend, .. }) {
                    original_order.push(terminal.clone());
                }
                let (_, current) = mapped(terminal)?;
                let MirInstruction::Invoke { normal_landing, .. } = current else {
                    return Err(freeze("expression/terminal-invoke"));
                };
                (normal_landing, *fault_frame)
            }
            MirInstruction::Jump {
                target,
                edge_args: None,
            } => {
                let frame = self
                    .original
                    .iter()
                    .find_map(|(_, row)| match row {
                        MirInstruction::FaultFrameEnter { dst, .. } => Some(*dst),
                        _ => None,
                    })
                    .ok_or_else(|| freeze("expression/local-fault-frame"))?;
                let normal = match finishing {
                    Some(projection) => projection
                        .destination(*target)
                        .ok_or_else(|| freeze("expression/local-normal-target"))?,
                    None => *target,
                };
                (normal, frame)
            }
            _ => return Err(freeze("expression/terminal-shape")),
        };
        if let Some(install) = residence {
            original_order.push(install.clone());
        }
        let mut ordered = Vec::new();
        for original in &original_order {
            let current = match finishing {
                Some(boundary)
                    if matches!(
                        original.1,
                        MirInstruction::Jump {
                            edge_args: None,
                            ..
                        }
                    ) =>
                {
                    boundary.structural_jump_binding(
                        function,
                        original,
                        context.is_finalized(),
                    )?
                }
                Some(boundary) if original.1.dst_value().is_some() => {
                    boundary.relation_binding(function, original)?
                }
                _ => Some(mapped(original)?),
            };
            if let Some(current) = current {
                ordered.push(current);
            }
        }
        let frame = self.require_unique(
            |row| matches!(row, MirInstruction::FaultFrameEnter { dst, .. } if *dst == fault_frame),
        )?;
        let expected_mode = if ledger.root_owner() == Some(self.frame.source().owner()) {
            crate::mir::instruction::FaultFrameMode::RootOwned
        } else {
            crate::mir::instruction::FaultFrameMode::Borrowed
        };
        if !matches!(frame.1, MirInstruction::FaultFrameEnter { mode, .. } if mode == expected_mode)
        {
            return Err(freeze("print-expression/frame-mode"));
        }
        let mut homes = inherited
            .map(|prefix| prefix.for_argument(self.frame))
            .transpose()?
            .unwrap_or_default();
        let inherited_steps = homes.len() + self.fault_prefix.map_or(0, <[_]>::len);
        let end_site = self
            .frame
            .ownership_v1()
            .last_site()
            .cloned()
            .unwrap_or_else(|| {
                OwnedExprSiteV1::new(
                    self.frame.source().owner(),
                    self.frame.source().nodes()[0].site().clone(),
                )
            });
        let current = inherited
            .map(|prefix| prefix.homes_after_site_v1(&end_site, self.frame.ownership_v1().end()))
            .transpose()?
            .unwrap_or_else(|| self.frame.ownership_v1().end());
        homes.extend(ledger.expression_home_unwind_at_v1(
            self.frame,
            current,
            self.fault_prefix,
        )?);
        let (mut live, mut covered) = self.validate_acquisition_paths_v1(
            context,
            function,
            finishing,
            &ordered,
            &homes,
            fault_frame,
            inherited,
        )?;
        if self.root_fault.is_some() {
            if !ledger.expression_root_cleanup_v1(self.frame)?.is_some()
                || !live.is_empty()
                || residence.is_some()
                || defer_owned_argument
                || displaced.is_some()
                || purpose_acquisition.is_some()
                || forwarded_dynamic_carrier.is_some()
            {
                return Err(freeze("expression/residence-original-pair"));
            }
        }
        if let Some((carrier, _)) = forwarded_dynamic_carrier {
            if live.pop() != Some(ExpressionOwnedTemporaryV1::DynamicCarrier(carrier)) {
                return Err(freeze("dynamic-expression/local-handoff-order"));
            }
        }
        if defer_owned_argument {
            let original_root = self
                .values
                .first()
                .and_then(Option::as_ref)
                .map(|value| value.as_operand())
                .transpose()?;
            let root = purpose_acquisition
                .and_then(|pair| pair[1].1.dst_value())
                .or_else(|| match original_root {
                    Some(Operand::OwnedString(value)) => Some(*value),
                    _ => None,
                })
                .ok_or_else(|| freeze("argument-expression/deferred-root"))?;
            if residence.is_some() || (purpose_acquisition.is_none() && self.frame.owned_text_root_node_v1().is_none())
                || !live.last().is_some_and(|temporary| temporary.is_string(root))
                || !matches!(self.frame.source().root(),
                    crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { .. }
                    | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::NewArgument { .. }
                    | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { .. }) {
                return Err(freeze("argument-expression/deferred-source-acquisition"));
            }
        }
        let installed = if let Some(original) = residence {
            let MirInstruction::StringResidenceInstall {
                value,
                replaces,
                returning: false,
            } = original.1
            else {
                return Err(freeze("expression/residence-install-shape"));
            };
            let expected_previous = match displaced {
                Some(HomeCleanupActionV1::Invoke(InvokeOperation::String(
                    crate::mir::instruction::StringInvokeOperation::End { value }
                    | crate::mir::instruction::StringInvokeOperation::EndIfOwned { value },
                ))) => Some(*value),
                // A replaced carrier is no String residence; only its End runs.
                Some(HomeCleanupActionV1::Invoke(InvokeOperation::DynamicCarrierEnd { .. }))
                    if replaces_carrier => None,
                Some(_) => return Err(freeze("expression/residence-replacement-kind")),
                None => None,
            };
            let original_root = self
                .values
                .first()
                .and_then(Option::as_ref)
                .map(|value| value.as_operand().cloned())
                .transpose()?;
            let effective = purpose_acquisition
                .and_then(|pair| pair[1].1.dst_value())
                .map(Operand::OwnedString)
                .or(original_root);
            if replaces != expected_previous
                || effective != Some(Operand::OwnedString(value))
                || live.pop() != Some(ExpressionOwnedTemporaryV1::String(value))
            {
                return Err(freeze("expression/residence-original-root"));
            }
            let actual = mapped(original)?;
            if !super::super::super::physical_boundary::check_binding(
                function, None, actual.0, &actual.1,
            )? {
                return Err(freeze("expression/residence-install-missing"));
            }
            Some(value)
        } else {
            None
        };
        let mut full: Vec<_> = live
            .iter()
            .rev()
            .copied()
            .map(|temporary| temporary.end_operation().into())
            .chain(installed.map(|value| ExpressionOwnedTemporaryV1::String(value).end_operation().into()))
            .chain(homes.iter().cloned())
            .collect();
        let mut private_steps = live.len() + usize::from(installed.is_some()) + inherited_steps;
        use crate::mir::instruction::{ArrayElementWriteValueV1 as ArrayValue, StringInvokeOperand};
        if let MirInstruction::Invoke {
            operation: InvokeOperation::ArrayElementWrite { kind, value, .. }, ..
        } = &terminal.1 {
            let literal = *kind == crate::mir::ArrayElementWriteKind::LiteralAppend;
            if literal || matches!(value, ArrayValue::Text(_)) {
                let (origin, MirInstruction::Invoke { fault_landing, .. }) = mapped(terminal)? else {
                    return Err(freeze("array-append/text-invoke-missing"));
                };
                if literal {
                    if let ArrayValue::Text(StringInvokeOperand::OwnedString(value)) = value {
                        let end = ExpressionOwnedTemporaryV1::String(*value).end_operation().into();
                        if !full.contains(&end) {
                            return Err(freeze("owned-array-literal-append-drift"));
                        }
                    }
                    covered.extend(paths::check_array_fault(
                        function, fault_landing, fault_frame, None, &full, finishing.is_some(), &fault_exit.from_invoke(origin).with_private_steps(private_steps),
                    )?);
                } else {
                    covered.extend(paths::pending_operations(
                        function, fault_landing, &full, Some(fault_frame), &fault_exit.from_invoke(origin).with_private_steps(private_steps),
                    )?);
                }
            }
        }
        let mut normal_indices: Vec<_> = if defer_owned_argument {
            Vec::new()
        } else {
            (0..live.len()).collect()
        };
        if let Some((carrier, CarrierHandoffV1::Pending)) = forwarded_dynamic_carrier {
            full.insert(0, InvokeOperation::DynamicCarrierEnd { carrier }.into());
            private_steps += 1;
            normal_indices.iter_mut().for_each(|index| *index += 1);
        }
        let dynamic_replacement = match forwarded_dynamic_carrier {
            Some((carrier, CarrierHandoffV1::Rebind)) => Some(carrier),
            _ => None,
        };
        if let Some(carrier) = dynamic_replacement {
            full.insert(normal_indices.len(), InvokeOperation::DynamicCarrierEnd { carrier }.into());
            private_steps += 1;
        }
        let (normal_ends, residuals, residual_private) = expected_terminal_cleanup(
            full,
            normal_indices,
            displaced,
            private_steps,
            residence.is_some() || dynamic_replacement.is_some() || replaces_carrier
                || self.frame.is_text_constant_v1() && live.is_empty(),
        )?;
        let stop = match finishing {
            Some(projection) => projection
                .destination(continuation.0)
                .ok_or_else(|| freeze("print-expression/continuation-removed"))?,
            None => continuation.0,
        };
        covered.extend(paths::validate_to_continuation_v2(
            function, normal, stop, &normal_ends, &residuals, Some(fault_frame),
            &mut |_, operation| Ok(operation.clone()), &text_arrays, &fault_exit.with_residual_private_steps(residual_private),
            &mut |_, block, operation| {
                if !matches!(operation, HomeCleanupActionV1::Invoke(_) | HomeCleanupActionV1::GuardedInvoke { .. }) {
                    return Err(freeze("expression/normal-cleanup-kind"));
                }
                if let Some(bindings) = normal_end_bindings.as_deref_mut() {
                    let instruction = paths::terminal(function, block)?;
                    let HomeCleanupActionV1::Invoke(expected) = operation else {
                        return Err(freeze("expression/normal-cleanup-kind"));
                    };
                    if !matches!(instruction, MirInstruction::Invoke { operation, .. } if operation == expected) {
                        return Err(freeze("expression/normal-cleanup-kind"));
                    }
                    bindings.push((block, instruction.clone()));
                }
                Ok(true)
            },
            Some("print-expression/continue-path"),
        )?);
        // No recorded effect can hide behind a valid named source operation.
        for original in self.original {
            if matches!(
                original.1,
                MirInstruction::Invoke {
                    operation: InvokeOperation::String(_)
                        | InvokeOperation::Call { .. }
                        | InvokeOperation::FieldGet { .. }
                        | InvokeOperation::Map(
                            crate::mir::instruction::MapInvokeOperation::FieldHas { .. }
                        ),
                    ..
                }
            ) {
                let actual = mapped(original)?;
                if !covered.contains(&actual.0) {
                    return Err(freeze("print-expression/unowned-operation"));
                }
            }
        }
        let actual_frame = mapped(frame)?;
        if !super::super::super::physical_boundary::check_binding(
            function,
            None,
            actual_frame.0,
            &actual_frame.1,
        )? {
            return Err(freeze("print-expression/frame-definition"));
        }
        normal_order(function, &ordered)?;
        Ok(covered)
    }
}


/// Derive the obligations from the acquired temporaries, the prospective
/// residence and the source-ordered Homes, independently of the emitter.
fn expected_terminal_cleanup(
    full: Vec<HomeCleanupActionV1>,
    mut normal_indices: Vec<usize>,
    displaced: Option<&HomeCleanupActionV1>,
    private_steps: usize,
    replacement_installed: bool,
) -> Result<(Vec<HomeCleanupActionV1>, Vec<Vec<HomeCleanupActionV1>>, Vec<usize>), String> {
    let moving = displaced.map(HomeCleanupActionV1::used_values).unwrap_or_default();
    let cutoff = HomeCleanupActionV1::settled_suffix(&full, private_steps, &moving);
    if let Some(old) = displaced {
        let mut old_slots = full.iter().enumerate().filter(|(_, action)| *action == old);
        let old_slot = old_slots.next().ok_or_else(|| freeze("rebind-expression/old-home-missing"))?.0;
        if !replacement_installed || old_slots.next().is_some() || normal_indices.contains(&old_slot) {
            return Err(freeze("rebind-expression/old-home-duplicate"));
        }

        // The RHS Ends precede the old End. If one fails, the prospective
        // replacement stays ahead of the still-unattempted source Homes.
        if normal_indices.last().is_some_and(|last| *last >= old_slot) {
            return Err(freeze("rebind-expression/old-home-order"));
        }
        normal_indices.push(old_slot);
    }

    let mut attempted = vec![false; full.len()];
    let normal = normal_indices.iter().map(|&index| full[index].clone()).collect();
    let mut residual_private = Vec::new();
    let residuals = normal_indices.into_iter().map(|index| {
        attempted[index] = true;
        residual_private.push(attempted[..cutoff].iter().filter(|attempted| !**attempted).count());
        full.iter().zip(&attempted).filter(|(_, attempted)| !**attempted)
            .map(|(action, _)| action.clone()).collect()
    }).collect();
    Ok((normal, residuals, residual_private))
}


#[cfg(test)]
#[path = "expression_terminal_cleanup_tests.rs"]
mod tests;
