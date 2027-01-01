//! Checked emission on the existing local-field row and original Call packet.
use super::*;
use crate::mir::builder::ExactLexicalReadV1;
use crate::mir::instruction::InvokeOperation;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1;
type Binding = (BasicBlockId, MirInstruction);
type Finished = super::local_commit::physical_boundary::FinishedBindings;

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn field_read_branch_points_v1(&self, owner: FunctionOwnerIdV1)
        -> Result<Vec<Rc<crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1>>, String> {
        let mut points = Vec::new();
        for (_, row) in self.local_field_reads.rows().iter().filter(|(site, _)| site.owner() == owner) {
            if let LocalReadProgress::CheckedEmitted { read: Some(read), .. } | LocalReadProgress::Emitted { read: Some(read), .. } = &row.progress {
                if let Some(point) = read.binding_observation_v2().source_read_branch_v1()? {
                    if !points.iter().any(|old| Rc::ptr_eq(old, &point)) { points.push(point); }
                }
            }
        }
        Ok(points)
    }
    /// Recheck the source handle and the exact Borrow/Normal pair retained by
    /// the same checked read. A different clone cannot replace its support.
    fn shared_field_base_v1(
        &self, site: &OwnedExprSiteV1, row: &LocalFieldRead,
        cleanup: &CheckedFieldReadCleanupV1,
    ) -> Result<Option<ValueId>, String> {
        let Some(support) = row.source().shared_support_v1() else { return Ok(None); };
        let requirement = self.source_field_requirement_v1(site)?
            .ok_or_else(|| fault("shared-field/cleanup-missing"))?;
        let normal_prefix = match cleanup {
            CheckedFieldReadCleanupV1::SourceHomes { requirement: original, normal_prefix, .. } => {
                if original != requirement { return Err(fault("shared-field/requirement-drift")); }
                normal_prefix
            },
            CheckedFieldReadCleanupV1::EnclosingExpression { normal_prefix } => normal_prefix,
        };
        if requirement.request().shared_support.as_ref() != Some(support) || requirement.request().site != *site {
            return Err(fault("shared-field/requirement-drift"));
        }
        let (descriptor, handle, _) = self.prepare_shared_clone_handle_v1(row.receiver(), &support.0, requirement.prior_homes())?;
        let mut invokes = normal_prefix.iter().filter_map(|(block, instruction)| match instruction {
            MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::Shared(
                crate::mir::instruction::SharedInvokeOperation::Borrow { descriptor: actual, handle: source }),
                fault_frame, normal_landing, fault_landing } if actual == &descriptor && *source == handle && normal_landing != fault_landing =>
                Some((*block, *normal_landing, *fault_landing, *fault_frame)),
            _ => None,
        });
        let (origin, landing, fault_landing, fault_frame) = invokes.next().ok_or_else(|| fault("shared-field/borrow-missing"))?;
        if invokes.next().is_some() { return Err(fault("shared-field/borrow-duplicate")); }
        let mut results = normal_prefix.iter().filter_map(|(block, instruction)| match instruction {
            MirInstruction::InvokeNormalResult { invoke_block, dst } if *invoke_block == origin && *block == landing => Some(*dst),
            _ => None,
        });
        let value = results.next().ok_or_else(|| fault("shared-field/borrow-result-missing"))?;
        if results.next().is_some() { return Err(fault("shared-field/borrow-result-duplicate")); }
        match &row.progress {
            LocalReadProgress::Taken { base, .. } if *base == handle => {},
            LocalReadProgress::CheckedEmitted { read: Some(read), invoke, .. }
                if read.value_for(site.owner(), row.receiver_site().node(), row.receiver()).ok() == Some(handle)
                    && invoke.0 == landing
                    && matches!(&invoke.1, MirInstruction::Invoke { fault_landing: field_fault, fault_frame: field_frame, .. }
                        if *field_fault == fault_landing && *field_frame == fault_frame) => {},
            _ => return Err(fault("shared-field/support-drift")),
        }
        Ok(Some(value))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn validate_nullable_field_operation_v1(
        &self, loan: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionOperationLoanV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<(), String> {
        let (_, _, request) = loan.nullable_field_null_v1().ok_or_else(|| fault("required-source-read-drift"))?;
        let required = self.source_field_requirement_v1(&request.site)?.ok_or_else(|| fault("required-source-loan-missing"))?;
        let rows = self.local_field_reads.rows();
        let row = rows.get(&request.site).ok_or_else(|| fault("required-source-read-missing"))?;
        if !Rc::ptr_eq(required.plan(), loan.source()) || required.request() != request
            || !matches!(row.source().result(), crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::BorrowedObject(_)) {
            return Err(fault("required-source-read-drift"));
        }
        self.recheck_local_field_source_v1(&request.site, row, context)
    }
    pub(in crate::mir) fn local_field_requires_exact_receiver_v1(&self, site: &OwnedExprSiteV1) -> bool {
        self.local_field_reads.rows().get(site).is_some_and(|row| row.source().requires_exact_receiver_v1())
    }

    pub(in crate::mir) fn expression_requires_fault_frame_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    ) -> Result<bool, String> {
        use crate::mir::resolved_value_profile::{
            expression_plan::ExpressionPlanRootV1 as Root,
            expression_root::StatementExpressionRoleV1 as Role,
        };
        let source = frame.source();
        let root = source.root();
        use crate::mir::resolved_semantics::home_new_prefix::{
            NamedArrayHomeObservationV1 as Array, TerminalReturnedSourceV1,
        };
        let flow = self.completion_for_owner(source.owner())
            .and_then(|completion| completion.cleanup().root_flow());
        let same_body = |evaluation: &_| std::ptr::eq(evaluation, frame);
        let plan = flow.and_then(|flow| flow.expression_plans().iter()
            .find(|plan| plan.evaluation().is_some_and(same_body)));
        let initialization = plan.and_then(|plan| plan.initializer_frame());
        let rebind = plan.and_then(|plan| plan.rebind_frame());
        let argument = plan.and_then(|plan| plan.argument_frame());
        let print = plan.and_then(|plan| plan.print_frame());
        let return_operation = matches!(root, Root::Statement { role: Role::ReturnValue, .. })
            && !matches!(self.return_value_preparation_v1(frame), ReturnValuePreparationV1::None);
        let checked_container_use = root.call_argument_at(0).is_some()
            && (flow.is_some_and(|flow| {
                flow.maps().iter().filter_map(|row| row.field_key_v1()).any(same_body)
                    || flow.named_arrays().iter().any(|row| match row {
                        Array::Append { value_evaluation: Some(original), .. } => same_body(original),
                        Array::FieldTextAppend(original) => same_body(original.evaluation()),
                        _ => false,
                    })
            }) || matches!(self.terminal_relation_for_owner_at(source.owner(), root.statement()),
                Some(TerminalRelationV1::Value(value))
                    if matches!(value.returned(), TerminalReturnedSourceV1::StoredMapGet { key, .. }
                        if same_body(key))));
        let replaced_home = if let Some(rebind) = rebind {
            self.lexical_rebind_displaced_end_v2(rebind)?.is_some()
        } else {
            false
        };
        // The aggregate consumer executes the checked append or New/Birth
        // in the same construction graph as its evaluated inputs.
        let checked_construction = matches!(root, Root::ArrayElement { .. } | Root::NewArgument { .. });
        let sink_requires_frame = return_operation || replaced_home || checked_container_use
            || checked_construction
            || print.is_some_and(|print| !print.is_discard())
            || initialization.is_some_and(|binding| binding.materializes_root() || binding.checks_text_destination_v1())
            || rebind.is_some_and(|binding| binding.materializes_root())
            || argument.is_some_and(|value| value.materializes_root())
            || plan.and_then(|plan| plan.field_write_rhs()).is_some_and(|rhs| rhs.materializes_text_v1());
        // The process root may own a separate exit/cleanup graph.
        let process_exit_requires_frame = self.root_owner().is_none_or(|owner| owner == source.owner())
            && initialization.is_none()
            && self.expression_root_cleanup_v1(frame)?.is_none();
        let consumer_frame_free_proved = !sink_requires_frame && !process_exit_requires_frame;
        let rows = self.local_field_reads.rows();
        Ok(frame.requires_fault_frame_v1(consumer_frame_free_proved, |site| rows.get(site)
            .map(|row| row.source().requires_checked_field_read_v1())))
    }

    /// Lend the emitted value for the exact already-issued scalar local field
    /// read: the plain read's row, or the Normal result of a checked read,
    /// whose invoke and Normal pair is corroborated in the caller's context.
    /// This is a source dependency lookup; it cannot create or consume
    /// another field read.
    pub(in crate::mir) fn local_scalar_field_read_emission_v1(
        &self,
        site: &OwnedExprSiteV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<Option<Binding>, String> {
        let rows = self.local_field_reads.rows();
        let Some(row) = rows.get(site) else {
            return Ok(None);
        };
        if row.source().result()
            != &crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Scalar
        {
            return Ok(None);
        }
        if matches!(row.progress, LocalReadProgress::CheckedEmitted { .. }) {
            drop(rows);
            let [_, normal] = self.checked_field_pair_v1(site, context)?
                .ok_or_else(|| fault("scalar/emission-missing"))?;
            return Ok(Some(normal));
        }
        self.recheck_local_field_source_v1(site, row, CallValidationContextV1::Lowering(self))?;
        let LocalReadProgress::Emitted {
            block,
            instruction,
            source,
            ..
        } = &row.progress
        else {
            return Err(fault("scalar/emission-missing"));
        };
        if !Rc::ptr_eq(source, &row.source()) || !source.corroborates_instruction(instruction) {
            return Err(fault("scalar/emission-source-drift"));
        }
        Ok(Some((*block, instruction.clone())))
    }

    pub(super) fn record_checked_local_field_read_v1(
        &self, site: &OwnedExprSiteV1, source: &Rc<LocalFieldReadSourceV1>,
        read: Option<Rc<ExactLexicalReadV1>>, invoke: Binding, normal: Binding,
        cleanup: CheckedFieldReadCleanupV1,
    ) -> Result<(), String> {
        let rows = self.local_field_reads.rows();
        let row = rows.get(site).ok_or_else(|| fault("received/read-missing"))?;
        let LocalReadProgress::Taken { source: taken, base } = &row.progress else { return Err(fault("received/emission-source")); };
        let field_base = self.shared_field_base_v1(site, row, &cleanup)?.unwrap_or(*base);
        if !source.requires_checked_field_read_v1() || !Rc::ptr_eq(source, &row.source())
            || !Rc::ptr_eq(taken, source) || read.as_ref().is_some_and(|read| read.source_value().2 != *base)
            || !matches!(&invoke.1, MirInstruction::Invoke { operation, .. } if source.matches_checked_operation_v1(operation, field_base)) {
            return Err(fault("received/emission-source"));
        }
        self.recheck_local_field_source_v1(site, row, CallValidationContextV1::Lowering(self))?;
        drop(rows);
        let mut row = self.local_field_reads.row_mut(site).ok_or_else(|| fault("received/read-missing"))?;
        row.progress = LocalReadProgress::CheckedEmitted { source: Rc::clone(source), invoke, normal, read, cleanup };
        drop(row);
        self.checked_field_pair_v1(site, CallValidationContextV1::Lowering(self))?
            .ok_or_else(|| fault("received/emission-missing"))?;
        Ok(())
    }

    pub(in crate::mir) fn checked_field_pair_v1(
        &self, site: &OwnedExprSiteV1, context: CallValidationContextV1<'_>,
    ) -> Result<Option<[Binding; 2]>, String> {
        context.require_ledger(self)?;
        let rows = self.local_field_reads.rows();
        let Some(row) = rows.get(site) else { return Ok(None); };
        if !row.source().requires_checked_field_read_v1() { return Ok(None); }
        self.recheck_local_field_source_v1(site, row, context)?;
        let LocalReadProgress::CheckedEmitted { source, invoke, normal, read, cleanup } = &row.progress
            else { return Err(fault("received/unconsumed-read")); };
        if !Rc::ptr_eq(source, &row.source()) { return Err(fault("received/descriptor-drift")); }
        let base = if let Some(base) = self.shared_field_base_v1(site, row, cleanup)? {
            base
        } else if let Some(path) = source.statement_path().filter(|path| path.requires_checked_scalar_v1()) {
            if read.is_some() { return Err(fault("received/nested-lexical-read")); }
            let parent = path.checked_parent_v1().ok_or_else(|| fault("received/nested-parent"))?;
            let plan = self.source_field_requirement_v1(site)?.ok_or_else(|| fault("received/expression-source-missing"))?.plan();
            let bindings = self.expression_field_read_bindings_v1(&parent, plan, context)?;
            match bindings.last().map(|row| &row.1) {
                Some(MirInstruction::ObjectFieldGet { dst, .. } | MirInstruction::InvokeNormalResult { dst, .. }) => *dst,
                _ => return Err(fault("received/nested-parent-result")),
            }
        } else {
            read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?
                .value_for(site.owner(), row.receiver_site().node(), row.receiver())
                .map_err(|issue| format!("{}: {issue}", fault("received/exact-read")))?
        };
        if !matches!((&invoke.1, &normal.1),
            (MirInstruction::Invoke { operation, normal_landing, fault_landing, .. },
             MirInstruction::InvokeNormalResult { invoke_block, dst })
                if source.matches_checked_operation_v1(operation, base) && *invoke_block == invoke.0
                    && *normal_landing == normal.0 && normal_landing != fault_landing && *dst != base)
        { return Err(fault("received/invoke-normal-drift")); }
        if let Some(view) = row.source().received.as_ref().and_then(|received| received.borrowed_read_v1()) {
            let value = context.declared_value_read_v1(view, read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?)?.0;
            if value != base { return Err(fault("received/source-drift")); }
        } else if let Some(received) = &row.source().received { context.with_taken_packet_v1(received.target()?.call_site(), |packet| {
            let original = packet.original_row()?;
            if original.source_target() != received.target()? { return Err(fault("received/packet-source")); }
            let value = if received.mixed().is_some() {
                self.corroborate_mixed_call_using_v1(original, context)?;
                let observation = self.mixed_call_source_v1(original.call_site())
                    .ok_or_else(|| fault("received/mixed-observation"))?;
                if original.source_target().mixed_local_source() != received.mixed() { return Err(fault("received/mixed-packet")); }
                packet.value_in_context_v1(site.owner(), observation.arguments(), context)?
            } else {
                let original = self.borrowed_object_call_packet_v1(original)?;
                if Some(original.result()) != received.object_result_kind_v1() { return Err(fault("received/object-packet")); }
                packet.value_in_context_v1(site.owner(), original.arguments(), context)?
            };
            read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?.loan_forwarded_copies(row.receiver(), value)?;
            Ok(())
        })?; }
        Ok(Some([invoke.clone(), normal.clone()]))
    }

    pub(in crate::mir) fn expression_field_read_bindings_v1(
        &self, site: &OwnedExprSiteV1, plan: &Rc<ExpressionSourcePlanV1>, context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        let required = self.source_field_requirement_v1(site)?
            .ok_or_else(|| fault("expression-source-requirement-missing"))?;
        if !Rc::ptr_eq(required.plan(), plan) { return Err(fault("expression-source-plan")); }
        match self.checked_field_pair_v1(site, context)? {
            Some(pair) => {
                let mut rows = self.checked_field_normal_prefix_v1(site)?;
                rows.extend(pair);
                Ok(rows)
            },
            None => self.expression_field_read_emission_v1(site, plan, context).map(|binding| vec![binding]),
        }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn checked_field_copy_dependencies_v1(
        &self, site: &OwnedExprSiteV1, context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        if self.checked_field_pair_v1(site, context)?.is_none() {
            let rows = self.local_field_reads.rows();
            let Some(row) = rows.get(site) else { return Ok(Vec::new()); };
            let LocalReadProgress::Emitted { instruction, read, .. } = &row.progress else { return Ok(Vec::new()); };
            let Some(read) = read else {
                return if row.numeric_source().is_some() || row.source().requires_exact_receiver_v1() {
                    Err(fault("received/exact-read-missing"))
                } else { Ok(Vec::new()) };
            };
            self.recheck_local_field_source_v1(site, row, context)?;
            let base = read.value_for(site.owner(), row.receiver_site().node(), row.receiver()).map_err(|issue| issue.to_string())?;
            if !row.source().corroborates_instruction(instruction)
                || !matches!(instruction, MirInstruction::ObjectFieldGet { base: actual, .. } | MirInstruction::FieldGet { base: actual, .. } if *actual == base) {
                return Err(fault("received/source-drift"));
            }
            return read.original_copy_dependencies_v1().map(<[_]>::to_vec);
        }
        let rows = self.local_field_reads.rows();
        let row = rows.get(site).ok_or_else(|| fault("received/read-missing"))?;
        let LocalReadProgress::CheckedEmitted { read, .. } = &row.progress else { return Err(fault("received/emission-missing")); };
        if row.source().statement_path().is_some() { return Ok(Vec::new()); }
        let Some(received) = row.source().received.as_ref() else {
            // checked_field_pair replays the same complete numeric/source loan
            // and exact lexical receiver. A direct Self read has no Call result.
            if row.numeric_source().is_none() && row.source().owned_ready.is_none() && row.source().shared_support_v1().is_none() && !matches!(row.source().result(),
                crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::BorrowedObject(_)
                    | crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Text(_)) {
                return Err(fault("received/source-missing"));
            }
            return read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?
                .original_copy_dependencies_v1().map(<[_]>::to_vec);
        };
        if let Some(view) = received.borrowed_read_v1() {
            let read = read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?;
            context.declared_value_read_v1(view, read)?;
            return read.original_copy_dependencies_v1().map(<[_]>::to_vec);
        }
        context.with_taken_packet_v1(received.target()?.call_site(), |packet| {
            let normal = packet.outer_bindings()?.1;
            let MirInstruction::InvokeNormalResult { dst, .. } = normal.1 else { return Err(fault("received/packet-normal")); };
            read.as_ref().ok_or_else(|| fault("received/exact-read-missing"))?.loan_forwarded_copies(row.receiver(), dst).map(<[_]>::to_vec)
        })
    }
    /// Existing received field demand selects full Call validation; this does
    /// not manufacture a borrowed-formal incoming row or executable arguments.
    pub(in crate::mir::normal_callable_semantic_package) fn has_received_field_packet_source_v1(
        &self, target: &super::super::lexical_instance_call::LexicalInstanceCallSourceTargetV1,
    ) -> Result<bool, String> {
        let rows = self.local_field_reads.rows();
        let mut demanded = false;
        for (site, row) in rows.iter() {
            let Some(received) = row.source().received_root_source_v1() else { continue };
            if received.mixed().is_some() || !received.targets_v1().any(|original| original.call_site() == target.call_site()) { continue; }
            let requirement = self.source_field_requirement_v1(site)?
                .ok_or_else(|| fault("received/expression-source-missing"))?;
            let ingress = self.borrowed_formal_source.as_ref().ok_or_else(|| fault("received/ingress-missing"))?
                .as_ref().map_err(Clone::clone)?;
            received.recheck_issuing_target_v1(&self.callable_result_classes, ingress, target, requirement.request())?;
            if row.receiver() != requirement.request().receiver || row.home() != requirement.request().home
                || *row.receiver_site() != requirement.request().receiver_site { return Err(fault("received/packet-read-drift")); }
            demanded = true;
        }
        Ok(demanded)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn has_checked_field_reads_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.local_field_reads.rows().iter().any(|(site, row)| site.owner() == owner && row.source().requires_checked_field_read_v1())

    }

    pub(in crate::mir) fn checked_field_read_owners_v1(&self) -> BTreeSet<FunctionOwnerIdV1> {
        self.local_field_reads.rows().iter()
            .filter(|(_, row)| row.source().requires_checked_field_read_v1())
            .map(|(site, _)| site.owner())
            .collect()
    }

    pub(in crate::mir::normal_callable_semantic_package) fn checked_local_field_sites_v1(&self, owner: FunctionOwnerIdV1) -> Vec<OwnedExprSiteV1> {
        self.local_field_reads.rows().iter()
            .filter(|(site, row)| site.owner() == owner && row.source().requires_checked_field_read_v1())
            .map(|(site, _)| site.clone()).collect()
    }

    /// Every checked read and Normal result must be the same original row after
    /// finishing. Instruction shape alone never creates source membership.
    pub(in crate::mir::normal_callable_semantic_package) fn validate_checked_field_census_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction, context: CallValidationContextV1<'_>,
        finishing: Option<&Finished>,
        mut project: impl FnMut(&Binding) -> Result<Option<Binding>, String>,
    ) -> Result<Vec<Binding>, String> {
        let sites: Vec<_> = self.local_field_reads.rows().iter()
            .filter(|(site, row)| site.owner() == owner && row.source().requires_checked_field_read_v1())
            .map(|(site, _)| site.clone()).collect();
        let mut expected = Vec::new();
        for site in sites {
            self.validate_checked_field_cleanup_v1(&site, function, context, finishing, &mut project)?;
            let prefix = self.checked_field_normal_prefix_v1(&site)?;
            let borrow_origins: Vec<_> = prefix.iter().filter_map(|(block, instruction)| matches!(instruction,
                MirInstruction::Invoke { operation: InvokeOperation::Shared(crate::mir::instruction::SharedInvokeOperation::Borrow { .. }), .. })
                .then_some(*block)).collect();
            for binding in prefix.iter().filter(|(_, instruction)| matches!(instruction,
                MirInstruction::Invoke { operation: InvokeOperation::Shared(crate::mir::instruction::SharedInvokeOperation::Borrow { .. }), .. })
                || matches!(instruction, MirInstruction::InvokeNormalResult { invoke_block, .. } if borrow_origins.contains(invoke_block))) {
                let mapped = project(binding)?.ok_or_else(|| fault("shared-field/finished-binding-missing"))?;
                if expected.contains(&mapped) { return Err(fault("shared-field/duplicate-binding")); }
                expected.push(mapped);
            }
            let pair = self.checked_field_pair_v1(&site, context)?.ok_or_else(|| fault("received/pair-missing"))?;
            {
                let rows = self.local_field_reads.rows();
                let row = &rows[&site];
                if let Some(view) = row.source().received.as_ref().and_then(|source| source.borrowed_read_v1()) {
                    let LocalReadProgress::CheckedEmitted { read: Some(read), .. } = &row.progress
                        else { return Err(fault("received/exact-read-missing")); };
                    context.validate_declared_value_transport_v1(view, read.binding_observation_v2(), function, finishing)?;
                }
                if let Some((loan, exclusion)) = row.source().received.as_ref().and_then(|source| source.borrowed_guard()) {
                    let LocalReadProgress::CheckedEmitted { read: Some(read), .. } = &row.progress
                        else { return Err(fault("received/exact-read-missing")); };
                    context.validate_nullable_nonnull_read_v1(
                        &crate::mir::resolved_semantics::home_new_prefix::NullableResultReferenceV1::DeclaredFrom(loan.clone()),
                        exclusion, read, function, finishing, &pair[0])?;
                }
            }
            for binding in pair {
                let mapped = project(&binding)?.ok_or_else(|| fault("received/finished-binding-missing"))?;
                if expected.contains(&mapped) { return Err(fault("received/duplicate-binding")); }
                expected.push(mapped);
            }
        }

        let published = expected.clone();
        // Nonnullable stored-call receiver reads have a different original
        // owner. This census owns only its retained checked-read receipts;
        // the independent module image still demands every field read.
        let owns_invoke = |block, row: &MirInstruction| match row {
            MirInstruction::Invoke { operation: InvokeOperation::FieldGet { .. }
                | InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::FieldMaterialize { .. })
                | InvokeOperation::ObjectFieldBorrow { nullable: true, .. }
                | InvokeOperation::Shared(crate::mir::instruction::SharedInvokeOperation::Borrow { .. }), .. } => true,
            MirInstruction::Invoke { operation: InvokeOperation::ObjectFieldBorrow { nullable: false, .. }, .. } =>
                published.contains(&(block, row.clone())),
            _ => false,
        };
        for (block, body) in &function.blocks {
            for row in body.all_instructions() {
                let checked = owns_invoke(*block, row)
                    || matches!(row, MirInstruction::InvokeNormalResult { invoke_block, .. }
                        if function.blocks.get(invoke_block).and_then(|body| body.terminator.as_ref())
                            .is_some_and(|invoke| owns_invoke(*invoke_block, invoke)));
                if !checked { continue; }
                let index = expected.iter().position(|binding| binding == &(*block, row.clone()))
                    .ok_or_else(|| fault("received/unowned-or-drifted-read"))?;
                expected.swap_remove(index);
            }
        }
        if !expected.is_empty() { return Err(fault("received/finished-read-missing")); }
        Ok(published)
    }

}

