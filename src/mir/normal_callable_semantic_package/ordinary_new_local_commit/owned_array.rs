//! Construction progress for the source-owned holder, inside the existing ledger.
use super::*;
use crate::mir::instruction::DynamicCarrierArrayInvokeOperation as CarrierArray;
use crate::mir::instruction::{OwnedArrayInvokeOperation as Array, OwnedArraySlotDescriptorV1};
use crate::mir::normal_callable_semantic_package::{
    NamedArrayHolderSourceLoanV1, PreparedOwnedArrayConstructionV1,
};
use std::collections::BTreeMap;

#[path = "owned_array_fresh.rs"]
pub(in crate::mir::normal_callable_semantic_package) mod fresh_array;
pub(crate) use fresh_array::release_array_first_v1;

struct NamedArrayConstructionKind {
    accepts: fn(&NamedArrayHolderSourceLoanV1) -> bool,
    foreign: &'static str,
    prefix_missing: &'static str,
    prefix_drift: &'static str,
}

impl NamedArrayConstructionKind {
    const PLAIN: Self = Self {
        accepts: NamedArrayHolderSourceLoanV1::owns_plain_values_v1,
        foreign: "owned-array-foreign-text-source",
        prefix_missing: "owned-array-carrier-prefix-missing",
        prefix_drift: "owned-array-carrier-prefix-drift",
    };
    const EMPTY_TRANSFER: Self = Self {
        accepts: NamedArrayHolderSourceLoanV1::is_exact_empty_transfer_v1,
        foreign: "owned-array-foreign-empty-transfer-source",
        prefix_missing: "owned-array-empty-transfer-prefix-missing",
        prefix_drift: "owned-array-empty-transfer-prefix-drift",
    };
    const COUNTED_MAP: Self = Self {
        accepts: NamedArrayHolderSourceLoanV1::owns_counted_maps_v1,
        foreign: "owned-array-foreign-named-source",
        prefix_missing: "owned-array-named-prefix-missing",
        prefix_drift: "owned-array-named-prefix-drift",
    };
    const ALL: [Self; 3] = [Self::PLAIN, Self::EMPTY_TRANSFER, Self::COUNTED_MAP];

    fn for_holder(holder: &NamedArrayHolderSourceLoanV1) -> Self {
        if holder.owns_plain_values_v1() {
            Self::PLAIN
        } else if holder.owns_counted_maps_v1() {
            Self::COUNTED_MAP
        } else {
            Self::EMPTY_TRANSFER
        }
    }
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct OwnedArrayLocalProgress {
    source: PreparedOwnedArrayConstructionV1,
    progress: Progress,
    reads: BTreeMap<OwnedExprSiteV1, Rc<super::owned_array_read::EmittedOwnedArrayReadV1>>,
}
type Progress = progress::EmittedValueProgress<()>;
impl OwnedArrayLocalProgress {
    /// The recorded values of this Array literal, when `owner` declares it.
    pub(super) fn construction_bindings_v1(&self, owner: FunctionOwnerIdV1) -> &[(BasicBlockId, MirInstruction)] {
        match &self.progress {
            Progress::Emitted { bindings, .. } if self.source.site().owner() == owner => bindings,
            _ => &[],
        }
    }
    pub(super) fn binding(&self) -> BindingRefV1 {
        self.source.relation().binding()
    }
    pub(super) fn declaration(&self) -> &SourceBindingSiteV1 {
        self.source.relation().declaration_site()
    }
    pub(super) fn owner(&self) -> FunctionOwnerIdV1 {
        self.binding().owner()
    }
    pub(super) fn descriptor(&self) -> OwnedArraySlotDescriptorV1 {
        self.source.descriptor()
    }
    pub(super) fn counted_slot_descriptor_v1(&self) -> Option<OwnedArraySlotDescriptorV1> {
        self.source.named_holder_source()?.owns_counted_maps_v1().then(|| self.descriptor())
    }

