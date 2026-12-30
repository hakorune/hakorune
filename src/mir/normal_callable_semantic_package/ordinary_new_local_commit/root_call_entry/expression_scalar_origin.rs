//! Original scalar producer and binding-copy provenance for expression reads.
use super::*;

pub(in super::super) fn initializer_value(
    source: &Producer,
    read: &BindingValueObservationV2,
    context: CallValidationContextV1<'_>,
) -> Result<ValueId, String> {
    let expected = match source {
        Producer::Integer { binding, .. } | Producer::Bool { binding, .. } => {
            Some(read.loan_root_initializer_v1(*binding)?)
        }
        Producer::Call(call) => Some(original_i64_call_value(call, context)?),
        Producer::ExternalScalar { site, binding } => {
            let value = context.ledger().external_scalar_v1(site)
                .ok_or_else(|| freeze("expression/external-scalar-result"))?;
            if read.loan_root_initializer_v1(*binding)? != value {
                return Err(freeze("expression/external-scalar-binding"));
            }
            Some(value)
        }
        Producer::FieldRead(source) => {
            let (_, instruction) = context
                .ledger()
                .local_scalar_field_read_emission_v1(source.site_v1(), context)?
                .ok_or_else(|| freeze("expression/scalar-field-read-source"))?;
            Some(
                instruction
                    .dst_value()
                    .ok_or_else(|| freeze("expression/scalar-field-read-dst"))?,
            )
        }
        Producer::Operation(source) => {
            let original = context.ledger().scalar_emissions.original_v1(source)?;
            Some(
                original
                    .original()
                    .1
                    .dst_value()
                    .ok_or_else(|| freeze("expression/scalar-producer-value"))?,
            )
        }
        Producer::Initializer(frame) => {
            Some(context.with_original_initializer_v1(frame, |packet| Ok(packet.value()))?)
        }
        Producer::SignedEntry(_) | Producer::CheckedInteger(_) => {
            return Err(freeze("expression/scalar-entry-not-initializer"));
        }
        Producer::BranchNormal(_) => return Err(freeze("expression/scalar-producer-kind")),
        Producer::BindingRebind(_) => {
            return Err(freeze("expression/scalar-rebind-not-initializer"))
        }
        Producer::LoopHeader(_) => return Err(freeze("expression/loop-header-physical-pending")),
        Producer::LoopAfter { .. } => return Err(freeze("expression/loop-after-physical-pending")),
    };
    read.loan_forwarded_initializer_v1(expected)
}
pub(in super::super) fn validate_scalar_origin(
    binding: crate::mir::resolved_semantics::BindingRefV1,
    source: &Producer,
    read: &BindingValueObservationV2,
    producer: &ReferenceProducerV1,
    context: CallValidationContextV1<'_>,
) -> Result<ValueId, String> {
    let value = read
        .value_for(binding.owner(), binding)
        .map_err(|error| error.to_string())?;
    if let Producer::BranchNormal(basis) = source {
        context.ledger().require_branch_scalar_source_v1(basis)?;
        let point = read.loan_scalar_join_v1(source)?;
        let ReferenceProducerV1::Branch(branch) = producer else {
            return Err(freeze("expression/scalar-producer-kind"));
        };
        if point
            .branch()
            .is_none_or(|original| !std::rc::Rc::ptr_eq(original, branch))
        {
            return Err(freeze("expression/scalar-producer-kind"));
        }
        branch.relation().require_completed_v1()?;
        return Ok(value);
    }
    if matches!(source, Producer::LoopHeader(_) | Producer::LoopAfter { .. }) {
        let ReferenceProducerV1::Phi(point) = producer else {
            return Err(freeze("expression/loop-point-producer-kind"));
        };
        if !std::rc::Rc::ptr_eq(read.loan_scalar_join_v1(source)?.relation(), point) {
            return Err(freeze("expression/loop-point-original-purpose"));
        }
        context.source_loop_point_product_v2(source)?;
        if matches!(source, Producer::LoopAfter { .. }) || context.is_finalized() {
            point.require_completed_v1()?;
        }
        return Ok(value);
    }
    if let Producer::BindingRebind(frame) = source {
        return context.with_original_rebind_v1(frame, |packet| {
            let assigned = read.loan_checked_rebind_v1(frame)?.0;
            if assigned != packet.value() || producer != packet.root_producer() {
                return Err(freeze("expression/rebind-original-producer"));
            }
            Ok(value)
        });
    }
    match (source, producer) {
        (Producer::Initializer(frame), ReferenceProducerV1::Entry(entry)) => {
            let formal = initializer_signed_entry_v1(frame)
                .ok_or_else(|| freeze("expression/scalar-entry-ordinal-value"))?;
            if !matches!(
                frame.evaluation().references().get(&0),
                Some(Reference::FiniteEntry { .. })
            ) {
                signed_entry_layout(binding, formal, context)?;
            }
            if initializer_value(source, read, context)? != *entry {
                return Err(freeze("expression/scalar-entry-ordinal-value"));
            }
            read.loan_forwarded_copies(formal, *entry)?;
        }
        (Producer::Initializer(frame), ReferenceProducerV1::Phi(_) | ReferenceProducerV1::Branch(_)) => {
            let original = initializer_value(source, read, context)?;
            if initializer_forwarded_join_v1(frame, original, context)?.as_ref() != Some(producer) {
                return Err(freeze("expression/initializer-forwarded-join"));
            }
        }
        (Producer::SignedEntry(formal), ReferenceProducerV1::Entry(entry)) => {
            signed_entry_layout(binding, *formal, context)?;
            read.loan_forwarded_copies(*formal, *entry)?;
        }
        (Producer::SignedEntry(_), _) | (_, ReferenceProducerV1::Entry(_)) => {
            return Err(freeze("expression/scalar-producer-kind"))
        }
        (_, ReferenceProducerV1::Phi(_) | ReferenceProducerV1::Branch(_)) => {
            return Err(freeze("expression/loop-point-source-kind"))
        }
        (original, ReferenceProducerV1::Definition(binding)) => {
            if binding.1.dst_value() != Some(initializer_value(source, read, context)?) {
                return Err(freeze("expression/scalar-producer-value"));
            }
            if let Producer::Integer {
                value: expected, ..
            } = original
            {
                if !matches!(binding.1, MirInstruction::Const { value: ConstValue::Integer(actual), .. } if actual == *expected)
                {
                    return Err(freeze("expression/scalar-literal-producer"));
                }
            }
        }
    }
    Ok(value)
}

/// Source selection only: this does not assert that the current read is a Copy
/// of the result. That independent question belongs to the completed MIR.
pub(in super::super) fn original_i64_call_value(
    call: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
    context: CallValidationContextV1<'_>,
) -> Result<ValueId, String> {
    if context.ledger().lexical_i64_call_source(call.site()) != Some(call) {
        return Err(freeze("expression/scalar-call-source"));
    }
    call.local_binding()
        .ok_or_else(|| freeze("expression/scalar-call-local"))?;
    context.original_scalar_call_result_v1(call)
}

/// Required original definition; actual value correspondence is checked later.
pub(in super::super) fn original_i64_read_value(
    source: &Producer,
    read: &BindingValueObservationV2,
    context: CallValidationContextV1<'_>,
) -> Result<ValueId, String> {
    match source {
        Producer::Call(call) => original_i64_call_value(call, context),
        Producer::Integer { binding, .. } => read.recorded_root_initializer_v1(*binding),
        _ => Err(freeze("expression/scalar-producer-kind")),
    }
}
