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
    Shared(std::rc::Rc<SharedLocalCommitV1>),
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
            | Self::Shared(_) => None,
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
            | Self::Shared(_) => None,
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
            | Self::Shared(_) => None,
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
            | Self::Shared(_) => None,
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
            | Self::Shared(_) => None,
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
            | Self::Shared(_) => None,
        }
    }
    pub(super) fn new_box_source(&self) -> Option<&crate::parser::ParserOrdinaryBoxSourceRowV1> {
        match self {
            Self::Ordinary(row) => Some(&row.box_source),
            Self::Result(row) => Some(&row.box_source),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) => None,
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
            Self::Ordinary(row) => Some(&row.argument_rows),
            Self::Result(row) => Some(&row.argument_rows),
            Self::Map(_)
            | Self::CallReceived(_)
            | Self::OwnedArray(_)
            | Self::TextResidence(_)
            | Self::DynamicCarrierResidence(_)
            | Self::Shared(_) => None,
        }
    }
    pub(super) fn binding(&self) -> Option<BindingRefV1> {
        match self {
            Self::Ordinary(row) => Some(row.binding),
            // A returned construction installs no local destination.
            Self::Result(_) => None,
            Self::Map(row) => row.binding,
            Self::CallReceived(row) => Some(row.binding),
            Self::OwnedArray(row) => Some(row.binding()),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.binding),
            Self::Shared(row) => Some(row.binding),
        }
    }
    pub(super) fn owner(&self) -> FunctionOwnerIdV1 {
        match self {
            Self::Ordinary(row) => row.binding.owner(),
            Self::Result(row) => row.site.owner(),
            Self::Map(row) => row.owner,
            Self::CallReceived(row) => row.owner,
            Self::OwnedArray(row) => row.owner(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.binding.owner(),
            Self::Shared(row) => row.binding.owner(),
        }
    }
    pub(super) fn declaration(&self) -> Option<&SourceBindingSiteV1> {
        match self {
            Self::Ordinary(row) => Some(&row.declaration),
            Self::Result(_) => None,
            Self::Map(row) => row.declaration.as_ref(),
            Self::CallReceived(row) => Some(&row.declaration),
            Self::OwnedArray(row) => Some(row.declaration()),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.declaration.as_ref(),
            Self::Shared(row) => Some(&row.declaration),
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
            Self::Shared(_) => true,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn installs(
        &self,
        binding: BindingRefV1,
    ) -> bool {
        match self {
            Self::Ordinary(row) => row.installs(binding),
            Self::Result(_) => false,
            Self::Map(row) => row.binding == Some(binding) && row.local().is_some(),
            Self::OwnedArray(row) => row.binding() == binding && row.local().is_some(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => row.binding == binding,
            Self::Shared(row) => row.binding == binding,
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
            Self::Result(_) => None,
            Self::Map(row) => row.local(),
            Self::CallReceived(row) => row.local(),
            Self::OwnedArray(row) => row.local(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.local),
            Self::Shared(row) => Some(row.local),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn ordinary_object(
        &self,
    ) -> Option<CanonicalObjectIdV1> {
        self.ordinary().map(NewLocalCommitV1::object)
    }
    pub(super) fn initializer(&self) -> Option<ValueId> {
        match self {
            Self::Ordinary(row) => row.emission.completed_initializer(),
            Self::Result(_) => None,
            Self::Map(row) => row.initializer(),
            Self::CallReceived(row) => row.initializer(),
            Self::OwnedArray(row) => row.initializer(),
            Self::TextResidence(row) | Self::DynamicCarrierResidence(row) => Some(row.value),
            Self::Shared(row) => Some(row.local),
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
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) | Self::Shared(_) => {
                unreachable!("initializer Home publishes only through its completed Local receipt")
            }
        }
    }
    /// Default-off diagnostic text for a Home whose End operations are unavailable.
    pub(in crate::mir::normal_callable_semantic_package) fn end_unavailable_reason(
        &self,
    ) -> String {
        match self {
            Self::Ordinary(row) => format!(
                "ordinary destruction_complete={} children_known={} emission={}",
                row.destruction
                    .supports_complete_execution(row.children.is_some()),
                row.children.is_some(),
                match &row.emission {
                    NewEmissionProgress::Unprepared => "unprepared",
                    NewEmissionProgress::RetainedUnavailable { .. } => "retained-unavailable",
                    NewEmissionProgress::Prepared { .. } => "prepared",
                    NewEmissionProgress::Emitting => "emitting",
                    NewEmissionProgress::Emitted { .. } => "emitted",
                }
            ),
            Self::Result(_) => "result".to_owned(),
            Self::Map(_) => "map".to_owned(),
            Self::OwnedArray(_) => "owned-array".to_owned(),
            Self::TextResidence(_) => "text-residence".to_owned(),
            Self::DynamicCarrierResidence(_) => "dynamic-carrier".to_owned(),
            Self::Shared(_) => "shared".to_owned(),
            Self::CallReceived(_) => "call-received".to_owned(),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn end_available(&self) -> bool {
        match self {
            Self::Ordinary(row) => {
                let destruction_ok = row
                    .destruction
                    .supports_complete_execution(row.children.is_some());
                destruction_ok && matches!(row.emission, NewEmissionProgress::Emitted { .. })
            }
            // Ownership leaves with the caller; the callee never ends the
            // returned object.
            Self::Result(_) => false,
            Self::Map(row) => row.local().is_some(),
            Self::OwnedArray(row) => row.local().is_some(),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) => true,
            Self::Shared(_) => true,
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
                                packet: Some(_),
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
            Self::Ordinary(row) => row
                .end_plan()
                .into_vec()
                .into_iter()
                .map(|(s, op)| (s, op.into()))
                .collect(),
            Self::Result(_) => unreachable!("returned object has no caller-side `End` here"),
            Self::Map(row) => {
                let map = row.local().expect("installed Map");
                Box::new([(
                    super::root_home::RootHomeReleaseSubjectV1::Binding(
                        row.binding.expect("installed Map binding"),
                    ),
                    InvokeOperation::Map(crate::mir::instruction::MapInvokeOperation::End { map })
                        .into(),
                )])
            }
            Self::CallReceived(row) => row
                .end_plan()
                .into_vec()
                .into_iter()
                .map(|(s, op)| (s, op.into()))
                .collect(),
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
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_)
        ) && self.owner() == owner
            && matches!(self.declaration(),
            Some(SourceBindingSiteV1::Local { statement, .. }) if statement.node() == site)
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn construction(
        &self,
    ) -> &crate::mir::normal_callable_semantic_package::ConstructionEligibilityV1 {
        match self {
            Self::Ordinary(row) => (&row.construction),
            Self::Result(row) => row.construction(),
            Self::Map(_) => panic!("map row has no construction eligibility"),
            Self::TextResidence(_) | Self::DynamicCarrierResidence(_) | Self::Shared(_) => {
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