    pub(super) fn initializer(&self) -> Option<ValueId> {
        self.progress.initializer()
    }
    pub(super) fn raw_text_copy_local(&self) -> Option<ValueId> {
        self.source.plain_value_source_v1()?;
        if self.is_counted_local_v1() { return None; }
        self.local()
    }
    pub(super) fn is_counted_local_v1(&self) -> bool { self.source.is_counted_local_v1() }
    pub(super) fn local(&self) -> Option<ValueId> {
        self.progress.local()
    }
    pub(super) fn install(&mut self, local: ValueId) {
        self.progress.install(local, "owned Array local installation preflight");
    }
    pub(super) fn is_complete(&self) -> bool {
        self.progress.is_complete()
    }
    pub(super) fn mark_checked(&mut self) {
        self.progress.mark_checked(true, "owned Array construction validation preflight");
    }
    pub(super) fn emitted_bindings(&self) -> &[(BasicBlockId, MirInstruction)] {
        self.progress.emitted_bindings()
    }
    pub(super) fn checked_bindings(&self) -> Result<&[(BasicBlockId, MirInstruction)], String> {
        self.progress.checked_bindings("owned-array-unchecked")
    }
    /// This construction's LiteralAppend Invokes, when it acquires an Array literal.
    pub(super) fn literal_append_originals(&self) -> Vec<(BasicBlockId, MirInstruction)> {
        if self.source.literal_element_count_v1().is_none() {
            return Vec::new();
        }
        literal_appends(self.progress.emitted_bindings()).into_iter().map(|(binding, ..)| binding.clone()).collect()
    }
    pub(super) fn end_plan(&self) -> Box<[(RootHomeReleaseSubjectV1, HomeCleanupActionV1)]> {
        let array = self.local().expect("installed owned Array");
        let operation = if self.is_counted_local_v1() {
            use crate::mir::instruction::{CountedBoxInvokeOperation, CountedBoxTargetV1};
            InvokeOperation::CountedBox(CountedBoxInvokeOperation::release_share(
                CountedBoxTargetV1::Array, array, false,
            )).into()
        } else if self.source.plain_value_source_v1().is_some() {
            HomeCleanupActionV1::ArrayRelease(array)
        } else if self.source.uses_dynamic_carrier_array_abi() {
            InvokeOperation::DynamicCarrierArray(CarrierArray::End { array }).into()
        } else {
            InvokeOperation::OwnedArray(Array::End {
                array,
                descriptor: self.descriptor(),
            })
            .into()
        };
        Box::new([(RootHomeReleaseSubjectV1::Binding(self.binding()), operation)])
    }
}
impl OrdinaryNewClaimLedgerV1 {
    /// Source-selected Text holders in this owner, including those outside
    /// the particular Normal/Fault suffix being verified.
    pub(super) fn planned_text_array_releases(&self, owner: FunctionOwnerIdV1) -> std::collections::BTreeSet<ValueId> {
        self.local_commits.borrow().values().filter_map(|commit| match commit {
            LocalCommitV1::OwnedArray(array) if array.owner() == owner => array.raw_text_copy_local(),
            _ => None,
        }).collect()
    }

