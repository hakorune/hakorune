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
    check_fresh_with(bindings, frame, literal, array, outer, &mut |at, frame, unclaimed, expected| {
        check_fault_chain(bindings, at, frame, unclaimed, expected)
    })
}

type FaultCheck<'a> = dyn FnMut(BasicBlockId, ValueId, Option<ValueId>, &[HomeCleanupActionV1]) -> Result<(), String> + 'a;

fn check_fresh_with(
    bindings: &[Binding], frame: ValueId, literal: &ArrayLiteralV1, array: ValueId,
    outer: &[HomeCleanupActionV1], check: &mut FaultCheck<'_>,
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
    check(fault, frame, None, outer)?;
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
        check(claim, frame, None, &release)?;
    }
    check_elements(bindings, frame, literal.elements(), array, &release, check)
}

/// One write per element, in source order; `release` ends this Array on a fault.
pub(super) fn check_elements(
    bindings: &[Binding], frame: ValueId, elements: &[Element], array: ValueId,
    release: &[HomeCleanupActionV1], check: &mut FaultCheck<'_>,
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
                check(fault, frame, None, &release_array_first_v1(*candidate, release))?;
                check_fresh_with(bindings, frame, child, *candidate, release, check)?;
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
                check(fault, frame, None, release)?;
            }
            _ => return Err(drift()),
        }
    }
    Ok(())
}

pub(in super::super) fn check_fault_chain(
    bindings: &[(BasicBlockId, MirInstruction)],
    mut at: BasicBlockId,
    frame: ValueId,
    unclaimed: Option<ValueId>,
    expected: &[HomeCleanupActionV1],
) -> Result<(), String> {
    // The common root writer gives each cleanup outcome its own Jump landing.
    // Follow only recorded empty forwarding blocks, then compare the common
    // successor. Distinct landing ids do not mean distinct cleanup outcomes.
    let skip = |mut block| -> Result<BasicBlockId, String> {
        let mut seen = std::collections::BTreeSet::new();
        loop {
            if !seen.insert(block) {
                return Err(freeze("owned-array-unwind-jump-cycle"));
            }
            let rows: Vec<_> = bindings
                .iter()
                .filter(|(id, _)| *id == block)
                .map(|(_, instruction)| instruction)
                .collect();
            match rows.as_slice() {
                [MirInstruction::Jump {
                    target,
                    edge_args: None,
                }] => block = *target,
                _ => return Ok(block),
            }
        }
    };
    if let Some(array) = unclaimed {
        let block: Vec<_> = bindings
            .iter()
            .filter(|(b, _)| *b == at)
            .map(|(_, i)| i)
            .collect();
        let [MirInstruction::ArrayResidenceRelease { value }, MirInstruction::Jump { target, .. }] =
            block.as_slice()
        else {
            return Err(freeze("owned-array-unclaimed-release-missing"));
        };
        if *value != array {
            return Err(freeze("owned-array-unclaimed-value-drift"));
        }
        at = *target;
    }
    let mut visited = std::collections::BTreeSet::new();
    for expected in expected {
        if !visited.insert(at) {
            return Err(freeze("owned-array-unwind-cycle"));
        }
        let block: Vec<_> = bindings
            .iter()
            .filter(|(b, _)| *b == at)
            .map(|(_, i)| i)
            .collect();
        if let [release @ MirInstruction::ArrayResidenceRelease { .. }, MirInstruction::Jump {
            target,
            edge_args: None,
        }] = block.as_slice()
        {
            if !expected.matches_instruction(release) {
                return Err(freeze("owned-array-unwind-step"));
            }
            at = *target;
            continue;
        }
        let [invoke @ MirInstruction::Invoke {
            fault_frame,
            normal_landing,
            fault_landing,
            ..
        }] = block.as_slice()
        else {
            return Err(freeze("owned-array-unwind-step"));
        };
        if !expected.matches_instruction(invoke)
            || *fault_frame != frame
            || skip(*normal_landing)? != skip(*fault_landing)?
        {
            return Err(freeze("owned-array-unwind-order"));
        }
        at = skip(*normal_landing)?;
    }
    let block: Vec<_> = bindings
        .iter()
        .filter(|(b, _)| *b == at)
        .map(|(_, i)| i)
        .collect();
    if !matches!(block.as_slice(), [MirInstruction::ReturnFault { fault_frame }] if *fault_frame == frame)
    {
        return Err(freeze("owned-array-unwind-outward"));
    }
    Ok(())
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn record_owned_array_literal_element_v1(
        &self,
        site: &OwnedExprSiteV1,
        array: ValueId,
        frame: Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>,
        body: crate::mir::builder::EmittedExpressionBodyV1,
        invoke: (BasicBlockId, MirInstruction),
        continuation: (BasicBlockId, MirInstruction),
    ) -> Result<(), String> {
        self.record_owned_array_construction(site, array, body.bindings.clone())?;
        let mut rows = self.local_commits.borrow_mut();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get_mut(site) else {
            return Err(freeze("owned-array-progress-missing"));
        };
        let Progress::Emitted { detail, .. } = &mut row.progress else {
            return Err(freeze("owned-array-not-emitted"));
        };
        detail.push(ElementEmission::from_body(frame, body, Some(invoke), Some(continuation)));
        Ok(())
    }
}
