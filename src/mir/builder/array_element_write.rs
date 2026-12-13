use super::{MirBuilder, ValueId};
use crate::mir::{
    ArrayElementWriteKind, ArrayReadSiteId, ArrayWriteProducerKind, ArrayWriteSiteId,
    MirInstruction, MirType,
};

/// Physical write observation from the sole Array write emitter.
/// This carries no source, receiver class or borrowed-value permission.
#[derive(Debug)]
pub(in crate::mir) struct CompletedArrayElementWriteV1 {
    site: ArrayWriteSiteId,
    original: (crate::mir::BasicBlockId, MirInstruction),
}
impl CompletedArrayElementWriteV1 {
    pub(in crate::mir) fn site(&self) -> ArrayWriteSiteId { self.site }
    pub(in crate::mir) fn original(&self) -> &(crate::mir::BasicBlockId, MirInstruction) { &self.original }
}

impl MirBuilder {
    /// Unified and BoxCall entrypoints lend the same known Array method to
    /// one selector. Physical operands and observation operands stay distinct
    /// because the existing LocalSSA materialization can change their ids.
    pub(in crate::mir::builder) fn try_emit_known_array_method_call_v1(
        &mut self,
        dst: Option<ValueId>,
        receiver: ValueId,
        args: &[ValueId],
        observed_callee: &crate::mir::Callee,
        observed_args: &[ValueId],
        observation: Option<&mut Option<CompletedArrayElementWriteV1>>,
    ) -> Result<
        Option<crate::mir::builder::calls::unified_emitter::UnifiedCallAlternateRouteV1>,
        String,
    > {
        use crate::mir::builder::calls::unified_emitter::UnifiedCallAlternateRouteV1 as Route;
        let crate::mir::Callee::Method {
            box_name,
            method,
            receiver: Some(_),
            ..
        } = observed_callee
        else {
            return Ok(None);
        };
        if box_name != "ArrayBox" {
            return Ok(None);
        }
        if self.try_emit_known_array_method_write_call_v1(
            dst,
            receiver,
            method,
            args,
            observed_callee,
            observed_args,
            observation,
        )? {
            return Ok(Some(Route::KnownArrayWrite));
        }
        if self.try_emit_known_array_method_read(dst, receiver, method, args)? {
            return Ok(Some(Route::KnownArrayRead));
        }
        Ok(None)
    }

    /// Raw and Plan calls join the same three original children to the sole
    /// Array writer observation. No physical value grants source permission.
    pub(in crate::mir::builder) fn complete_borrowed_array_set_v1(
        &mut self, ledger: &crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1,
        source: crate::mir::normal_callable_semantic_package::BorrowedArraySetSourceLoanV1,
        children: [ValueId; 3], write: CompletedArrayElementWriteV1,
    ) -> Result<(), String> {
        let MirInstruction::ArrayElementWrite { receiver, index: Some(index), value, .. } = write.original().1
            else { return Err("[freeze:contract][borrowed-set/write-shape]".into()) };
        let function = self.function_state.current_function.as_ref()
            .ok_or("[freeze:contract][borrowed-set/function-missing]")?;
        let correspondence = &mut self.function_state.local_ssa_correspondence;
        let mut relations = Vec::new();
        for (child, operand) in children.into_iter().zip([receiver, index, value]) {
            let relation = correspondence.loan(function, child, operand)
                .ok_or("[freeze:contract][borrowed-set/operand-relation]")?;
            correspondence.require_member(&relation)?;
            relations.push(relation);
        }
        ledger.record_borrowed_array_set_v1(source, write, relations.try_into()
                .map_err(|_| "[freeze:contract][borrowed-set/operand-cardinality]")?, function)
    }

    pub(super) fn emit_array_element_write(
        &mut self,
        dst: Option<ValueId>,
        kind: ArrayElementWriteKind,
        producer: ArrayWriteProducerKind,
        receiver: ValueId,
        index: Option<ValueId>,
        value: ValueId,
    ) -> Result<ArrayWriteSiteId, String> {
        self.emit_array_element_write_recorded_v1(dst, kind, producer, receiver, index, value)
            .map(|completed| completed.site())
    }