    pub(crate) fn has_owned_array_construction(&self, site: &OwnedExprSiteV1) -> bool {
        self.array_holder_lifecycles
            .borrow()
            .values()
            .any(|r| r.owner() == site.owner() && r.construction() == site.site())
            || self.named_construction_source_v1(site).is_some()
    }
    pub(crate) fn owned_array_initializer_matches(
        &self,
        site: &OwnedExprSiteV1,
        binding: BindingRefV1,
        value: ValueId,
    ) -> bool {
        matches!(self.local_commits.borrow().get(site), Some(LocalCommitV1::OwnedArray(row))
            if row.binding() == binding && row.initializer() == Some(value))
    }
    fn named_array_source_v1(
        &self,
        site: &OwnedExprSiteV1,
        accepts: impl Fn(&NamedArrayHolderSourceLoanV1) -> bool,
    ) -> Option<(
        NamedArrayHolderSourceLoanV1,
        crate::mir::resolved_semantics::home_new_prefix::CallerNewHomePrefixV1,
    )> {
        let flow = self.completion_for_owner(site.owner())?.cleanup().root_flow()?;
        let mut sources = flow.named_arrays().iter().filter_map(|observation| match observation {
            crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Initializer {
                source, prefix, ..
            } if source.binding().owner() == site.owner()
                && source.construction() == *site && accepts(source) =>
                prefix.as_ref().ok().map(|prefix| (source, prefix)),
            _ => None,
        });
        let (source, prefix) = sources.next()?;
        if sources.next().is_some() {
            return None;
        }
        // Append production and transfer remain separate per-call obligations.
        Some((source.clone(), prefix.clone()))
    }

    fn named_construction_source_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Option<(
        NamedArrayHolderSourceLoanV1,
        crate::mir::resolved_semantics::home_new_prefix::CallerNewHomePrefixV1,
    )> {
        NamedArrayConstructionKind::ALL
            .into_iter()
            .find_map(|kind| self.named_array_source_v1(site, kind.accepts))
    }

    pub(crate) fn prepare_named_array_construction_v1(
        &self,
        site: &OwnedExprSiteV1,
        relation: crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
    ) -> Result<Option<PreparedOwnedArrayConstructionV1>, String> {
        let Some((source, _)) = self.named_construction_source_v1(site) else {
            return Ok(None);
        };
        let elements = self.completion_for_owner(site.owner())
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.named_arrays().iter().find_map(|observation| match observation {
                crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Initializer {
                    source: original, elements, ..
                } if *original == source => Some(elements.clone()),
                _ => None,
            }))
            .ok_or_else(|| freeze("owned-array-foreign-source"))?;
        PreparedOwnedArrayConstructionV1::for_holder_v1(source, relation)
            .map(|prepared| Some(prepared.with_literal_elements_v1(elements)))
    }