// Raw and checked reads share the same source-to-physical census owner.
impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn validate_field_reads(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.validate_field_reads_with_projection_v1(owner, function, CallValidationContextV1::Lowering(self), None, |binding| Ok(Some(binding.clone())), |(_, copy)| {
            if function.blocks.values().flat_map(|block| block.all_instructions()).filter(|i| *i == copy).count() != 1 {
                return Err(fault("alias/finished-copy-missing-or-duplicate"));
            }
            Ok(())
        })
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn validate_field_reads_with_projection_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction, context: CallValidationContextV1<'_>,
        finishing: Option<&Finished>,
        mut project: impl FnMut(&(BasicBlockId, MirInstruction)) -> Result<Option<(BasicBlockId, MirInstruction)>, String>,
        mut project_copy: impl FnMut(&(BasicBlockId, MirInstruction)) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut expected = Vec::new();
        let stored_receivers = self.stored_terminal_receiver_reads_v1(owner)?;
        expected.extend(
            stored_receivers
                .iter()
                // Checked stored receivers retain their Invoke/Normal/Fault
                // proof in the original Call packet, outside this raw census.
                .filter(|(_, instruction)| matches!(instruction, MirInstruction::ObjectFieldGet { .. }))
                .map(|(block, instruction)| (*block, instruction)),
        );

        let argument_reads = self.argument_field_reads.rows();
        for (site, row) in argument_reads.iter() {
            if site.owner() != owner || matches!(row.progress, Progress::Released) {
                continue;
            }
            let Progress::Emitted(block, instruction) = &row.progress else {
                return Err(fault("unconsumed-read"));
            };
            expected.push((*block, instruction));
        }
        let local_reads = self.local_field_reads.rows();
        // One checked source loan lives only for this immutable validation.
        // Each row still rechecks its own path/descriptor and physical relation.
        let result = self.validate_result_path_fields_present_v1(owner, &local_reads)?;
        if let Some(flow) = self.completion_for_owner(owner).and_then(|completion| completion.cleanup().root_flow()) {
            for field in flow.source_expression_fields() {
                let site = &field.request().site;
                if site.owner() != owner { return Err(fault("foreign-source-requirement")); }
                let row = local_reads.get(site).ok_or_else(|| fault("required-source-read-missing"))?;
                self.recheck_local_field_source_using_v1(site, row, context, ||
                    self.recheck_result_path_field_using_result_v1(site, row, context, result.as_ref()))?;
            }
        }
        for (site, row) in local_reads.iter() {
            if site.owner() != owner { continue; }
            self.recheck_local_field_source_using_v1(site, row, context, ||
                self.recheck_result_path_field_using_result_v1(site, row, context, result.as_ref()))?;
            if matches!(row.progress, LocalReadProgress::CheckedEmitted { .. }) { continue; }
            let LocalReadProgress::Emitted { block, instruction, source, .. } = &row.progress else {
                return Err(fault("unconsumed-read"));
            };
            if !Rc::ptr_eq(&row.source(), source)
                || !source.corroborates_instruction(instruction)
            {
                return Err(fault("source-descriptor-drift"));
            }
            if let Some(local) = &row.local { local.validate_function(row, &mut project_copy)?; }
            expected.push((*block, instruction));
        }
        let array_destinations: BTreeSet<_> = expected.iter().filter_map(|(_, instruction)| match instruction {
            MirInstruction::FieldGet { dst, .. } => Some(*dst), _ => None,
        }).collect();
        for block in function.blocks.values() {
            for actual in block
                .all_instructions()
                .filter(|i| matches!(i, MirInstruction::ObjectFieldGet { .. } | MirInstruction::FieldGet { .. }))
            {
                // Finishing may contract the read's block into a surviving
                // neighbour; dst/base/field identity is the provenance, the
                // boundary's sequence check owns positional drift.
                if matches!(actual, MirInstruction::FieldGet { dst, .. } if !array_destinations.contains(dst)) { continue; }
                let index = expected
                    .iter()
                    .position(|(_, inst)| *inst == actual)
                    .ok_or_else(|| fault("unowned-or-drifted-read"))?;
                expected.swap_remove(index);
            }
        }
        if !expected.is_empty() {
            return Err(fault("missing-emission"));
        }
        self.validate_owned_ready_reads_v1(owner, function, context, &mut project)?;
        self.validate_checked_field_census_v1(owner, function,
            context, finishing, project)
            .map(|_| ())
    }
}
