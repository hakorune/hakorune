//! Lexical-receiver nullable-handle local call emission from sealed rows.
use super::*;
use crate::mir::normal_callable_semantic_package::EmittedLexicalCallProjectionV1 as EmittedCall;

/// Emit one source-issued `local x = recv.m(..)` call whose sealed
/// local-call row carries Handle or Nullable and whose minted disposition row
/// corroborates the Object result — a claim-local
/// receiver, the callee's Object/NullableObject claim, and the same sealed
/// argument evidence the i64 lane materializes (literal/scalar/borrowed
/// actuals and nested call rows). The received Home owes HomeRelease for
/// Handle and HomeReleaseIfLive for Nullable; prior Homes unwind on Fault. The
/// recorded binding group keeps the physical producer inventory the
/// finalized-call visitor and the exit cleanup both claim.
pub(in crate::mir::builder) fn emit_local_lexical_object(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    row: LexicalInstanceCallDispositionRowV1,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
) -> Result<ValueId, String> {
    emit_object(builder, state, ledger, owner, site, row, None, consume_receiver)
}

/// The same physical owner consumes completed entry-receiver Object packets.
/// The declared locator is corroboration, never a replacement source issuer.
pub(in crate::mir::builder) fn emit_receiver_object(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    row: LexicalInstanceCallDispositionRowV1,
    key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    receiver: ValueId,
    read: crate::mir::builder::ExactLexicalReadV1,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
) -> Result<ValueId, String> {
    emit_object(
        builder,
        state,
        ledger,
        owner,
        site,
        row,
        Some((key, receiver, read)),
        consume_receiver,
    )
}