    pub(crate) fn begin_owned_array_construction(
        &self,
        source: PreparedOwnedArrayConstructionV1,
    ) -> Result<(), String> {
        let site = source.site();
        if let Some(holder) = source.named_holder_source() {
            let kind = NamedArrayConstructionKind::for_holder(holder);
            if self.named_array_source_v1(&site, kind.accepts).is_none_or(|(original, _)| original != *holder) {
                return Err(freeze(kind.foreign));
            }
        } else {
            let recipes = self.array_holder_lifecycles.borrow();
            if !recipes.get(&source.relation().binding()).is_some_and(|r| {
                source
                    .typed_recipe()
                    .is_some_and(|recipe| Rc::ptr_eq(r, recipe))
            }) {
                return Err(freeze("owned-array-foreign-source"));
            }
        }
        self.owned_array_construction_unwind_for(&source)?;
        let mut rows = self.local_commits.borrow_mut();
        insert_free_v1(
            &mut rows,
            site,
            LocalCommitV1::OwnedArray(OwnedArrayLocalProgress {
                source,
                progress: Progress::Emitting,
                reads: BTreeMap::new(),
            }),
            || freeze("owned-array-duplicate-construction"),
        )
    }
    fn owned_array_construction_unwind_for(
        &self,
        source: &PreparedOwnedArrayConstructionV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        // The original New prefix is already newest-first. The existing lender
        // consumes oldest-first live sets and reverses exactly once.
        let prior_homes: Vec<_> = if let Some(holder) = source.named_holder_source() {
            let kind = NamedArrayConstructionKind::for_holder(holder);
            let (original, prefix) = self.named_array_source_v1(&source.site(), kind.accepts)
                .ok_or_else(|| freeze(kind.prefix_missing))?;
            if &original != holder {
                return Err(freeze(kind.prefix_drift));
            }
            prefix.prior_homes().to_vec()
        } else {
            source
                .typed_recipe()
                .ok_or_else(|| freeze("owned-array-recipe-missing"))?
                .initializer_prefix_v1()?
                .prior_homes()
                .to_vec()
        };
        // Source Home order is newest-first. The existing unwind owner consumes
        // oldest-first live sets and reverses exactly once.
        let live: Vec<_> = prior_homes.iter().rev().cloned().collect();
        self.prior_home_unwind_for(&live)
    }
    pub(crate) fn owned_array_construction_unwind(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get(site) else {
            return Err(freeze("owned-array-progress-missing"));
        };
        self.owned_array_construction_unwind_for(&row.source)
    }
    pub(crate) fn record_owned_array_construction(
        &self,
        site: &OwnedExprSiteV1,
        array: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let mut rows = self.local_commits.borrow_mut();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get_mut(site) else {
            return Err(freeze("owned-array-progress-missing"));
        };
        if matches!(row.progress, Progress::Emitting) {
            row.progress = Progress::emitted(array, bindings, ());
            return Ok(());
        }
        // An Array literal's LiteralAppends join the same construction record,
        // one per element, before the Array is installed as a local.
        let Some(count) = row.source.literal_element_count_v1() else {
            return Err(freeze("owned-array-duplicate-record"));
        };
        if !row.is_counted_local_v1() || row.progress.initializer() != Some(array)
            || literal_appends(row.progress.emitted_bindings()).len() >= count
            || !row.progress.extend_expression(bindings)
        {
            return Err(freeze("owned-array-literal-append-drift"));
        }
        Ok(())
    }
    pub(super) fn validate_owned_array_construction(
        &self,
        site: &OwnedExprSiteV1,
        function: &MirFunction,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get(site) else {
            return Err(freeze("owned-array-progress-missing"));
        };
        if row.source.site() != *site
            || row.source.relation().initializer_site() != Some(site.site())
            || row.local().is_none()
        {
            return Err(freeze("owned-array-installation-drift"));
        }
        let Progress::Emitted {
            result: array, bindings, ..
        } = &row.progress
        else {
            return Err(freeze("owned-array-not-emitted"));
        };
        let mut allocation = None;
        let mut claim = None;
        let holds_arrays = row.source.named_holder_source().is_some_and(|holder| holder.owns_counted_arrays_v1());
        let own_allocation: std::collections::BTreeSet<_> = bindings.iter().filter_map(|(_, i)| match i {
            MirInstruction::InvokeNormalResult { invoke_block, dst } if dst == array => Some(*invoke_block),
            _ => None,
        }).collect();
        for (block, instruction) in bindings {
            if !super::physical_boundary::check_binding(function, projection, *block, instruction)?
            {
                return Err(freeze("owned-array-binding-drift"));
            }
            match instruction {
                MirInstruction::Invoke {
                    operation,
                    fault_frame,
                    normal_landing,
                    fault_landing,
                } if *operation == row.source.allocation_operation_v1() && own_allocation.contains(block) => {
                    if allocation
                        .replace((*block, *fault_frame, *normal_landing, *fault_landing))
                        .is_some()
                    {
                        return Err(freeze("owned-array-allocation-duplicate"));
                    }
                }
                MirInstruction::Invoke {
                    operation,
                    fault_frame,
                    normal_landing,
                    fault_landing,
                } if matches!(operation,
                    InvokeOperation::OwnedArray(Array::Claim { array: actual, descriptor })
                        if row.source.uses_owned_slots_v1()
                            && actual == array && *descriptor == row.descriptor())
                    || matches!(operation,
                    InvokeOperation::DynamicCarrierArray(CarrierArray::Claim { array: actual })
                        if row.source.uses_dynamic_carrier_array_abi() && actual == array) =>
                {
                    if claim
                        .replace((*block, *fault_frame, *normal_landing, *fault_landing))
                        .is_some()
                    {
                        return Err(freeze("owned-array-claim-drift"));
                    }
                }
                MirInstruction::Invoke {
                    operation:
                        InvokeOperation::OwnedArray(Array::Claim { .. })
                        | InvokeOperation::DynamicCarrierArray(CarrierArray::Claim { .. }),
                    ..
                } if !holds_arrays => {
                    return Err(freeze("owned-array-claim-drift"));
                }
                _ => {}
            }
        }
        let (origin, frame, acquired, allocation_fault) =
            allocation.ok_or_else(|| freeze("owned-array-allocation-missing"))?;
        if bindings.iter().filter(|(block, i)| matches!(i,
            MirInstruction::InvokeNormalResult { invoke_block, dst } if *block == acquired && *invoke_block == origin && dst == array)).count() != 1 {
            return Err(freeze("owned-array-normal-projection-drift"));
        }
        let expected = self.owned_array_construction_unwind_for(&row.source)?;
        check_fault_chain(bindings, allocation_fault, frame, None, &expected)?;
        // Each element of an Array literal is one LiteralAppend of the value its
        // evaluation made to this Array; its Fault edge ends the incomplete Array, then unwinds.
        // Child literals are checked as trees, each slot by its own shape.
        let children = row.source.literal_child_elements_v1();
        let appends = if children.is_some() { Vec::new() } else { literal_appends(bindings) };
        if let Some(children) = &children {
            let release = fresh_array::release_array_first_v1(*array, &expected);
            fresh_array::check_elements(bindings, frame, children, *array, &release)?;
        }
        match row.source.literal_element_count_v1().filter(|_| children.is_none()) {
            Some(count) if appends.len() == count => {
                let release = fresh_array::release_array_first_v1(*array, &expected);
                for (ordinal, (append, receiver, value, append_frame, fault)) in appends.into_iter().enumerate() {
                    use crate::mir::instruction::{ArrayElementWriteValueV1 as Value, StringInvokeOperand,
                        StringInvokeOperation as StringInvoke};
                    let MirInstruction::Invoke { normal_landing: normal, .. } = append.1 else {
                        return Err(freeze("owned-array-literal-append-drift"));
                    };
                    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
                    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1 as Leaf;
                    let element = row.source.literal_elements_v1().get(ordinal)
                        .ok_or_else(|| freeze("owned-array-literal-append-drift"))?;
                    let expected_value = match (element.root_class(), element.constant_text_v1(), value) {
                        (Leaf::Value(Class::I64), None, Value::Scalar(_))
                        | (Leaf::Value(Class::Bool), None, Value::Bool(_))
                        | (Leaf::Value(Class::Null), None, Value::Null(_))
                        | (Leaf::Value(Class::F64), None, Value::F64(_)) => true,
                        (Leaf::Value(Class::String), Some(text), Value::Text(StringInvokeOperand::StaticText { utf8 })) => text == utf8,
                        (Leaf::Value(Class::String), None, Value::Text(operand)) => operand.is_text(),
                        _ => false,
                    };
                    if receiver != *array || !expected_value
                        || append_frame != frame
                    {
                        return Err(freeze("owned-array-literal-append-drift"));
                    }
                    // The element's temporary Texts end before the incomplete
                    // Array does, on either outcome of the write; a Local's
                    // Text is one of the Homes unwound after it.
                    let mut expected: Vec<HomeCleanupActionV1> = text_ends_after_v1(bindings, normal).into_iter()
                        .map(|value| InvokeOperation::String(StringInvoke::End { value }).into())
                        .filter(|end| !release.contains(end)).collect();
                    if let Value::Text(StringInvokeOperand::OwnedString(value)) = value {
                        let end = InvokeOperation::String(StringInvoke::End { value: *value }).into();
                        if !expected.contains(&end) && !release.contains(&end) {
                            return Err(freeze("owned-array-literal-append-drift"));
                        }
                    }
                    expected.extend(release.iter().cloned());
                    check_fault_chain(bindings, fault, frame, None, &expected)?;
                }
            }
            None if appends.is_empty() || children.is_some() => {}
            _ => return Err(freeze("owned-array-literal-append-drift")),
        }
        if row.source.plain_value_source_v1().is_some() && !row.source.uses_owned_slots_v1() {
            if claim.is_some() {
                return Err(freeze("owned-array-claim-drift"));
            }
        } else {
            let (claim_origin, claim_frame, _, claim_fault) =
                claim.ok_or_else(|| freeze("owned-array-claim-missing"))?;
            if acquired != claim_origin || frame != claim_frame {
                return Err(freeze("owned-array-normal-projection-drift"));
            }
            if holds_arrays {
                check_fault_chain(bindings, claim_fault, frame, None, &fresh_array::release_array_first_v1(*array, &expected))?;
            } else {
                check_fault_chain(bindings, claim_fault, frame, Some(*array), &expected)?;
            }
        }
        Ok(())
    }
}
/// The literal's LiteralAppend Invokes in recorded order: receiver, value,
/// fault frame and Fault landing.
/// The construction's LiteralAppend Invokes: the binding, receiver, value,
/// frame and Fault landing of each.
fn literal_appends(
    bindings: &[(BasicBlockId, MirInstruction)],
) -> Vec<(&(BasicBlockId, MirInstruction), ValueId, &crate::mir::instruction::ArrayElementWriteValueV1, ValueId, BasicBlockId)> {
    bindings.iter().filter_map(|binding| match &binding.1 {
        MirInstruction::Invoke {
            operation: InvokeOperation::ArrayElementWrite {
                kind: crate::mir::ArrayElementWriteKind::LiteralAppend,
                producer: crate::mir::ArrayWriteProducerKind::Literal,
                receiver, index: None, value, ..
            },
            fault_frame, fault_landing, ..
        } => Some((binding, *receiver, value, *fault_frame, *fault_landing)),
        _ => None,
    }).collect()
}
/// The temporary Texts ended on the straight path from `at`, in order.
fn text_ends_after_v1(bindings: &[(BasicBlockId, MirInstruction)], mut at: BasicBlockId) -> Vec<ValueId> {
    let mut ends = Vec::new();
    for _ in 0..bindings.len() {
        let mut rows = bindings.iter().filter(|(block, _)| *block == at).map(|(_, instruction)| instruction);
        match (rows.next(), rows.next()) {
            (Some(MirInstruction::Jump { target, edge_args: None }), None) => at = *target,
            (Some(MirInstruction::Invoke {
                operation: InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::End { value }),
                normal_landing, ..
            }), None) => {
                ends.push(*value);
                at = *normal_landing;
            }
            _ => break,
        }
    }
    ends
}
/// Validate both outcomes of each cleanup step against the original release
/// sequence; a pre-Claim storage release is allowed only before that sequence.
pub(super) fn check_fault_chain(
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
    /// The physical holder comes only from its exact source-selected Claim and
    /// installed LOCAL. A matching runtime type or raw value cannot substitute.
    pub(crate) fn live_owned_array_read_value_v1(
        &self,
        source: &crate::mir::normal_callable_semantic_package::OwnedArrayReadSourceLoanV1,
    ) -> Result<ValueId, String> {
        if source.recipe.original_read_v1(source.site()).is_none() {
            return Err(freeze("owned-array-read-foreign-source"));
        }
        self.live_owned_array_recipe_value_v1(&source.recipe)
    }
    pub(crate) fn live_owned_array_append_value_v1(
        &self,
        source: &crate::mir::normal_callable_semantic_package::OwnedArrayAppendSourceLoanV1,
    ) -> Result<ValueId, String> {
        if let Some(recipe) = source.typed_recipe() {
            if recipe.original_append_v1(source.site()).is_none() {
                return Err(freeze("owned-array-append-foreign-source"));
            }
            return self.live_owned_array_recipe_value_v1(recipe);
        }
        let holder = source
            .observed_holder_v1()
            .ok_or_else(|| freeze("owned-array-append-source-missing"))?;
        let current = self
            .named_append_array_observation_v1(source.site())?
            .ok_or_else(|| freeze("owned-array-append-source-missing"))?;
        if !source.matches_append_observation_v1(&current)
            || holder.append_candidate(source.site()).as_ref() != Some(&source.candidate())
        {
            return Err(freeze("owned-array-append-source-drift"));
        }
        self.live_named_array_holder_value_v1(holder)
    }

    pub(crate) fn live_named_array_holder_value_v1(
        &self,
        holder: &NamedArrayHolderSourceLoanV1,
    ) -> Result<ValueId, String> {
        let construction = holder.construction();
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get(&construction) else {
            return Err(freeze("owned-array-holder-not-claimed"));
        };
        if row.source.named_holder_source() != Some(&holder.original_allocation_v1()) {
            return Err(freeze("owned-array-holder-drift"));
        }
        if let Some((binding, site)) = holder.share_v1() {
            let home = crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Acquired {
                binding: *binding, site: site.clone(),
            };
            let share = super::installed_source_home(&rows, &home)
                .map_err(|_| freeze("owned-array-holder-not-installed"))?;
            if share.counted_target() != Some(crate::mir::instruction::CountedBoxTargetV1::Array) {
                return Err(freeze("owned-array-holder-drift"));
            }
            return share.local().ok_or_else(|| freeze("owned-array-holder-not-installed"));
        }
        row.local()
            .ok_or_else(|| freeze("owned-array-holder-not-installed"))
    }
    pub(crate) fn has_owned_array_append_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<bool, String> {
        if self.array_holder_lifecycles
            .borrow()
            .values()
            .any(|recipe| recipe.original_append_v1(site).is_some())
        {
            return Ok(true);
        }
        Ok(self.named_append_array_observation_v1(site)?.is_some())
    }
    pub(crate) fn named_append_array_observation_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1>,
        String,
    > {
        let Some(flow) = self
            .completion_for_owner(site.owner())
            .and_then(|completion| completion.cleanup().root_flow())
        else {
            return Ok(None);
        };
        let mut matches = flow.named_arrays().iter().filter(|observation| {
            matches!(observation,
                crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Append {
                    source, call, ..
                } if call == site && source.binding().owner() == site.owner()
                    && (source.owns_plain_values_v1() || source.owns_counted_maps_v1()))
        });
        let Some(observation) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err(freeze("owned-array/carrier-append-ambiguous"));
        }
        let crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Append {
            source,
            call,
            candidate,
            availability,
            ..
        } = observation
        else {
            unreachable!("filtered Dynamic carrier Append")
        };
        if call != site
            || source.append_candidate(call).as_ref() != Some(candidate)
            || source.append_receiver_v1(call).is_none()
            || !source.original_append_sites_v1().iter().any(|append| append == site)
        {
            return Err(freeze("owned-array/carrier-append-source-drift"));
        }
        availability
            .as_ref()
            .map_err(|_| freeze("owned-array/carrier-append-unavailable"))?;
        Ok(Some(observation.clone()))
    }
    pub(crate) fn owned_array_append_unwind_v1(
        &self,
        source: &crate::mir::normal_callable_semantic_package::OwnedArrayAppendSourceLoanV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        self.live_owned_array_append_value_v1(source)?;
        // All Call/Append inputs retain acquisition order. The existing unwind
        // owner alone converts that source order to newest-first execution.
        self.prior_home_unwind_for(source.prior_homes()?)
    }
    pub(super) fn live_owned_array_recipe_value_v1(
        &self,
        recipe: &Rc<super::super::ArrayHolderLifecycleRecipeV1>,
    ) -> Result<ValueId, String> {
        let recipes = self.array_holder_lifecycles.borrow();
        if !recipes
            .get(&recipe.holder())
            .is_some_and(|original| Rc::ptr_eq(original, recipe))
        {
            return Err(freeze("owned-array-foreign-source"));
        }
        let rows = self.local_commits.borrow();
        let site = OwnedExprSiteV1::new(recipe.owner(), recipe.construction().clone());
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get(&site) else {
            return Err(freeze("owned-array-holder-not-claimed"));
        };
        if !row
            .source
            .typed_recipe()
            .is_some_and(|original| Rc::ptr_eq(original, recipe))
            || row.descriptor() != recipe.slot_descriptor_v1()
        {
            return Err(freeze("owned-array-holder-drift"));
        }
        row.local()
            .ok_or_else(|| freeze("owned-array-holder-not-installed"))
    }
    pub(crate) fn record_owned_array_read_v1(
        &self,
        read: Rc<super::owned_array_read::EmittedOwnedArrayReadV1>,
    ) -> Result<(), String> {
        let source = read.source();
        self.live_owned_array_read_value_v1(source)?;
        let site = OwnedExprSiteV1::new(
            source.holder().owner(),
            source.recipe.construction().clone(),
        );
        let mut rows = self.local_commits.borrow_mut();
        let Some(LocalCommitV1::OwnedArray(row)) = rows.get_mut(&site) else {
            return Err(freeze("owned-array-read-holder-missing"));
        };
        insert_free_v1(&mut row.reads, source.site().clone(), read, || freeze("owned-array-read-duplicate"))
    }
    pub(crate) fn owned_array_read_fault_unwind_v1(
        &self,
        call: &OwnedExprSiteV1,
        read: &crate::mir::normal_callable_semantic_package::OwnedArrayReadSourceLoanV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let observation = self
            .lexical_i64_call_source(call)
            .ok_or_else(|| freeze("owned-array-read-call-source-missing"))?;
        if call.owner() != read.site().owner()
            || observation.arguments().iter().filter(|argument| matches!(argument,
                crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::BorrowedActual { site, .. }
                    if site == read.site().site())).count() != 1
            || observation.prior_homes().iter().filter(|binding| binding.binding() == read.holder()).count() != 1
        {
            return Err(freeze("owned-array-read-live-prefix-drift"));
        }
        self.live_owned_array_read_value_v1(read)?;
        self.prior_home_unwind_for(observation.prior_homes())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    /// Pre-install semantic reconstruction borrows the once-issued recipe; it
    /// never creates an installed package or substitutes an executable Get.
    pub(in crate::mir::normal_callable_semantic_package) fn retained_owned_array_read_source_v1(
        &self,
        original: &super::super::lexical_instance_call::ArrayElementSourceLoanV1,
    ) -> Result<
        Option<crate::mir::normal_callable_semantic_package::OwnedArrayReadSourceLoanV1>,
        String,
    > {
        let recipes = self.array_holder_lifecycles.borrow();
        let Some(recipe) = recipes.get(&original.holder()) else {
            return Ok(None);
        };
        if recipe.original_read_v1(original.read()) != Some(original) {
            return Err(freeze("owned-array-read-original-loan-drift"));
        }
        crate::mir::normal_callable_semantic_package::OwnedArrayReadSourceLoanV1::from_original_recipe_v1(
            Rc::clone(recipe), original.read().clone(),
        ).map(Some)
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn require_original_array_ingress_v1(
        &self,
        ingress: &super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1,
    ) -> Result<(), String> {
        let original = self
            .require_borrowed_formal_ingress_v1(|| freeze("owned-array-original-ingress-missing"))?;
        if !std::ptr::eq(original, ingress) {
            return Err(freeze("owned-array-foreign-ingress"));
        }
        Ok(())
    }
}

#[path = "owned_array_holder.rs"]
mod holder;
pub(crate) use holder::EmittedOwnedArrayHolderV1;
