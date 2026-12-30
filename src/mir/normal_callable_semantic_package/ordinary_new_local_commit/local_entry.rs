//! Shared physical Home lookup and local installation in the existing ledger.
use super::*;

/// One installed Shared handle and its source-issued physical bindings.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct SharedLocalCommitV1 {
    pub(super) source:
        std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
    pub(super) payload_source:
        crate::mir::resolved_semantics::home_new_prefix::SharedPayloadSourceV1,
    pub(super) prior_homes: Box<[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1]>,
    pub(super) binding: BindingRefV1,
    pub(super) declaration: SourceBindingSiteV1,
    pub(super) descriptor: crate::mir::instruction::SharedDescriptorV1,
    pub(super) payload: ValueId,
    pub(super) local: ValueId,
    pub(super) bindings: Vec<(BasicBlockId, MirInstruction)>,
}

/// One independently acquired direct Box binding.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct CountedBindingLocalV1 {
    pub(super) effect: crate::mir::resolved_semantics::home_new_prefix::AcquireBoxShareV1,
    declaration: Option<SourceBindingSiteV1>,
    local: ValueId,
    pub(super) bindings: Vec<(BasicBlockId, MirInstruction)>,
    initializer_bindings: usize,
    pub(super) map_store_ranges: std::collections::BTreeMap<OwnedExprSiteV1, std::ops::Range<usize>>,
}