fn emit_object(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    row: LexicalInstanceCallDispositionRowV1,
    entry: Option<(
        &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        ValueId,
        crate::mir::builder::ExactLexicalReadV1,
    )>,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
) -> Result<ValueId, String> {
    let owned_site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(owner, site.clone());
    if row.call_site() != &owned_site {
        return Err(freeze("lexical-nullable/call-site-drift"));
    }
    let result_kind = row
        .result()
        .ok_or_else(|| freeze("lexical-nullable/result-mismatch"))?;
    if !matches!(
        result_kind,
        InvokeCallResultKind::Handle | InvokeCallResultKind::NullableHandle
    ) || (entry.is_none()
        && result_kind == InvokeCallResultKind::Handle
        && !ledger.uses_object_packet_protocol_v1(&row)?)
    {
        return Err(freeze("lexical-nullable/result-mismatch"));
    }
    let relation = match result_kind {
        InvokeCallResultKind::Handle => ledger.handle_call_source(&owned_site),
        _ => ledger.nullable_call_source(&owned_site),
    }
    .ok_or_else(|| freeze("lexical-nullable/source-missing"))?;
    let borrowed_receiver = row.source_target().is_self_receiver();
    // A stored Provider child is read through the entry `me`; it is never a Home.
    let stored_receiver = row.source_target().stored_receiver().is_some();
    let stored_entry_receiver = stored_receiver && entry.is_none()
        && ledger.checked_stored_entry_receiver_v1(row.source_target())?;
    let receiver_binding = match row.source_target().stored_receiver() {
        Some((parent, _, _, _)) => parent,
        None => row.receiver_binding()?,
    };
    let receiver_has_home = relation.prior_homes().contains(
        &crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Stable(receiver_binding),
    );
    let borrowed_alias_receiver = !stored_receiver
        && ledger.checked_field_alias_receiver_v1(&row, relation, None)?;
    let receiver_is_borrowed_formal = !borrowed_receiver && !receiver_has_home && !stored_receiver
        && ledger.prepared_entry_receiver_matches_source_v1(row.source_target())?;
    if borrowed_receiver != entry.is_some()
        || (!borrowed_receiver && !receiver_has_home && !receiver_is_borrowed_formal
            && !borrowed_alias_receiver && !stored_entry_receiver)
    {
        return Err(freeze("lexical-nullable/receiver-home-missing"));
    }
    let object_packet = if ledger.uses_object_packet_protocol_v1(&row)? {
        Some(ledger.borrowed_object_call_packet_v1(&row)?)
    } else {
        None
    };
    let source_arguments = if borrowed_receiver {
        object_packet.as_ref()
            .ok_or_else(|| freeze("receiver-object/source-requirement"))?
            .arguments()
    } else if let Some(packet) = &object_packet {
        let arguments = packet.arguments();
        if arguments != relation.arguments() {
            return Err(freeze("lexical-object/flow-arguments-drift"));
        }
        arguments
    } else {
        relation.arguments()
    };
    if source_arguments.len() != row.argument_sites().len()
        || row.argument_sites().len() != row.target().arity() as usize
    {
        return Err(freeze("lexical-nullable/arity-mismatch"));
    }
    let class = match result_kind {
        InvokeCallResultKind::Handle => ledger.callable_result_class(row.target()),
        _ => ledger.nullable_result_class(row.target()),
    }
    .ok_or_else(|| freeze("lexical-nullable/class-drift"))?;
    let result_type = result_type(result_kind, Some(class))?;
    let (receiver, locator) = match entry {
        Some((key, expected, read)) => (Some(read), Some((key, expected))),
        None if stored_receiver => (None, None),
        None => (
            Some(state
                .take_exact_lexical_read(owner, row.receiver_site().node(), row.receiver_binding()?)
                .map_err(|error| {
                    format!("[freeze:contract][lexical-nullable/receiver/{error:?}]")
                })?),
            None,
        ),
    };
    if borrowed_alias_receiver {
        let value = receiver.as_ref().ok_or_else(|| freeze("lexical-nullable/receiver-alias-drift"))?
            .value_for(owner, row.receiver_site().node(), receiver_binding)
            .map_err(|error| error.to_string())?;
        if !ledger.checked_field_alias_receiver_v1(&row, relation, Some(value))? {
            return Err(freeze("lexical-nullable/receiver-alias-drift"));
        }
    }
    if let Some((key, expected)) = locator {
        if row.target() != key
            || receiver.as_ref().ok_or_else(|| freeze("receiver-object/locator-drift"))?
                .value_for(owner, row.receiver_site().node(), row.receiver_binding()?)
                .map_err(|error| error.to_string())?
                != expected
        {
            return Err(freeze("receiver-object/locator-drift"));
        }
        let observation = ledger
            .receiver_call_observation(&owned_site)
            .ok_or_else(|| freeze("receiver-object/observation-missing"))?;
        let class_matches = matches!((result_kind, observation.class()),
            (InvokeCallResultKind::Handle, crate::mir::normal_callable_semantic_package::OrdinaryNewResultClassV1::Object(name))
            | (InvokeCallResultKind::NullableHandle, crate::mir::normal_callable_semantic_package::OrdinaryNewResultClassV1::NullableObject(name))
                if name.as_ref() == class);
        if observation.callee() != key
            || !class_matches
            || relation
                .local_binding()
                .is_none_or(|(_, destination)| destination != observation.destination())
        {
            return Err(freeze("receiver-object/observation-drift"));
        }
    }
    let unwind = ledger.prior_home_unwind_for(relation.prior_homes())?;
    // The `CallReceived` commit for this exact site mints the canonical
    // object the live arm carries and selects the checked release — the
    // `Void` arm keeps no residence.
    if object_packet.is_some() {
        ledger.begin_object_packet_call_emission(&row)?;
    } else {
        match result_kind {
            InvokeCallResultKind::Handle => {
                ledger.begin_handle_call_emission(&owned_site, row.callee_owner())?
            }
            _ => ledger.begin_nullable_call_emission(&owned_site, row.target())?,
        }
    }
    let mut bindings = Vec::new();
    let (receiver, stored_read) = match receiver {
        Some(receiver) => (receiver, None),
        None => lexical_receiver::prepare(builder, state, owner, &row, ledger,
            lexical_receiver::Fault::Call(&unwind), &mut bindings)?,
    };
    let frame = state.borrow_fault_frame(builder)?;
    let normal_landing = builder.next_block_id();
    let outward = builder.next_block_id();
    let result = builder.next_value_id();
    let shared_frame = fault_frame_binding(builder, state, frame)?;
    if !bindings.contains(&shared_frame) { bindings.insert(0, shared_frame); }
    let prepared = lexical_i64::prepare_arguments_for_source(
        builder,
        state,
        ledger,
        owner,
        Some(receiver),
        source_arguments,
        crate::mir::normal_callable_semantic_package::CallPacketSourceLoanV1::Instance(&row),
        &mut bindings,
        Some(consume_receiver),
        None,
    )?;
    let prepared = match stored_read {
        Some(read) => prepared.with_stored_receiver(read)?,
        None => prepared,
    };
    let cancellation = match &object_packet {
        Some(packet) => packet.cancellation_operations_v1(result),
        None => {
            if !prepared.deferred_argument_ends_v1(
                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(ledger),
            )?.is_empty() {
                return Err(freeze("receiver-object/source-requirement"));
            }
            Vec::new()
        }
    };
    // Argument temporaries end before prior Homes on Call Fault. Only Normal
    // cleanup Fault may cancel the newly acquired object result.
    let (fault_landing, cleanup) = lexical_i64::prepare_argument_cleanup_v1(
        builder,
        ledger,
        &prepared,
        frame,
        outward,
        unwind,
        &cancellation
            .iter()
            .cloned()
            .map(HomeCleanupActionV1::from)
            .collect::<Vec<_>>(),
        &mut bindings,
    )?;
    let call = prepared.materialize_with_ledger(owner, &row, source_arguments, ledger)?;
    let (invoke, projection) = emit_call_normal(
        builder, call, result_kind, frame, normal_landing, fault_landing,
        result, || Ok(result_type),
    )?;
    let uses_packet = object_packet.is_some();
    let emitted = EmittedCall::new(row, prepared, invoke, projection);
    bindings.push(emitted.invoke_binding().clone());
    bindings.push(emitted.outer_bindings()?.1.clone());
    let emitted = lexical_i64::finish_argument_cleanup_v1(
        builder, ledger, normal_landing, emitted, cleanup, &mut bindings,
    )?;
    // The binding group is the finalized-call inventory — the exit
    // cleanup claims it in source order exactly like the scalar lane —
    // while the `CallReceived` commit owns the received Home and the
    // checked release at the caller's exits.
    let packet = ledger.record_root_lexical_call_bindings(
        owner,
        owned_site.clone(),
        bindings.clone(),
        emitted,
    )?;
    if uses_packet {
        ledger.record_object_packet_call_emission_v1(&owned_site, result, bindings, packet)?;
    } else {
        ledger.record_handle_call_emission(&owned_site, result, bindings)?;
    }
    Ok(result)
}
