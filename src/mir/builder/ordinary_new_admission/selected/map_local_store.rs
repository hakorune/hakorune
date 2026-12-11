//! One checked Text-key store on a named-local Map, emitted from its
//! sealed store entry with the same checked key/install/outcome operations the
//! constructing literal uses. The Map value is the constructing emission's own.
use super::map::{invoke, record_literal};
use super::*;
use crate::mir::instruction::{CountedBoxInvokeOperation, CountedBoxTargetV1, MapInvokeOperation as Map, MapValueKind};
use crate::mir::resolved_semantics::home_new_prefix::{
    MapLocalStoreV1, MapValueSource, SourceScalarKind,
};
use crate::mir::resolved_semantics::OwnedExprSiteV1;

pub(in crate::mir::builder) fn emit(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    store: &MapLocalStoreV1,
    map_site: &OwnedExprSiteV1,
) -> Result<(), String> {
    if state.owner() != store.call().owner() {
        return Err(freeze("map-store-owner"));
    }
    let entry = store.entry();
    // The original receiver read is consumed here, so the Map value is the
    // local's own value and must be the one the construction emitted.
    let (receiver, binding) = store.receiver();
    let (_, _, map) = state
        .take_exact_lexical_read(store.call().owner(), receiver.node(), binding)
        .map_err(|error| error.to_string())?
        .source_value();
    if map != ledger.map_local_store_map_value_v1(store)? {
        return Err(freeze("map-store-receiver-drift"));
    }
    // Newest-first unwind of every Home live at the statement, the Map included.
    let unwind = ledger.prior_home_unwind_for(store.homes())?;
    let frame = state.borrow_fault_frame(builder)?;
    let mut bindings = vec![fault_frame_binding(builder, state, frame)?];
    let outward = builder.next_block_id();
    append_block(
        builder,
        outward,
        MirInstruction::ReturnFault { fault_frame: frame },
        &mut bindings,
    )?;
    let fault = cleanup_chain(
        builder,
        frame,
        &FaultCleanupPlanV1::unwind(unwind.clone()),
        outward,
        &mut bindings,
    )?;
    let (value, precommit, shares) = if let Some(lender) = entry.counted_share() {
        let (_, _, source) = state.take_exact_lexical_read(
            store.call().owner(), entry.site().node(), lender.binding(),
        ).map_err(|error| error.to_string())?.source_value();
        if ledger.map_value_at_home_v1(lender) != Some(source) {
            return Err(freeze("map-store-lender-drift"));
        }
        let (value, _, _) = super::initializer_expression::emit_share_retain_v1(
            builder, frame, fault, source, CountedBoxTargetV1::Map, false, &mut bindings,
        )?;
        let mut acquired = vec![InvokeOperation::CountedBox(
            CountedBoxInvokeOperation::release_share(CountedBoxTargetV1::Map, value, false),
        ).into()];
        acquired.extend(unwind.iter().cloned());
        let precommit = cleanup_chain(
            builder, frame, &FaultCleanupPlanV1::unwind(acquired), outward, &mut bindings,
        )?;
        (value, precommit, true)
    } else {
        (read_scalar(builder, state, store, &mut bindings)?, fault, false)
    };
    let key = invoke(
        builder, frame, Map::PrepareKey { utf8: entry.key().into() }, precommit, &mut bindings,
    )?.0.expect("key prepare produces an opaque result");
    let operation = if shares {
        Map::InstallCounted { map, key, value }
    } else {
        Map::InstallValue { map, key, value, kind: MapValueKind::I64 }
    };
    let outcome = invoke(builder, frame, operation, precommit, &mut bindings)?
        .0.expect("install produces its detached outcome");
    // After the install commit, a displaced old value's End Faults with the
    // same live Homes; the committed entry is not undone.
    let committed = cleanup_chain(
        builder,
        frame,
        &FaultCleanupPlanV1::unwind(unwind),
        outward,
        &mut bindings,
    )?;
    invoke(
        builder,
        frame,
        Map::EndOutcome { outcome },
        committed,
        &mut bindings,
    )?;
    ledger.record_map_local_store_v1(map_site, store, bindings)
}

fn read_scalar(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    store: &MapLocalStoreV1,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<ValueId, String> {
    let Some(source) = store.entry().value_source() else {
        return Err(freeze("map-value-consumer-missing"));
    };
    if source.scalar_kind() != Some(SourceScalarKind::Integer) {
        return Err(freeze("map-value-consumer-missing"));
    }
    match source {
        MapValueSource::Integer(n) => {
            let dst = crate::mir::builder::emission::constant::emit_integer(builder, *n)?;
            record_literal(
                builder,
                dst,
                crate::mir::ConstValue::Integer(*n),
                bindings,
            )?;
            Ok(dst)
        }
        MapValueSource::Local { binding, .. } => {
            let value = state.read_variable(store.entry().site().node())?;
            if state
                .value_for_exact_binding(store.call().owner(), *binding)
                .map_err(|_| freeze("map-scalar-binding"))?
                != value
            {
                return Err(freeze("map-scalar-binding-drift"));
            }
            Ok(value)
        }
        _ => Err(freeze("map-value-consumer-missing")),
    }
}

/// Replay this unit effect's Normal chain at its loop cursor. The original
/// operand receipts and the two Fault ownership states are checked separately.
pub(in crate::mir::builder) fn checked_normal_path(
    function: &MirFunction, entry: BasicBlockId, exit: BasicBlockId, key: &str,
) -> bool {
    let invoke_at = |block| match function.blocks.get(&block)?.terminator.as_ref()? {
        MirInstruction::Invoke { operation, normal_landing, .. } => Some((operation, *normal_landing)),
        _ => None,
    };
    let Some((InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain {
        object: CountedBoxTargetV1::Map, value, nullable: false,
    }), prepare)) = invoke_at(entry) else { return false; };
    let Some((InvokeOperation::Map(Map::PrepareKey { utf8 }), install)) = invoke_at(prepare)
        else { return false; };
    let Some((InvokeOperation::Map(Map::InstallCounted { value: stored, .. }), end)) = invoke_at(install)
        else { return false; };
    utf8 == key && value == stored && matches!(invoke_at(end),
        Some((InvokeOperation::Map(Map::EndOutcome { .. }), normal)) if normal == exit)
}