impl CountedBindingLocalV1 {
    pub(super) fn retain(&self) -> Result<&(BasicBlockId, MirInstruction), String> {
        use crate::mir::instruction::CountedBoxInvokeOperation;
        let mut rows = self.bindings[..self.initializer_bindings].iter().filter(|(_, instruction)| {
            let MirInstruction::Invoke { operation, .. } = instruction else { return false; };
            matches!(operation, InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain { .. }))
        });
        let row = rows.next().ok_or_else(|| freeze("counted-binding/retain-missing"))?;
        if rows.next().is_some() {
            return Err(freeze("counted-binding/retain-duplicate"));
        }
        Ok(row)
    }

    pub(super) fn validate(
        &self, ledger: &OrdinaryNewClaimLedgerV1, function: &MirFunction,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        use crate::mir::instruction::CountedBoxInvokeOperation;
        let owner = self.effect.destination.owner();
        let (source, effect, support, unwind) = ledger
            .prepare_counted_binding_v1(owner, self.effect.statement.node())?
            .ok_or_else(|| freeze("counted-binding/source-missing"))?;
        if effect != self.effect || source.root().initializer().map(|row| row.declaration_site()) != self.declaration.as_ref() {
            return Err(freeze("counted-binding/source-drift"));
        }
        for (block, instruction) in self.bindings.iter().skip(self.initializer_bindings) {
            if !super::physical_boundary::check_binding(function, projection, *block, instruction)? {
                return Err(freeze("map-store-physical-drift"));
            }
        }
        let retain = self.retain()?;
        let unwind = super::FaultOrderV1::locals(unwind);
        let fault_path = BodyFaultPath::projected(ledger, function, owner, projection)?;
        let support = if let Some(read) = &effect.slot_read {
            use crate::mir::resolved_semantics::home_new_prefix::CountedMapSlotReadV1;
            use crate::mir::instruction::{OwnedArrayInvokeOperation as Array, OwnedArraySlotDescriptorV1};
            let required = |original: &(BasicBlockId, MirInstruction), what: &str| {
                match projection {
                    Some(projection) => projection.required_recorded_binding(original, what),
                    None if super::physical_boundary::check_binding(function, None, original.0, &original.1)? => Ok(original.clone()),
                    None => Err(freeze(what)),
                }
            };
            let mut ops = self.bindings[..self.initializer_bindings].iter().filter(|(_, instruction)| {
                let MirInstruction::Invoke { operation, .. } = instruction else { return false; };
                operation.normal_result_kind() == Some(crate::mir::instruction::InvokeNormalResultKind::BorrowedNullableHandle)
            });
            let original = ops.next().ok_or_else(|| freeze("counted-binding/array-read-missing"))?;
            let MirInstruction::Invoke { operation, fault_frame, fault_landing, normal_landing } = &original.1
                else { unreachable!("filtered slot read"); };
            let valid = match (read, operation) {
                (CountedMapSlotReadV1::Array(read), InvokeOperation::OwnedArray(Array::Get {
                    array, descriptor, index,
                })) if *array == support && *descriptor == OwnedArraySlotDescriptorV1::counted_map(false) => {
                    required(&(original.0, MirInstruction::Const {
                        dst: *index, value: crate::mir::ConstValue::Integer(read.index),
                    }), "counted-binding/array-index-drift")?;
                    true
                }
                (CountedMapSlotReadV1::Map { key, .. }, InvokeOperation::Map(
                    crate::mir::instruction::MapInvokeOperation::BorrowCounted { map, utf8 }
                )) => *map == support && utf8.as_str() == key.as_ref(),
                _ => false,
            };
            if !valid || *normal_landing != retain.0 || ops.next().is_some() {
                return Err(freeze("counted-binding/slot-read-drift"));
            }
            let (read_block, actual) = required(original, "counted-binding/array-read-drift")?;
            let MirInstruction::Invoke {
                fault_frame: read_frame, fault_landing: read_fault, normal_landing: read_normal, ..
            } = actual else { return Err(freeze("counted-binding/array-read-fault-drift")); };
            if !matches!(&retain.1, MirInstruction::Invoke { fault_frame: frame, fault_landing: fault, .. }
                if frame == fault_frame && fault == fault_landing)
                || read_normal == read_fault
                || function.get_block(read_block).and_then(|row| row.terminator.as_ref()) != Some(&actual)
            {
                return Err(freeze("counted-binding/array-read-fault-drift"));
            }
            BodyFaultPath::validate_inlet_v1(function, read_block, read_fault, read_frame, &unwind, &fault_path)?;
            let mut results = self.bindings.iter().filter_map(|(block, ins)| match ins {
                MirInstruction::InvokeNormalResult { invoke_block, dst } if *invoke_block == original.0 && block == normal_landing => Some((*dst, (*block, ins.clone()))),
                _ => None,
            });
            let (value, result) = results.next().ok_or_else(|| freeze("counted-binding/array-read-result"))?;
            if results.next().is_some() {
                return Err(freeze("counted-binding/array-read-result-drift"));
            }
            required(&result, "counted-binding/array-read-result-drift")?;
            value
        } else { support };
        let copy = MirInstruction::Copy { dst: self.local, src: support };
        if !self.bindings.contains(&(retain.0, copy.clone())) {
            return Err(freeze("counted-binding/copy-drift"));
        }
        let (block, invoke) = match projection {
            Some(projection) => {
                projection.required_recorded_binding(&(retain.0, copy), "counted-binding/copy")?;
                projection.required_recorded_binding(retain, "counted-binding/retain")?
            }
            None => {
                if !super::physical_boundary::check_binding(function, None, retain.0, &copy)? {
                    return Err(freeze("counted-binding/copy-drift"));
                }
                retain.clone()
            }
        };
        let MirInstruction::Invoke {
            operation: InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain { object, value, nullable }),
            fault_frame, fault_landing, normal_landing,
        } = &invoke else {
            return Err(freeze("counted-binding/retain-drift"));
        };
        if *object != effect.object || *value != self.local || *nullable != effect.nullable || normal_landing == fault_landing
            || function.get_block(block).and_then(|row| row.terminator.as_ref()) != Some(&invoke)
        {
            return Err(freeze("counted-binding/retain-drift"));
        }
        BodyFaultPath::validate_inlet_v1(function, block, *fault_landing, *fault_frame, &unwind, &fault_path)
    }
}

