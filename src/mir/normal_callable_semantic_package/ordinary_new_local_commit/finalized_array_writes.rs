//! Every checked Array write of a finished function, bound to its original
//! source record. The write's kind comes from that record: the physical row
//! and the physical admission read this one list.
use super::*;
use crate::mir::normal_callable_semantic_package::EmittedNamedArrayRequirementV1;
use crate::mir::{ArrayElementWriteKind, ArrayWriteProducerKind};

/// One finished checked Array write and the kind its source record issued.
#[derive(Debug, Clone)]
pub(in crate::mir) struct FinishedArrayWriteV1 {
    pub(in crate::mir) binding: Binding,
    pub(in crate::mir) kind: ArrayElementWriteKind,
    pub(in crate::mir) producer: ArrayWriteProducerKind,
}

impl FinalizedRootSourceHandoffV1 {
    /// Pushes, an Array literal's LiteralAppends, and indexed Set and Insert
    /// writes of `function`, each through its own finished source record.
    pub(in crate::mir) fn finished_array_writes_v1(
        &self, module: &crate::mir::MirModule, function: &MirFunction,
        arrays: &[EmittedNamedArrayRequirementV1],
    ) -> Result<Vec<FinishedArrayWriteV1>, String> {
        let row = |kind, producer| move |binding| FinishedArrayWriteV1 { binding, kind, producer };
        let mut writes: Vec<_> = self.finished_named_array_appends_v1(module, function, arrays)?
            .into_iter().map(row(ArrayElementWriteKind::Push, ArrayWriteProducerKind::MethodCall)).collect();
        writes.extend(self.finished_array_literal_appends_v1(module, function)?
            .into_iter().map(row(ArrayElementWriteKind::LiteralAppend, ArrayWriteProducerKind::Literal)));
        Ok(writes)
    }
}

impl FinalizedRootSourceHandoffV1 {
    /// The finalized coordinates of every checked Array literal's
    /// LiteralAppends in `function`, through its owner's finished projection.
    fn finished_array_literal_appends_v1(
        &self, module: &crate::mir::MirModule, function: &MirFunction,
    ) -> Result<Vec<Binding>, String> {
        if !module.functions.get(&function.signature.name).is_some_and(|stored| std::ptr::eq(stored, function)) {
            return Err(freeze("finished-literal-append/function-membership"));
        }
        let mut result = Vec::new();
        let originals: Vec<_> = self.ledger.local_commits.borrow().values().filter_map(|commit| match commit {
            super::LocalCommitV1::OwnedArray(row) => Some((row.owner(), row.literal_append_originals())),
            _ => None,
        }).flat_map(|(owner, rows)| rows.into_iter().map(move |row| (owner, row))).collect();
        for (owner, original) in originals {
            self.ledger.with_finished_projection(owner, |symbol, projection| {
                if symbol != function.signature.name { return Ok(()); }
                let finished = projection.required_binding(&original, || freeze("finished-literal-append/invoke-removed"))?;
                let count = function.blocks.iter().flat_map(|(block, body)|
                    body.all_instructions().map(move |row| (*block, row)))
                    .filter(|(block, row)| *block == finished.0 && **row == finished.1).count();
                if count != 1 || result.contains(&finished) {
                    return Err(freeze("finished-literal-append/invoke-membership"));
                }
                result.push(finished);
                Ok(())
            })?;
        }
        Ok(result)
    }

    /// Borrow original Push packets through the finalized group and its Array
    /// emission. Neither opcode shape nor a symbol selects the packet.
    fn finished_named_array_appends_v1(
        &self, module: &crate::mir::MirModule, function: &MirFunction,
        arrays: &[EmittedNamedArrayRequirementV1],
    ) -> Result<Vec<Binding>, String> {
        if !module.functions.get(&function.signature.name).is_some_and(|stored| std::ptr::eq(stored, function)) {
            return Err(freeze("finished-field-append/function-membership"));
        }
        let mut result = Vec::new();
        for (owner, groups) in &self.local_calls {
            let groups = super::RootLifecyclePrefixBindingGroupV1::snapshot_tree_v2(groups);
            if !groups.iter().any(|group| {
                group.field_array_append().is_some()
                    || group
                        .owned_array_append()
                        .is_some_and(|packet| packet.source().value_evaluation_v1().is_some())
            }) {
                continue;
            }
            self.ledger.with_finished_projection(*owner, |symbol, projection| {
                if symbol != function.signature.name { return Ok(()); }
                for group in groups {
                    let field = group.field_array_append();
                    let local = group.owned_array_append().filter(|packet| packet.source().value_evaluation_v1().is_some());
                    let (site, original) = match (field, local) {
                        (Some(packet), None) => (packet.source().site(), packet.invoke_binding()),
                        (None, Some(packet)) => (packet.source().site(), packet.invoke_binding()),
                        (None, None) => continue,
                        _ => return Err(freeze("finished-field-append/source-owner")),
                    };
                    group.require_sealed_condition_v1()?;
                    if site.owner() != *owner || group.site() != site {
                        return Err(freeze("finished-field-append/source-owner"));
                    }
                    group.validate_recorded_in_context(CallValidationContextV1::Finalized(self), function, Some(projection))?;
                    let mut emissions = arrays.iter().filter(|row| matches!(row,
                        EmittedNamedArrayRequirementV1::Write(write)
                            if field.is_some_and(|packet| write.borrows_append_source_v1(packet.source())
                                && write.borrows_checked_field_append_v1(packet))
                                || local.is_some_and(|packet| write.borrows_checked_local_append_v1(packet))));
                    if local.is_some_and(|packet| !packet.source().requires_text_marker_v1()) {
                        if emissions.next().is_some() {
                            return Err(freeze("finished-field-append/residence-membership"));
                        }
                    } else {
                        let emitted = emissions.next().ok_or_else(|| freeze("finished-field-append/residence-missing"))?;
                        if emissions.next().is_some() || emitted.owner() != *owner || emitted.validate(module)? != symbol {
                            return Err(freeze("finished-field-append/residence-membership"));
                        }
                    }
                    // Invoke has no dst: use its canonical block/landing
                    // projection, then require exact retained census and one
                    // final coordinate. Scalar relations use relation_binding.
                    let finished = projection.required_binding(&original, || freeze("finished-field-append/invoke-removed"))?;
                    let count = function.blocks.iter().flat_map(|(block, body)|
                        body.all_instructions().map(move |row| (*block, row)))
                        .filter(|(block, row)| *block == finished.0 && **row == finished.1).count();
                    if count != 1 || projection.recorded().iter().filter(|row| **row == finished).count() != 1
                        || result.contains(&finished)
                    { return Err(freeze("finished-field-append/invoke-membership")); }
                    result.push(finished);
                }
                Ok(())
            })?;
        }
        Ok(result)
    }
}