    pub(in crate::mir::builder) fn emit_array_element_write_recorded_v1(
        &mut self, dst: Option<ValueId>, kind: ArrayElementWriteKind,
        producer: ArrayWriteProducerKind, receiver: ValueId, index: Option<ValueId>, value: ValueId,
    ) -> Result<CompletedArrayElementWriteV1, String> {
        let site_id = self.next_array_write_site_id();
        let instruction = crate::mir::array_element_write::instruction(
            site_id, dst, kind, producer, receiver, index, value,
        )?;
        let block = self.function_state.current_block.ok_or("No current basic block")?;
        let original = (block, instruction.clone());
        self.emit_instruction(instruction)?;
        if let Some(dst) = dst {
            self.function_state
                .type_ctx
                .value_types
                .insert(dst, MirType::Void);
            if let Some(function) = self.function_state.current_function.as_mut() {
                function.metadata.value_types.insert(dst, MirType::Void);
            }
        }
        Ok(CompletedArrayElementWriteV1 { site: site_id, original })
    }

    /// The known write's emission, metadata observation and optional receipt
    /// commit are shared by all call fronts; each retains its receiver proof.
    pub(in crate::mir::builder) fn try_emit_known_array_method_write_call_v1(
        &mut self,
        dst: Option<ValueId>,
        receiver: ValueId,
        method: &str,
        args: &[ValueId],
        observed_callee: &crate::mir::Callee,
        observed_args: &[ValueId],
        observation: Option<&mut Option<CompletedArrayElementWriteV1>>,
    ) -> Result<bool, String> {
        if let Some(completed) =
            self.try_emit_known_array_method_write_recorded_v1(dst, receiver, method, args)?
        {
            crate::mir::builder::types::array_element::observe_array_write_call(
                self,
                observed_callee,
                observed_args,
            );
            if let Some(observation) = observation {
                if observation.is_some() {
                    return Err("[freeze:contract][array-write/duplicate-observation]".into());
                }
                *observation = Some(completed);
            }
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::mir::builder) fn try_emit_known_array_method_write_recorded_v1(
        &mut self, dst: Option<ValueId>, receiver: ValueId, method: &str, args: &[ValueId],
    ) -> Result<Option<CompletedArrayElementWriteV1>, String> {
        let Some(method_id) =
            hakorune_runtime::boxes::array::ArrayMethodId::from_name_and_arity(method, args.len())
        else {
            return Ok(None);
        };
        let (kind, index, value) = match method_id {
            hakorune_runtime::boxes::array::ArrayMethodId::Push => {
                (ArrayElementWriteKind::Push, None, args[0])
            }
            hakorune_runtime::boxes::array::ArrayMethodId::Set => {
                (ArrayElementWriteKind::Set, Some(args[0]), args[1])
            }
            hakorune_runtime::boxes::array::ArrayMethodId::Insert => {
                (ArrayElementWriteKind::Insert, Some(args[0]), args[1])
            }
            _ => return Ok(None),
        };
        let completed = self.emit_array_element_write_recorded_v1(
            dst,
            kind,
            ArrayWriteProducerKind::MethodCall,
            receiver,
            index,
            value,
        )?;
        Ok(Some(completed))
    }

    pub(in crate::mir::builder) fn emit_checked_field_array_read_v1(&mut self, recipe: &crate::mir::normal_callable_semantic_package::FieldArrayReadRecipeV1, receiver: ValueId, operation: crate::mir::instruction::ArrayReadOperationV1, dst: ValueId) -> Result<ArrayReadSiteId, String> {
        if !recipe.accepts_operation(operation) || operation.used_values().any(|index|
            self.function_state.type_ctx.value_types.get(&index) != Some(&MirType::Integer)) {
            return Err(crate::mir::named_array_obligation::fault("read-index-type"));
        }
        let read = self.emit_array_read(Some(dst), receiver, operation)?;
        self.function_state.type_ctx.value_types.insert(dst, MirType::Integer);
        let function = self.function_state.current_function.as_mut().ok_or_else(|| crate::mir::named_array_obligation::fault("read-function-missing"))?;
        function.metadata.value_types.insert(dst, MirType::Integer);
        function.metadata.named_array_read_obligations.push(crate::mir::named_array_obligation::NamedArrayReadMarkerV1 { owner: recipe.owner(), read, receiver, operation, dst });
        Ok(read)
    }

    pub(in crate::mir::builder) fn emit_array_count_v1(
        &mut self,
        receiver: ValueId,
        dst: ValueId,
    ) -> Result<ArrayReadSiteId, String> {
        let operation = crate::mir::instruction::ArrayReadOperationV1::Count;
        let site = self.emit_array_read(Some(dst), receiver, operation)?;
        self.function_state.type_ctx.value_types.insert(dst, MirType::Integer);
        let function = self.function_state.current_function.as_mut().ok_or_else(|| crate::mir::named_array_obligation::fault("read-function-missing"))?;
        function.metadata.value_types.insert(dst, MirType::Integer);
        Ok(site)
    }

    pub(in crate::mir::builder) fn emit_recorded_array_count_v1(
        &mut self,
        block: crate::mir::BasicBlockId,
        receiver: ValueId,
        dst: ValueId,
    ) -> Result<(crate::mir::BasicBlockId, MirInstruction), String> {
        let site_id = self.emit_array_count_v1(receiver, dst)?;
        Ok((block, MirInstruction::ArrayRead {
            site_id,
            dst: Some(dst),
            receiver,
            operation: crate::mir::instruction::ArrayReadOperationV1::Count,
        }))
    }

    /// Count, then End, one acquired Text-key snapshot; the Integer result is the only survivor.
    pub(in crate::mir::builder) fn emit_checked_keys_count_v1(&mut self, keys: ValueId) -> Result<ValueId, String> {
        let dst = self.next_value_id();
        self.emit_array_count_v1(keys, dst)?;
        self.emit_instruction(MirInstruction::ArrayResidenceRelease { value: keys })?;
        Ok(dst)
    }

    pub(super) fn emit_array_element_read(
        &mut self,
        dst: Option<ValueId>,
        receiver: ValueId,
        index: ValueId,
    ) -> Result<ArrayReadSiteId, String> {
        self.emit_array_read(dst, receiver, crate::mir::instruction::ArrayReadOperationV1::Element { index })
    }

    fn emit_array_read(&mut self, dst: Option<ValueId>, receiver: ValueId,
        operation: crate::mir::instruction::ArrayReadOperationV1,
    ) -> Result<ArrayReadSiteId, String> {
        let site_id = self.next_array_read_site_id();
        self.emit_instruction(MirInstruction::ArrayRead {
            site_id,
            dst,
            receiver,
            operation,
        })?;
        if let Some(dst) = dst {
            self.function_state
                .type_ctx
                .value_types
                .insert(dst, MirType::Unknown);
            if let Some(function) = self.function_state.current_function.as_mut() {
                function.metadata.value_types.insert(dst, MirType::Unknown);
            }
        }
        Ok(site_id)
    }

    /// `ArrayBox.get/1` on a receiver whose `Callee::Method` already proved
    /// `ArrayBox` — the caller gates the box name; this arm only checks the
    /// method identity, the same contract the write arm keeps.
    pub(super) fn try_emit_known_array_method_read(
        &mut self,
        dst: Option<ValueId>,
        receiver: ValueId,
        method: &str,
        args: &[ValueId],
    ) -> Result<bool, String> {
        if hakorune_runtime::boxes::array::ArrayMethodId::from_name_and_arity(method, args.len())
            != Some(hakorune_runtime::boxes::array::ArrayMethodId::Get)
        {
            return Ok(false);
        }
        self.emit_array_element_read(dst, receiver, args[0])?;
        Ok(true)
    }

    pub(super) fn next_array_read_site_id(&self) -> ArrayReadSiteId {
        let next = self
            .function_state
            .current_function
            .as_ref()
            .into_iter()
            .flat_map(|function| function.blocks.values())
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                MirInstruction::ArrayRead { site_id, .. } => Some(site_id.0),
                _ => None,
            })
            .max()
            .map_or(0, |site| site.saturating_add(1));
        ArrayReadSiteId::new(next)
    }

    pub(super) fn next_array_write_site_id(&self) -> ArrayWriteSiteId {
        let next = self
            .function_state
            .current_function
            .as_ref()
            .into_iter()
            .flat_map(|function| function.blocks.values())
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                MirInstruction::ArrayElementWrite { site_id, .. }
                | MirInstruction::Invoke {
                    operation:
                        crate::mir::instruction::InvokeOperation::ArrayElementWrite { site_id, .. },
                    ..
                } => Some(site_id.0),
                _ => None,
            })
            .max()
            .map_or(0, |site| site.saturating_add(1));
        ArrayWriteSiteId::new(next)
    }
}

#[cfg(test)]
#[path = "array_element_write_tests.rs"]
mod tests;