/// Installed binding and exact source identity. The prefix owns the
/// ExpressionEmission; this row supplies Home lookup and cleanup operands.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct PublishedExpressionHomeV1 {
    binding: BindingRefV1,
    declaration: Option<SourceBindingSiteV1>,
    local: ValueId,
    value: ValueId,
    text: Option<crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1>,
}

impl PublishedExpressionHomeV1 {
    pub(super) fn matches_text_v1(
        &self,
        acquisition: &crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1,
    ) -> bool {
        self.text.as_ref().is_some_and(|original| original.same_source(acquisition))
    }
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) enum LocalCommitV1 {
    Ordinary(NewLocalCommitV1),
    Result(NewResultCommitV1),
    Map(MapLocalProgress),
    OwnedArray(OwnedArrayLocalProgress),
    CallReceived(CallReceivedCommitV1),
    TextResidence(PublishedExpressionHomeV1),
    DynamicCarrierResidence(PublishedExpressionHomeV1),
    /// The carrier a lexical rebinding wrote, by its value site. It installs
    /// no Home; its End is owed after the emission packets have moved on.
    ReboundCarrier { owner: FunctionOwnerIdV1, value: ValueId },
    Shared(std::rc::Rc<SharedLocalCommitV1>),
    Counted(CountedBindingLocalV1),
}
impl LocalCommitV1 {
    pub(super) fn ordinary(&self) -> Option<&NewLocalCommitV1> {
        match self {
            Self::Ordinary(row) => Some(row),
            Self::Result(_)
            | Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn ordinary_mut(&mut self) -> Option<&mut NewLocalCommitV1> {
        match self {
            Self::Ordinary(row) => Some(row),
            Self::Result(_)
            | Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn result(&self) -> Option<&NewResultCommitV1> {
        match self {
            Self::Result(row) => Some(row),
            Self::Ordinary(_)
            | Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn result_mut(&mut self) -> Option<&mut NewResultCommitV1> {
        match self {
            Self::Result(row) => Some(row),
            Self::Ordinary(_)
            | Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    /// Shared emission-state access for ordinary and result rows — the
    /// physical emit/record/complete path is one, only the destination
    /// handling differs.
    pub(super) fn new_emission(&self) -> Option<&NewEmissionProgress> {
        match self {
            Self::Ordinary(row) => Some(&row.emission),
            Self::Result(row) => Some(&row.emission),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn new_emission_mut(&mut self) -> Option<&mut NewEmissionProgress> {
        match self {
            Self::Ordinary(row) => Some(&mut row.emission),
            Self::Result(row) => Some(&mut row.emission),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn new_box_source(&self) -> Option<&crate::parser::ParserOrdinaryBoxSourceRowV1> {
        match self {
            Self::Ordinary(row) => Some(&row.original.box_source),
            Self::Result(row) => Some(&row.original.box_source),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn new_argument_rows(
        &self,
    ) -> Option<
        &Result<
            Box<[super::super::OrdinaryNewTrivialArgumentV1]>,
            crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
        >,
    > {
        match self {
            Self::Ordinary(row) => Some(&row.original.argument_rows),
            Self::Result(row) => Some(&row.original.argument_rows),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => None,
        }
    }
    pub(super) fn binding(&self) -> Option<BindingRefV1> {
        match self {
            Self::Ordinary(row) => Some(row.binding),
            // A returned construction installs no local destination.
            Self::Result(_) | Self::ReboundCarrier { .. } => None,
            Self::Map(row) => row.binding,
            Self::CallReceived(row) => Some(row.binding),
            Self::OwnedArray(row) => Some(row.binding()),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.binding),
            Self::Shared(row) => Some(row.binding),
            Self::Counted(row) => Some(row.effect.destination),
        }
    }
    pub(super) fn owner(&self) -> FunctionOwnerIdV1 {
        match self {
            Self::Ordinary(row) => row.binding.owner(),
            Self::Result(row) => row.site.owner(),
            Self::ReboundCarrier { owner, .. } => *owner,
            Self::Map(row) => row.owner,
            Self::CallReceived(row) => row.owner,
            Self::OwnedArray(row) => row.owner(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.binding.owner(),
            Self::Shared(row) => row.binding.owner(),
            Self::Counted(row) => row.effect.destination.owner(),
        }
    }
    pub(super) fn declaration(&self) -> Option<&SourceBindingSiteV1> {
        match self {
            Self::Ordinary(row) => Some(&row.declaration),
            Self::Result(_) | Self::ReboundCarrier { .. } => None,
            Self::Map(row) => row.declaration.as_ref(),
            Self::CallReceived(row) => Some(&row.declaration),
            Self::OwnedArray(row) => Some(row.declaration()),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.declaration.as_ref(),
            Self::Shared(row) => Some(&row.declaration),
            Self::Counted(row) => row.declaration.as_ref(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn is_complete(&self) -> bool {
        match self {
            Self::Ordinary(row) => row.is_complete(),
            Self::Result(row) => row.is_complete(),
            Self::Map(row) => row.is_complete(),
            Self::CallReceived(row) => row.is_complete(),
            Self::OwnedArray(row) => row.is_complete(),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) => true,
            Self::Shared(_) | Self::Counted(_) | Self::ReboundCarrier { .. } => true,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn installs(
        &self,
        binding: BindingRefV1,
    ) -> bool {
        match self {
            Self::Ordinary(row) => row.installs(binding),
            Self::Result(_) | Self::ReboundCarrier { .. } => false,
            Self::Map(row) => row.binding == Some(binding) && row.local().is_some(),
            Self::OwnedArray(row) => row.binding() == binding && row.local().is_some(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.binding == binding,
            Self::Shared(row) => row.binding == binding,
            Self::Counted(row) => row.effect.destination == binding,
            Self::CallReceived(row) => row.binding == binding && row.local().is_some(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn installs_ordinary(
        &self,
        binding: BindingRefV1,
    ) -> bool {
        self.ordinary().is_some_and(|row| row.installs(binding))
    }
    pub(super) fn local(&self) -> Option<ValueId> {
        match self {
            Self::Ordinary(row) => row.emission.local(),
            // `Checked { local }` on a result row marks the emitted object
            // value itself; no physical local binding exists to expose.
            Self::Result(_) | Self::ReboundCarrier { .. } => None,
            Self::Map(row) => row.local(),
            Self::CallReceived(row) => row.local(),
            Self::OwnedArray(row) => row.local(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.local),
            Self::Shared(row) => Some(row.local),
            Self::Counted(row) => Some(row.local),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn ordinary_object(
        &self,
    ) -> Option<CanonicalObjectIdV1> {
        match self {
            Self::Counted(row) => row.effect.object.object(),
            _ => self.ordinary().map(NewLocalCommitV1::object),
        }
    }
    pub(super) fn counted_target(&self) -> Option<crate::mir::instruction::CountedBoxTargetV1> {
        use crate::mir::instruction::{CountedBoxTargetV1, MapPlacementV1};
        match self {
            Self::Counted(row) => Some(row.effect.object),
            Self::Map(row) if row.placement == MapPlacementV1::DirectCounted => Some(CountedBoxTargetV1::Map),
            Self::OwnedArray(row) if row.is_counted_local_v1() => Some(CountedBoxTargetV1::Array),
            _ => self.ordinary_object().map(CountedBoxTargetV1::Object),
        }
    }

    pub(super) fn initializer(&self) -> Option<ValueId> {
        match self {
            Self::Ordinary(row) => row.emission.completed_initializer(),
            Self::Result(_) | Self::ReboundCarrier { .. } => None,
            Self::Map(row) => row.initializer(),
            Self::CallReceived(row) => row.initializer(),
            Self::OwnedArray(row) => row.initializer(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.value),
            Self::Shared(row) => Some(row.local),
            Self::Counted(row) => Some(row.local),
        }
    }
    pub(super) fn install(&mut self, local: ValueId) {
        match self {
            Self::Ordinary(row) => row.emission.install(local),
            Self::Result(_) => {
                let _ = local;
                unreachable!("result-position `new` claims install no local")
            }
            Self::Map(row) => row.install(local),
            Self::CallReceived(row) => row.install(local),
            Self::OwnedArray(row) => row.install(local),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) | Self::Shared(_) | Self::Counted(_)
            | Self::ReboundCarrier { .. } => {
                unreachable!("initializer Home publishes only through its completed Local receipt")
            }
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn end_available(&self) -> bool {
        match self {
            Self::Ordinary(row) => {
                let destruction_ok = row
                    .original.destruction
                    .supports_complete_execution(row.original.children.is_some());
                destruction_ok && matches!(row.emission, NewEmissionProgress::Emitted { .. })
            }
            // Ownership leaves with the caller; the callee never ends the
            // returned object.
            Self::Result(_) | Self::ReboundCarrier { .. } => false,
            Self::Map(row) => row.local().is_some(),
            Self::OwnedArray(row) => row.local().is_some(),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) => true,
            Self::Shared(_) | Self::Counted(_) => true,
            // The caller received an owned handle; it owes one release.
            // `Some(None)` children mean an owned object without residence
            // proof — never releasable here.
            Self::CallReceived(row) => {
                row.local().is_some()
                    && !matches!(row.end_children, Some(None))
                    && (row.field_support_parents.is_none()
                        || matches!(
                            row.progress,
                            CallReceivedProgress::Emitted {
                                detail: Some(_),
                                ..
                            }
                        ))
            }
        }
    }
    /// Teardown plan in source-issued execution order: owned field
    /// residences in reverse declaration order, then the home's own
    /// release. Each pair carries the root-exit origin subject so prepare
    /// and validation never re-derive the plan from MIR.
    pub(super) fn end_plan(
        &self,
    ) -> Box<
        [(
            super::root_home::RootHomeReleaseSubjectV1,
            HomeCleanupActionV1,
        )],
    > {
        match self {
            Self::Ordinary(row) => row.end_plan(),
            Self::Result(_) => unreachable!("returned object has no caller-side `End` here"),
            Self::ReboundCarrier { .. } => unreachable!("a rebinding installs no Home"),
            Self::Map(row) => {
                let map = row.local().expect("installed Map");
                Box::new([(
                    super::root_home::RootHomeReleaseSubjectV1::Binding(
                        row.binding.expect("installed Map binding"),
                    ),
                    super::map::map_cleanup(row.placement, map),
                )])
            }
            Self::CallReceived(row) => row.end_plan(),
            Self::OwnedArray(row) => row.end_plan(),
            Self::TextResidence(row) => Box::new([(
                root_home::RootHomeReleaseSubjectV1::Binding(row.binding),
                InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::End {
                    value: row.local,
                })
                .into(),
            )]),
            Self::DynamicCarrierResidence(row) => Box::new([(
                root_home::RootHomeReleaseSubjectV1::Binding(row.binding),
                InvokeOperation::DynamicCarrierEnd { carrier: row.local }.into(),
            )]),
            Self::Counted(row) => Box::new([(
                root_home::RootHomeReleaseSubjectV1::Binding(row.effect.destination),
                counted_release(row.effect.object, row.local, row.effect.nullable),
            )]),
            Self::Shared(row) => Box::new([(
                root_home::RootHomeReleaseSubjectV1::Binding(row.binding),
                InvokeOperation::Shared(crate::mir::instruction::SharedInvokeOperation::Release {
                    descriptor: row.descriptor.clone(),
                    handle: row.local,
                })
                .into(),
            )]),
        }
    }
    /// The emitted operations alone — fault-unwind chains and map prefixes
    /// consume the same plan without origin subjects.
    pub(super) fn end_operations(&self) -> Vec<HomeCleanupActionV1> {
        self.end_plan()
            .into_vec()
            .into_iter()
            .map(|(_, operation)| operation)
            .collect()
    }
    pub(super) fn at_statement(&self, owner: FunctionOwnerIdV1, site: &SourceNodeSiteV1) -> bool {
        !matches!(
            self,
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) | Self::Counted(_)
        ) && self.owner() == owner
            && matches!(self.declaration(),
            Some(SourceBindingSiteV1::Local { statement, .. }) if statement.node() == site)
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn construction(
        &self,
    ) -> &crate::mir::normal_callable_semantic_package::ConstructionEligibilityV1 {
        match self {
            Self::Ordinary(row) => &row.original.construction,
            Self::Result(row) => row.construction(),
            Self::Map(_) => panic!("map row has no construction eligibility"),
            Self::ReboundCarrier { .. } => panic!("a rebound carrier constructs no object"),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) | Self::Shared(_) | Self::Counted(_) => {
                panic!("initializer residence has no object construction eligibility")
            }
            Self::OwnedArray(_) => {
                panic!("owned Array row has no ordinary construction eligibility")
            }
            Self::CallReceived(_) => {
                panic!("call-received row has no construction eligibility")
            }
        }
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn counted_binding_matches_v1(
        &self, site: &OwnedExprSiteV1, binding: BindingRefV1, object: CanonicalObjectIdV1,
    ) -> bool {
        matches!(self.local_commits.borrow().get(site),
            Some(LocalCommitV1::Counted(row))
                if row.effect.destination == binding && row.effect.object.object() == Some(object))
    }

    pub(super) fn counted_binding_source_v1(
        &self, owner: FunctionOwnerIdV1, statement: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<Option<(
        std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
        crate::mir::resolved_semantics::home_new_prefix::AcquireBoxShareV1,
        Vec<crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1>,
    )>, String> {
        self.unique_root_flow_row_v1(owner, |plan| {
            plan.counted_binding_v1()
                .filter(|(source, _, _)| source.root().statement().node() == statement)
                .map(|(source, effect, prior)| (source.clone(), effect.clone(), prior.to_vec()))
        }, "counted-binding/source-owner-or-duplicate")
    }

    pub(crate) fn prepare_counted_binding_v1(
        &self, owner: FunctionOwnerIdV1, statement: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<Option<(
        std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
        crate::mir::resolved_semantics::home_new_prefix::AcquireBoxShareV1,
        ValueId,
        Vec<HomeCleanupActionV1>,
    )>, String> {
        let source = self.counted_binding_source_v1(owner, statement)?;
        let Some((source, effect, prior)) = source else { return Ok(None); };
        let payload = {
            let mut homes = prior.iter().filter(|home| home.binding() == effect.support);
            let home = homes.next().ok_or_else(|| freeze("counted-binding/support-missing"))?;
            if homes.next().is_some() {
                return Err(freeze("counted-binding/support-duplicate"));
            }
            let rows = self.local_commits.borrow();
            let row = installed_source_home(&rows, home)
                .map_err(|_| freeze("counted-binding/support-not-installed"))?;
            use crate::mir::resolved_semantics::home_new_prefix::CountedMapSlotReadV1;
            let has_support = match &effect.slot_read {
                Some(CountedMapSlotReadV1::Array(read)) => matches!(row, LocalCommitV1::OwnedArray(_))
                    && row.local() == Some(self.live_named_array_holder_value_v1(&read.holder)?),
                Some(CountedMapSlotReadV1::Map { holder, .. }) => holder == home
                    && (matches!(row, LocalCommitV1::Map(_)) || row.counted_target() == Some(effect.object)),
                None => row.counted_target() == Some(effect.object),
            };
            if !has_support || !row.end_available() {
                return Err(freeze("counted-binding/support-drift"));
            }
            row.local().ok_or_else(|| freeze("counted-binding/support-not-installed"))?
        };
        Ok(Some((source, effect, payload, self.prior_home_unwind_for(&prior)?)))
    }

    pub(crate) fn publish_counted_binding_v1(
        &self, effect: crate::mir::resolved_semantics::home_new_prefix::AcquireBoxShareV1,
        declaration: Option<SourceBindingSiteV1>, local: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>, function: &MirFunction,
    ) -> Result<(), String> {
        use std::collections::btree_map::Entry;
        let site = effect.site.clone();
        let row = CountedBindingLocalV1 {
            effect, declaration, local, initializer_bindings: bindings.len(), bindings,
            map_store_ranges: Default::default(),
        };
        row.validate(self, function, None)?;
        match self.local_commits.borrow_mut().entry(site) {
            Entry::Vacant(entry) => {
                entry.insert(LocalCommitV1::Counted(row));
                Ok(())
            }
            Entry::Occupied(_) => Err(freeze("counted-binding/duplicate-install")),
        }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn counted_binding_writes_v1(
        &self, owner: FunctionOwnerIdV1, statement: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let (_, effect, _) = self.counted_binding_source_v1(owner, statement)?
            .ok_or_else(|| freeze("counted-binding/source-missing"))?;
        match self.local_commits.borrow().get(&effect.site) {
            Some(LocalCommitV1::Counted(row)) if row.effect == effect => {
                Ok(row.bindings[..row.initializer_bindings].to_vec())
            }
            _ => Err(freeze("counted-binding/receipt-missing")),
        }
    }

    /// Exact aliases of these opaque installed Homes preserve their physical
    /// identity. This grants no new Home and does not admit arbitrary handles.
    pub(crate) fn permits_installed_opaque_alias_v1(
        &self,
        binding: BindingRefV1,
        value: ValueId,
    ) -> Result<bool, String> {
        let rows = self.local_commits.borrow();
        for (site, row) in rows.iter() {
            if row.binding() != Some(binding) || row.local() != Some(value) {
                continue;
            }
            let context = CallValidationContextV1::Lowering(self);
            match row {
                LocalCommitV1::Map(_) => return Ok(true),
                LocalCommitV1::TextResidence(_) => {
                    self.published_text_residence_v1(site, context)?;
                    return Ok(true);
                }
                LocalCommitV1::DynamicCarrierResidence(_) => {
                    self.published_dynamic_residence_v1(site, context)?;
                    return Ok(true);
                }
                _ => {}
            }
        }
        Ok(false)
    }
}

/// Borrow the existing purpose packet; evaluation and provenance stay in it.
#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package) enum TextResidencePacketV1 {
    Initializer(std::rc::Rc<ExpressionEmissionV1<InitializerExpressionContractV1>>),
    Rebind(std::rc::Rc<ExpressionEmissionV1<root_home::BindingRebindExpressionContractV1>>),
}
impl TextResidencePacketV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn acquisition(
        &self,
    ) -> crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1 {
        match self {
            Self::Initializer(packet) => packet.frame().text_acquisition_v1(),
            Self::Rebind(packet) => packet.frame().text_acquisition_v1(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn binding(&self) -> BindingRefV1 {
        self.acquisition().binding()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn owner(&self) -> FunctionOwnerIdV1 {
        self.binding().owner()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn site(&self) -> OwnedExprSiteV1 {
        let acquisition = self.acquisition();
        OwnedExprSiteV1::new(self.owner(), acquisition.source().nodes()[0].site().clone())
    }
    fn declaration(&self) -> Option<&SourceBindingSiteV1> {
        match self {
            Self::Initializer(packet) => packet
                .frame()
                .source()
                .root()
                .initializer()
                .map(|row| row.declaration_site()),
            Self::Rebind(_) => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn value(&self) -> ValueId {
        match self {
            Self::Initializer(packet) => packet.value(),
            Self::Rebind(packet) => packet.value(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn local_value(&self) -> ValueId {
        match self {
            Self::Initializer(packet) => packet.local_value(),
            Self::Rebind(packet) => packet.value(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn root_acquisition_binding_v1(
        &self,
    ) -> Result<&(BasicBlockId, MirInstruction), String> {
        match self {
            Self::Initializer(packet) => packet.root_acquisition_binding_v1(),
            Self::Rebind(packet) => packet.root_acquisition_binding_v1(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn install_binding(
        &self,
    ) -> Option<&(BasicBlockId, MirInstruction)> {
        match self {
            Self::Initializer(packet) => packet.install_binding(),
            Self::Rebind(packet) => packet.install_binding(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_text_home(&self) -> bool {
        match self {
            Self::Initializer(packet) => packet.has_text_home(),
            Self::Rebind(packet) => packet.has_text_home(),
        }
    }
    pub(super) fn published_home_v1(&self) -> PublishedExpressionHomeV1 {
        PublishedExpressionHomeV1 {
            binding: self.binding(),
            declaration: self.declaration().cloned(),
            local: self.local_value(),
            value: self.value(),
            text: Some(self.acquisition()),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn same_packet(
        &self,
        other: &Self,
    ) -> bool {
        match (self, other) {
            (Self::Initializer(a), Self::Initializer(b)) => std::rc::Rc::ptr_eq(a, b),
            (Self::Rebind(a), Self::Rebind(b)) => std::rc::Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_paths(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        match self {
            Self::Initializer(packet) => packet.validate_paths(context, function, finishing),
            Self::Rebind(packet) => packet.validate_paths(context, function, finishing),
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package) enum DynamicCarrierResidencePacketV1 {
    Initializer(std::rc::Rc<ExpressionEmissionV1<InitializerExpressionContractV1>>),
}
impl DynamicCarrierResidencePacketV1 {
    fn initializer(&self) -> &std::rc::Rc<ExpressionEmissionV1<InitializerExpressionContractV1>> {
        match self {
            Self::Initializer(packet) => packet,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn binding(&self) -> BindingRefV1 {
        self.initializer().frame().binding()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn owner(&self) -> FunctionOwnerIdV1 {
        self.binding().owner()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn site(&self) -> OwnedExprSiteV1 {
        let packet = self.initializer();
        OwnedExprSiteV1::new(
            packet.frame().source().owner(),
            packet.frame().source().nodes()[0].site().clone(),
        )
    }
    fn declaration(&self) -> Option<&SourceBindingSiteV1> {
        self.initializer()
            .frame()
            .source()
            .root()
            .initializer()
            .map(|row| row.declaration_site())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn value(&self) -> ValueId {
        self.initializer().value()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn local_value(&self) -> ValueId {
        self.initializer().local_value()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_dynamic_carrier(&self) -> bool {
        self.initializer().has_dynamic_carrier()
    }
    pub(super) fn published_home_v1(&self) -> PublishedExpressionHomeV1 {
        PublishedExpressionHomeV1 {
            binding: self.binding(),
            declaration: self.declaration().cloned(),
            local: self.local_value(),
            value: self.value(),
            text: None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn same_packet(
        &self,
        other: &Self,
    ) -> bool {
        match (self, other) {
            (Self::Initializer(a), Self::Initializer(b)) => std::rc::Rc::ptr_eq(a, b),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_paths(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        self.initializer()
            .validate_paths(context, function, finishing)
    }
}

pub(super) fn counted_release(
    object: crate::mir::instruction::CountedBoxTargetV1,
    value: ValueId,
    nullable: bool,
) -> HomeCleanupActionV1 {
    InvokeOperation::CountedBox(crate::mir::instruction::CountedBoxInvokeOperation::release_share(
        object, value, nullable,
    )).into()
}
