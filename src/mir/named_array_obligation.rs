//! Passive detection and physical correspondence for source Named Array obligations.
//! Metadata is never constructor authority; only the retained source handoff can
//! discharge it. Clone/refresh must preserve the detection rows.
use crate::mir::{
    ArrayElementWriteKind, ArrayWriteProducerKind, ArrayWriteSiteId, ConstructionTarget,
    MirFunction, MirInstruction, MirModule, ValueId,
};

/// Physical correspondence for the receiver's allocation. A same-function
/// `new ArrayBox()` binds by ValueId; a field-resident receiver binds to the
/// owning Box's `birth` provider recorded by source identity, never by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NamedArrayAllocationRefV1 {
    LocalValue(ValueId),
    FieldResidence {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        provider_caller: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        provider_site: crate::mir::resolved_semantics::SourceExprSiteV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedArrayWriteMarkerV1 {
    pub(crate) owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    pub(crate) allocation: NamedArrayAllocationRefV1,
    pub(crate) receiver: ValueId,
    pub(crate) argument: crate::mir::instruction::ArrayElementWriteValueV1,
    pub(crate) write: ArrayWriteSiteId,
}

impl NamedArrayWriteMarkerV1 {
    pub(crate) fn from_text_invoke(
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        allocation: NamedArrayAllocationRefV1,
        invoke: &MirInstruction,
    ) -> Option<Self> {
        use crate::mir::instruction::{ArrayElementWriteValueV1, InvokeOperation};
        let MirInstruction::Invoke {
            operation: InvokeOperation::ArrayElementWrite {
                site_id, receiver, value: value @ ArrayElementWriteValueV1::Text(_), ..
            }, ..
        } = invoke else { return None; };
        Some(Self { owner, allocation, receiver: *receiver, argument: value.clone(), write: *site_id })
    }

    /// Check the complete retained operation against the sole write at its site.
    pub(crate) fn validate_checked_invoke(
        &self,
        function: &MirFunction,
        invoke: &MirInstruction,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        errors: [&str; 5],
        reject: fn(&str) -> String,
    ) -> Result<(), String> {
        use crate::mir::instruction::InvokeOperation;
        let [missing, drift, operation, bare, cardinality] = errors;
        let MirInstruction::Invoke {
            operation: expected @ InvokeOperation::ArrayElementWrite { site_id, receiver, value, .. },
            ..
        } = invoke else { return Err(reject(missing)); };
        if self.owner != owner || self.write != *site_id || self.receiver != *receiver || &self.argument != value {
            return Err(reject(drift));
        }
        let mut found = 0;
        for row in function.blocks.values().flat_map(|block| block.all_instructions()) {
            match row {
                MirInstruction::Invoke {
                    operation: actual @ InvokeOperation::ArrayElementWrite { site_id: current, .. }, ..
                } if current == site_id => {
                    if actual != expected { return Err(reject(operation)); }
                    found += 1;
                }
                MirInstruction::ArrayElementWrite { site_id: current, .. } if current == site_id =>
                    return Err(reject(bare)),
                _ => {}
            }
        }
        if found != 1 { return Err(reject(cardinality)); }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedArrayReadMarkerV1 {
    pub(crate) owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    pub(crate) read: crate::mir::ArrayReadSiteId,
    pub(crate) receiver: ValueId,
    pub(crate) operation: crate::mir::instruction::ArrayReadOperationV1,
    pub(crate) dst: ValueId,
}

/// Whether any function records a named-array read or write obligation.
pub(crate) fn has_obligations(module: &MirModule) -> bool {
    module
        .functions
        .values().any(|function| (!function.metadata.named_array_write_obligations.is_empty() || !function.metadata.named_array_read_obligations.is_empty()))
}
pub(crate) fn reject_unretained_module(module: &MirModule) -> Result<(), String> {
    if has_obligations(module) { return Err(fault("retained-source-required")); }
    Ok(())
}

pub(crate) fn fault(reason: &str) -> String {
    format!("[freeze:contract][named-array/{reason}]")
}

/// Validate emitted identity only. This never issues source or backend authority.
pub(crate) fn validate_physical_marker(
    module: &MirModule,
    function: &MirFunction,
    marker: &NamedArrayWriteMarkerV1,
) -> Result<(), String> {
    let mut write_count = 0;
    for instruction in function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
    {
        if let MirInstruction::NewBox { dst, target, args } = instruction {
            if matches!(&marker.allocation, NamedArrayAllocationRefV1::LocalValue(allocation) if *dst == *allocation)
            {
                if !matches!(target, ConstructionTarget::Named(name) if name == "ArrayBox")
                    || !args.is_empty()
                {
                    return Err(fault("allocation-drift"));
                }
            }
        }
        if matches!(instruction, MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::ArrayElementWrite { site_id, .. }, ..
        } if *site_id == marker.write)
        {
            return Err(fault("checked-write-contract-unavailable"));
        }
        if let MirInstruction::ArrayElementWrite {
            site_id,
            dst,
            kind,
            producer,
            receiver,
            index,
            value,
        } = instruction
        {
            if *site_id == marker.write {
                if dst.is_some()
                    || *kind != ArrayElementWriteKind::Push
                    || *producer != ArrayWriteProducerKind::MethodCall
                    || index.is_some()
                    || *receiver != marker.receiver
                    || crate::mir::instruction::ArrayElementWriteValueV1::Scalar(*value) != marker.argument
                {
                    return Err(fault("write-drift"));
                }
                write_count += 1;
            }
        }
    }
    if write_count != 1 {
        return Err(fault("write-cardinality"));
    }
    validate_array_allocation(module, function, &marker.allocation)
}

pub(crate) fn validate_array_allocation(
    module: &MirModule, function: &MirFunction, allocation: &NamedArrayAllocationRefV1,
) -> Result<(), String> {
    match allocation {
        NamedArrayAllocationRefV1::LocalValue(allocation) => {
            let mut allocation_count = 0;
            for (block, body) in &function.blocks {
                for instruction in body.all_instructions() {
                    match instruction {
                        MirInstruction::NewBox { dst, target, args } if *dst == *allocation => {
                            if !matches!(target, ConstructionTarget::Named(name) if name == "ArrayBox")
                                || !args.is_empty()
                            {
                                return Err(fault("allocation-drift"));
                            }
                            allocation_count += 1;
                        }
                        MirInstruction::InvokeNormalResult { dst, invoke_block }
                            if *dst == *allocation =>
                        {
                            if !matches!(function.blocks.get(invoke_block).and_then(|origin| origin.terminator.as_ref()),
                                Some(MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::IntrinsicArrayNew { .. }, normal_landing, .. })
                                    if normal_landing == block)
                            {
                                return Err(fault("allocation-drift"));
                            }
                            allocation_count += 1;
                        }
                        _ => {}
                    }
                }
            }
            if allocation_count != 1 {
                return Err(fault("allocation-cardinality"));
            }
        }
        NamedArrayAllocationRefV1::FieldResidence {
            field,
            provider_caller,
            provider_site,
        } => {
            let definition = module
                .canonical_field_definition(*field)
                .ok_or_else(|| fault("provider-field-foreign"))?;
            // A declared field type must be exactly ArrayBox. An untyped
            // `init` field is proven below by the provider's bare `ArrayBox`
            // `NewBox` target instead.
            if definition
                .declared_type_name
                .as_deref()
                .is_some_and(|ty| ty != "ArrayBox")
            {
                return Err(fault("provider-field-type"));
            }
            let provider_symbol = module
                .canonical_callable_definition_symbol(provider_caller)
                .ok_or_else(|| fault("provider-symbol-missing"))?;
            let provider = module
                .functions
                .get(provider_symbol)
                .ok_or_else(|| fault("provider-function-missing"))?;
            let allocation = provider
                .metadata
                .named_array_field_allocations
                .get(provider_site)
                .ok_or_else(|| fault("provider-allocation-missing"))?;
            let mut allocation_count = 0;
            for (block_id, block) in &provider.blocks {
                for instruction in block.all_instructions() {
                    match instruction {
                        MirInstruction::NewBox { dst, target, args } if dst == allocation => {
                            if !matches!(target, ConstructionTarget::Named(name) if name == "ArrayBox")
                                || !args.is_empty()
                            {
                                return Err(fault("allocation-drift"));
                            }
                            allocation_count += 1;
                        }
                        MirInstruction::InvokeNormalResult { dst, invoke_block }
                            if dst == allocation =>
                        {
                            // The construction-store physical consumer emits
                            // the proven provider `new ArrayBox()` as the
                            // checked intrinsic; the landing result is the
                            // stored value. Only that exact pair counts.
                            let origin = provider.blocks.get(invoke_block).and_then(|origin| {
                                origin.terminator.as_ref()
                            });
                            if !matches!(
                                origin,
                                Some(MirInstruction::Invoke {
                                    operation:
                                        crate::mir::instruction::InvokeOperation::IntrinsicArrayNew { .. },
                                    ..
                                })
                            ) || invoke_block == block_id
                            {
                                return Err(fault("allocation-drift"));
                            }
                            allocation_count += 1;
                        }
                        _ => {}
                    }
                }
            }
            if allocation_count != 1 {
                return Err(fault("provider-allocation-cardinality"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "named_array_obligation_tests.rs"]
mod tests;
