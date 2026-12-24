//! The recorded construction of fresh child Arrays, checked against the same
//! literal trees the lowering read. Every child has one share: it is released
//! by its own cleanup until the Append moves it, and by its holder afterwards.
use super::*;
use crate::mir::instruction::{
    ArrayElementWriteValueV1 as Value, CountedBoxInvokeOperation, CountedBoxTargetV1, MapPlacementV1,
    OwnedArrayInvokeOperation as Array, OwnedArraySlotDescriptorV1, StringInvokeOperand,
};
use crate::mir::resolved_semantics::{ArrayLiteralElementV1 as Element, ArrayLiteralV1, ResolvedLiteralSourceV1 as Literal};
use crate::mir::ConstValue;

type Binding = (BasicBlockId, MirInstruction);

/// What a fault owes while `array`'s share is held: its release, then `rest`.
pub(crate) fn release_array_first_v1(array: ValueId, rest: &[HomeCleanupActionV1]) -> Vec<HomeCleanupActionV1> {
    let release = InvokeOperation::CountedBox(
        CountedBoxInvokeOperation::release_share(CountedBoxTargetV1::Array, array, false));
    std::iter::once(HomeCleanupActionV1::from(release)).chain(rest.iter().cloned()).collect()
}

/// `array` is one fresh `literal`; `outer` was owed while it did not exist.
pub(in crate::mir::normal_callable_semantic_package) fn check_fresh(
    bindings: &[Binding], frame: ValueId, literal: &ArrayLiteralV1, array: ValueId,
    outer: &[HomeCleanupActionV1],
) -> Result<(), String> {
    let drift = || freeze("array-child/allocation-drift");
    let origin = bindings.iter().find_map(|(_, row)| match row {
        MirInstruction::InvokeNormalResult { invoke_block, dst } if *dst == array => Some(*invoke_block),
        _ => None,
    }).ok_or_else(drift)?;
    let fault = bindings.iter().find_map(|(block, row)| match row {
        MirInstruction::Invoke {
            operation: InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted },
            fault_frame, fault_landing, ..
        } if *block == origin && *fault_frame == frame => Some(*fault_landing),
        _ => None,
    }).ok_or_else(drift)?;
    check_fault_chain(bindings, fault, frame, None, outer)?;
    let release = release_array_first_v1(array, outer);
    if literal.holds_arrays() {
        let mut claims = bindings.iter().filter_map(|(_, row)| match row {
            MirInstruction::Invoke {
                operation: InvokeOperation::OwnedArray(Array::Claim { array: actual, descriptor }),
                fault_landing, ..
            } if *actual == array && *descriptor == OwnedArraySlotDescriptorV1::counted_array(false) =>
                Some(*fault_landing),
            _ => None,
        });
        let claim = claims.next().ok_or_else(|| freeze("array-child/claim-missing"))?;
        if claims.next().is_some() {
            return Err(freeze("array-child/claim-drift"));
        }
        check_fault_chain(bindings, claim, frame, None, &release)?;
    }
    check_elements(bindings, frame, literal.elements(), array, &release)
}

/// One write per element, in source order; `release` ends this Array on a fault.
pub(super) fn check_elements(
    bindings: &[Binding], frame: ValueId, elements: &[Element], array: ValueId,
    release: &[HomeCleanupActionV1],
) -> Result<(), String> {
    let drift = || freeze("array-child/element-drift");
    let constant = |value: ValueId, expected: &ConstValue| bindings.iter().any(|(_, row)|
        matches!(row, MirInstruction::Const { dst, value: actual } if *dst == value && actual == expected));
    let writes: Vec<_> = bindings.iter().filter_map(|(_, row)| {
        let MirInstruction::Invoke { operation, fault_frame, fault_landing, .. } = row else { return None; };
        match operation {
            InvokeOperation::ArrayElementWrite {
                kind: crate::mir::ArrayElementWriteKind::LiteralAppend, receiver, index: None, ..
            } if *receiver == array => Some((operation, *fault_frame, *fault_landing)),
            InvokeOperation::OwnedArray(Array::Append { array: actual, .. }) if *actual == array =>
                Some((operation, *fault_frame, *fault_landing)),
            _ => None,
        }
    }).collect();
    if writes.len() != elements.len() {
        return Err(drift());
    }
    for (element, (operation, write_frame, fault)) in elements.iter().zip(writes) {
        if write_frame != frame {
            return Err(drift());
        }
        match (element, operation) {
            (Element::Array(child), InvokeOperation::OwnedArray(Array::Append { candidate, descriptor, .. }))
                if *descriptor == OwnedArraySlotDescriptorV1::counted_array(false) && *candidate != array =>
            {
                check_fault_chain(bindings, fault, frame, None, &release_array_first_v1(*candidate, release))?;
                check_fresh(bindings, frame, child, *candidate, release)?;
            }
            (Element::Constant(literal), InvokeOperation::ArrayElementWrite { value, .. }) => {
                let written = match (literal, value) {
                    (Literal::Integer(integer), Value::Scalar(v)) => constant(*v, &ConstValue::Integer(*integer)),
                    (Literal::Float(bits), Value::F64(v)) => constant(*v, &ConstValue::Float(f64::from_bits(*bits))),
                    (Literal::Bool(boolean), Value::Bool(v)) => constant(*v, &ConstValue::Bool(*boolean)),
                    (Literal::Null, Value::Null(v)) => constant(*v, &ConstValue::Null),
                    (Literal::String(text), Value::Text(StringInvokeOperand::StaticText { utf8 })) => **text == **utf8,
                    _ => false,
                };
                if !written {
                    return Err(drift());
                }
                check_fault_chain(bindings, fault, frame, None, release)?;
            }
            _ => return Err(drift()),
        }
    }
    Ok(())
}
