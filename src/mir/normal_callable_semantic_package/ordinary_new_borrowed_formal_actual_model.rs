//! Actual value representations and source/executable phase validation.
use super::*;
use std::rc::Rc;

use super::argument_source::BorrowedExpressionActualSourceV1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BorrowedFormalActualSourceV1 {
    /// The exact original Get; no local destination or independent Home.
    Read(crate::mir::normal_callable_semantic_package::ReadActualSourceLoanV1),
    /// Borrow the computed Normal value; its enclosing Call owns the temporary
    /// lifetime. This is not a forwarded formal, local alias or new Home.
    Expression(BorrowedExpressionActualSourceV1),
    Integer(i64),
    Bool(bool),
    /// The exact `null` literal — tag `0` on the wire, never a zero
    /// payload borrowed from an integer or bool producer.
    Null,
    /// A caller-owned received nullable (`NullableObject(C)` call
    /// result): the ABI owner selects tag `0` or tag `3` at runtime;
    /// the sealed claim class is the sole class authority.
    ReceivedNullable {
        binding: BindingRefV1,
        class: Box<str>,
    },
    /// Original conditional result: Null/Fresh/Forward remain distinct at
    /// runtime. This class is source attribution, never an owned Home grant.
    ReceivedMixed {
        binding: BindingRefV1,
        class: Box<str>,
    },
    Scalar {
        binding: BindingRefV1,
        kind: SourceScalarKind,
    },
    /// Exact local object-handle read borrowed into the call. Its class comes
    /// from the same single-object source sum as the callee formal.
    LocalObjectBinding {
        binding: BindingRefV1,
        class: Box<str>,
    },
    TypedHome {
        moved: Option<crate::mir::resolved_semantics::ResolvedUnaryExpressionSourceV1>,
        binding: BindingRefV1,
        root: BindingRefV1,
        acquisition: OwnedExprSiteV1,
        class: Box<str>,
    },
    FreshTakenHome {
        acquisition: OwnedExprSiteV1,
        class: Box<str>,
    },
    EntryReceiver {
        binding: BindingRefV1,
        root: BindingRefV1,
        class: Box<str>,
    },
    /// The caller's own `DeclaredObject` formal passed through as an
    /// opaque actual — the caller's sealed parameter contract is the
    /// sole class authority; ordinary-borrowed `origins`/`forwards`
    /// drafts never cover declared formals.
    DeclaredFormal {
        binding: BindingRefV1,
        root: BindingRefV1,
        class: Box<str>,
    },
    Forwarded {
        binding: BindingRefV1,
        formal: BindingRefV1,
    },
}

impl BorrowedFormalActualSourceV1 {
    /// Retaining a qualified source is not an executable-actual phase change.
    /// The completed cohort must separately corroborate this exact frame.
    pub(in crate::mir::normal_callable_semantic_package) fn retain_expression_frame_v1(
        frame: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1,
        >,
    ) -> Result<Self, String> {
        BorrowedExpressionActualSourceV1::from_frame(frame).map(Self::Expression)
    }

    /// Original caller formal identity, not permission to select a physical
    /// borrowed entry. Declared formals must also join that caller's sealed
    /// entry values; EntryReceiver and TypedHome are different source roots.
    pub(crate) fn caller_formal_origin_v1(&self) -> Option<(BindingRefV1, BindingRefV1)> {
        match self {
            Self::Forwarded { binding, formal } => Some((*binding, *formal)),
            Self::DeclaredFormal { binding, root, .. } => Some((*binding, *root)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparedBorrowedFormalActualV1 {
    pub(crate) ordinal: u32,
    pub(crate) site: SourceExprSiteV1,
    pub(crate) formal: BindingRefV1,
    pub(crate) source: BorrowedFormalActualSourceV1,
}

/// Executable I64 evidence is bound to the operand already selected by the
/// actual constructor. Projection can check identity without inferring types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StaticExecutableArgumentV1 {
    argument: LocalCallArgumentV1,
    opaque_source: Option<BorrowedFormalActualSourceV1>,
    transport: StaticArgumentTransportV1,
}

impl StaticExecutableArgumentV1 {
    pub(super) fn issue(
        ingress: &PreparedBorrowedFormalIngressV1,
        argument: &LocalCallArgumentV1,
        opaque: Option<&PreparedBorrowedFormalActualV1>,
    ) -> Self {
        use BorrowedFormalActualSourceV1 as Source;
        use StaticArgumentTransportV1 as Transport;
        let opaque_source = opaque.map(|actual| &actual.source);
        // Ordered nonopaque arguments have already passed the Integer check.
        let transport = match argument {
            LocalCallArgumentV1::Integer(value) => {
                Transport::project_original_v1(ingress, &Source::Integer(*value))
            }
            LocalCallArgumentV1::Scalar(binding) => Transport::project_original_v1(
                ingress, &Source::Scalar { binding: *binding, kind: SourceScalarKind::Integer },
            ),
            LocalCallArgumentV1::BorrowedActual { .. } => opaque_source
                .map_or(Transport::Unproved, |source| Transport::project_original_v1(ingress, source)),
            _ => Transport::Unproved,
        };
        Self {
            argument: argument.clone(),
            opaque_source: opaque_source.cloned(),
            transport,
        }
    }

    pub(super) fn corroborates_i64(
        &self,
        argument: &LocalCallArgumentV1,
        opaque_source: Option<&BorrowedFormalActualSourceV1>,
    ) -> bool {
        self.transport == StaticArgumentTransportV1::I64
            && &self.argument == argument
            && self.opaque_source.as_ref() == opaque_source
    }
}

/// The same pending call owns both its opaque proofs and the full ordered
/// argument projection. No second site inventory or domain authority is minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BorrowedCallActualEvidencePhaseV1 {
    Executable,
    /// Reconstructed original input protocol; source identity remains demandable.
    ExecutableSourceObject(instance_source::InstanceSourceActualIdentityV1),
    ExecutableSourceInstance(instance_source::InstanceSourceActualIdentityV1),
    ExecutableStaticInput(static_input_finish::StaticInputFinishV1),
    EntryOnlyStaticBool(static_bool_entry_finish::StaticBoolEntryFinishV1),
    SourceStatic(static_source::StaticSourceActualIdentityV1),
    SourceObject(instance_source::InstanceSourceActualIdentityV1),
    SourceInstance(instance_source::InstanceSourceActualIdentityV1),
}

/// The original caller/site arguments retain their input proof through later
/// qualification. Whole-entry, current Home and completed MIR checks are separate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OriginalSourceActualsV1 {
    inventory_revision: u64,
    pub(super) contract: crate::mir::normal_callable_semantic_package::model::CallableParameterDeclarationLoanV1,
    candidates: Rc<[BorrowedCallActualCandidateV1]>,
    pub(super) ordered: Rc<[LocalCallArgumentV1]>,
}

impl OriginalSourceActualsV1 {
    pub(super) fn issue(
        ingress: &PreparedBorrowedFormalIngressV1,
        contract: crate::mir::normal_callable_semantic_package::model::CallableParameterDeclarationLoanV1,
        candidates: &Rc<[BorrowedCallActualCandidateV1]>,
        ordered: &[LocalCallArgumentV1],
    ) -> Self {
        Self {
            inventory_revision: ingress.source_incoming.revision_v1(),
            contract,
            candidates: Rc::clone(candidates),
            ordered: Rc::from(ordered),
        }
    }

    pub(super) fn matches_input(
        &self,
        ingress: &PreparedBorrowedFormalIngressV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    ) -> bool {
        self.inventory_revision == ingress.source_incoming.revision_v1()
            && self.contract.belongs_to(contracts)
    }

    pub(super) fn matches_candidates(&self, candidates: &Rc<[BorrowedCallActualCandidateV1]>) -> bool {
        Rc::ptr_eq(&self.candidates, candidates)
    }

    pub(super) fn validate_plans(
        &self,
        source: &super::super::LexicalInstanceCallSourceTargetV1,
        plans: &BTreeMap<u32, ArgumentExpressionV1>,
    ) -> Result<(), String> {
        if plans.is_empty() {
            return Ok(());
        }
        validate_original_argument_plans_v1(
            super::super::borrowed_formal_uses::BorrowedIncomingCallLoanV1::Instance(source),
            &self.candidates,
            plans,
        )
    }

    pub(super) fn matches_passive_row(&self, row: &PreparedBorrowedCallActualsV1) -> bool {
        row.ordered_arguments.as_ref() == self.ordered.as_ref()
            && row.opaque_actuals.is_empty()
            && row.static_executable_arguments.is_empty()
            && row.dynamic_invocation_arguments.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct PreparedBorrowedCallActualsV1 {
    pub(super) phase: BorrowedCallActualEvidencePhaseV1,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) opaque_actuals:
        Box<[PreparedBorrowedFormalActualV1]>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) ordered_arguments:
        Box<[LocalCallArgumentV1]>,
    pub(super) dynamic_invocation_arguments: Option<DynamicInvocationArgumentSourcesV1>,
    pub(super) static_executable_arguments: Box<[StaticExecutableArgumentV1]>,
}

impl PreparedBorrowedCallActualsV1 {
    pub(super) fn original_instance_input_v1(
        ingress: &PreparedBorrowedFormalIngressV1,
        target: &super::super::LexicalInstanceCallSourceTargetV1,
        incoming: &super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
        candidates: &[BorrowedCallActualCandidateV1],
        ordered: Vec<LocalCallArgumentV1>,
        phase: impl FnOnce(instance_source::InstanceSourceActualIdentityV1) -> BorrowedCallActualEvidencePhaseV1,
    ) -> Self {
        let candidates = Rc::from(candidates);
        let original = OriginalSourceActualsV1::issue(ingress, incoming.contract.clone(), &candidates, &ordered);
        let identity = instance_source::InstanceSourceActualIdentityV1 {
            source: target.clone(),
            incoming_arguments: incoming.arguments.clone(),
            candidates,
            original,
            argument_sources: BTreeMap::new(),
            receiver_read: None,
            array_loans: Box::new([]),
            field_loans: Box::new([]),
        };
        Self {
            phase: phase(identity),
            opaque_actuals: Box::new([]),
            ordered_arguments: ordered.into_boxed_slice(),
            static_executable_arguments: Box::new([]),
            dynamic_invocation_arguments: None,
        }
    }

    pub(super) fn numeric_static_finish_v1(
        &self,
    ) -> Option<(&static_input_finish::StaticInputFinishV1, &static_numeric_evidence::StaticScalarActualV1)> {
        match &self.phase {
            BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(finish) => {
                let static_input_finish::StaticInputEvidenceV1::Numeric(actual) = &finish.evidence
                else { return None; };
                Some((finish, actual))
            }
            _ => None,
        }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn dynamic_invocation_source_v1(
        &self,
    ) -> Option<&crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1> {
        self.dynamic_invocation_arguments.as_ref().map(|row| &row.source)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn selected_dynamic_member_v1(
        &self,
    ) -> Option<(&str, u32)> {
        let dispatch = self.dynamic_invocation_arguments.as_ref()?.source.target().dispatch();
        Some((dispatch.selector(), dispatch.arity()))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn declared_receiver_read_v1(&self)
        -> Option<&crate::mir::resolved_semantics::home_new_prefix::DeclaredReadReceiverV1> {
        match &self.phase {
            BorrowedCallActualEvidencePhaseV1::SourceInstance(identity)
            | BorrowedCallActualEvidencePhaseV1::ExecutableSourceInstance(identity) => identity.receiver_read.as_ref(),
            _ => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn bind_declared_receiver_v1(&mut self,
        receiver: Option<&crate::mir::resolved_semantics::home_new_prefix::DeclaredReadReceiverV1>,
    ) -> Result<(), String> {
        let BorrowedCallActualEvidencePhaseV1::SourceInstance(identity) = &mut self.phase else {
            return if receiver.is_none() { Ok(()) } else { Err(freeze("borrowed-instance/receiver-source-identity")) };
        };
        match (identity.source.declared_read_receiver_v1(), receiver) {
            (None, None) => Ok(()),
            (Some(source), Some(read)) if source.matches_value_v1(read.read()) => {
                identity.receiver_read = Some(read.clone()); Ok(())
            },
            _ => Err(freeze("borrowed-instance/receiver-source-identity")),
        }
    }
    /// Borrow retained source uses without granting execution or requalification.
    pub(in crate::mir::normal_callable_semantic_package) fn declared_read_argument_sources_v1(&self)
        -> impl Iterator<Item = &crate::mir::resolved_semantics::home_new_prefix::DeclaredReadValueV1> {
        self.opaque_actuals.iter().filter_map(|actual| match &actual.source {
            BorrowedFormalActualSourceV1::Read(read) => read.declared_read_v1(), _ => None,
        })
    }
    /// Original source observations survive completion in their sole input
    /// proof. This immutable loan grants neither execution nor requalification.
    pub(super) fn source_static_snapshot_v1(&self) -> Option<&Self> {
        match &self.phase {
            BorrowedCallActualEvidencePhaseV1::SourceStatic(_) => Some(self),
            BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(finish) => {
                finish.source_snapshot_v1()
            }
            _ => None,
        }
    }
    /// The exact completed source argument permits the ordinary result reader.
    pub(super) fn has_qualified_carrier_argument_v1(
        &self,
        original: &Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
    ) -> bool {
        self.source_static_snapshot_v1().is_some_and(|snapshot| {
            matches!(&snapshot.phase, BorrowedCallActualEvidencePhaseV1::SourceStatic(identity)
                if Rc::ptr_eq(&identity.source, original)
                    && identity.argument_sources.values().any(|argument|
                    matches!(argument, model::ArgumentExpressionV1::Qualified(frame)
                        if frame.is_borrowed_carrier_v1())))
        })
    }

    /// Dispatch selection only. The source projection still validates the whole
    /// original tuple; this never grants executable actuals or Home completion.
    pub(in crate::mir::normal_callable_semantic_package) fn has_qualified_static_argument_source_v1(
        &self,
    ) -> bool {
        matches!(&self.phase, BorrowedCallActualEvidencePhaseV1::SourceStatic(identity)
            if identity.argument_sources.values().any(|slot|
                matches!(slot, model::ArgumentExpressionV1::Qualified(_))))
    }

    /// Source-only attribution does not lend an executable argument plan.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_source_only_object_v1(
        &self,
    ) -> bool {
        matches!(
            self.phase,
            BorrowedCallActualEvidencePhaseV1::SourceObject(_)
        )
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn object_source_for_test(
        ingress: &PreparedBorrowedFormalIngressV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        call: &OwnedExprSiteV1,
        candidates: &[BorrowedCallActualCandidateV1],
    ) -> Self {
        object_source::prepare_object_source_actuals_v1(ingress, contracts, call, candidates)
            .unwrap()
            .unwrap()
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn require_executable_v1(
        &self,
    ) -> Result<(), String> {
        match self.phase {
            BorrowedCallActualEvidencePhaseV1::Executable
            | BorrowedCallActualEvidencePhaseV1::ExecutableSourceObject(_)
            | BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(_) => Ok(()),
            BorrowedCallActualEvidencePhaseV1::ExecutableSourceInstance(ref identity) => {
                let mut ordinals = std::collections::BTreeSet::new();
                for (ordinal, original) in &identity.array_loans {
                    let mut incoming = identity
                        .incoming_arguments
                        .iter()
                        .filter(|(index, _, _)| index == ordinal);
                    let (_, site, formal) = incoming
                        .next()
                        .ok_or_else(|| freeze("borrowed-instance/array-original-argument"))?;
                    let mut actuals = self
                        .opaque_actuals
                        .iter()
                        .filter(|actual| actual.ordinal == *ordinal);
                    let actual = actuals
                        .next()
                        .ok_or_else(|| freeze("borrowed-instance/array-actual-payload-missing"))?;
                    let BorrowedFormalActualSourceV1::Read(read) = &actual.source else {
                        return Err(freeze("borrowed-instance/array-actual-source-drift"));
                    };
                    if incoming.next().is_some()
                        || actuals.next().is_some()
                        || !ordinals.insert(*ordinal)
                        || &actual.site != site
                        || actual.formal != *formal
                        || !read.corroborates_array_input_v1(original)
                    {
                        return Err(freeze("borrowed-instance/array-actual-identity-drift"));
                    }
                }
                for (ordinal, original) in &identity.field_loans {
                    let mut incoming = identity
                        .incoming_arguments
                        .iter()
                        .filter(|(index, _, _)| index == ordinal);
                    let (_, site, formal) = incoming
                        .next()
                        .ok_or_else(|| freeze("borrowed-instance/field-original-argument"))?;
                    let mut actuals = self
                        .opaque_actuals
                        .iter()
                        .filter(|actual| actual.ordinal == *ordinal);
                    let actual = actuals
                        .next()
                        .ok_or_else(|| freeze("borrowed-instance/field-actual-payload-missing"))?;
                    let BorrowedFormalActualSourceV1::Read(read) = &actual.source else {
                        return Err(freeze("borrowed-instance/field-actual-source-drift"));
                    };
                    if incoming.next().is_some()
                        || actuals.next().is_some()
                        || !ordinals.insert(*ordinal)
                        || &actual.site != site
                        || actual.formal != *formal
                        || !read.corroborates_field_input_v1(
                            identity.source.call_site(),
                            *ordinal,
                            original,
                        )
                    {
                        return Err(freeze("borrowed-instance/field-actual-identity-drift"));
                    }
                }
                // Map-held payload field reads were validated by the single
                // reconstruct admission (read site + original get); account
                // their ordinals instead of treating them as array/field loans.
                for actual in &self.opaque_actuals {
                    if let BorrowedFormalActualSourceV1::Read(read) = &actual.source {
                        if read.is_map_field_v1() {
                            ordinals.insert(actual.ordinal);
                        } else if let Some(view) = read.declared_read_v1() {
                            let mut candidates = identity.candidates.iter().filter(|row| row.ordinal == actual.ordinal);
                            let original = candidates.next().ok_or_else(|| freeze("borrowed-instance/array-actual-identity-drift"))?;
                            if candidates.next().is_some() || actual.site != original.site || view.read().site() != &actual.site
                                || !matches!(&original.value, BorrowedCallActualValueV1::DeclaredRead(source) if source == view)
                                || !ordinals.insert(actual.ordinal) {
                                return Err(freeze("borrowed-instance/array-actual-identity-drift"));
                            }
                        }
                    }
                }
                if self
                    .opaque_actuals
                    .iter()
                    .filter(|actual| {
                        matches!(&actual.source, BorrowedFormalActualSourceV1::Read(_))
                    })
                    .count()
                    != ordinals.len()
                {
                    return Err(freeze("borrowed-instance/array-actual-domain-drift"));
                }
                Ok(())
            }
            BorrowedCallActualEvidencePhaseV1::EntryOnlyStaticBool(_) => {
                Err(freeze("ordinary-new/borrowed-entry/bool-entry-not-call"))
            }
            BorrowedCallActualEvidencePhaseV1::SourceInstance(ref original) => Err(format!(
                "{}: call={:?}, callee={:?}, target={:?}",
                freeze("ordinary-new/borrowed-entry/source-only-instance-actuals"),
                original.source.call_site(),
                original.source.callee_owner(),
                original.source.target(),
            )),
            BorrowedCallActualEvidencePhaseV1::SourceObject(ref original) => Err(format!(
                "{}: call={:?}, callee={:?}, target={:?}",
                freeze("ordinary-new/borrowed-entry/source-only-object-actuals"),
                original.source.call_site(),
                original.source.callee_owner(),
                original.source.target(),
            )),
            BorrowedCallActualEvidencePhaseV1::SourceStatic(ref original) => Err(format!(
                "{}: call={:?}, callee={:?}, target={:?}, result={:?}",
                freeze("ordinary-new/borrowed-entry/source-only-static-actuals"),
                original.source.call_site(),
                original.source.callee_owner(),
                original.source.target(),
                original.source.source_result(),
            )),
        }
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn ordered_arguments_for_v1(
        &self,
        call: &super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    ) -> Result<&[LocalCallArgumentV1], String> {
        self.require_executable_v1()?;
        self.checked_ordered_arguments_v1(call)
    }

    pub(super) fn checked_ordered_arguments_v1(
        &self,
        call: &super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    ) -> Result<&[LocalCallArgumentV1], String> {
        if self.ordered_arguments.len() != call.source.argument_sites().len() {
            return Err(freeze("borrowed-entry/ordered-arguments-cardinality"));
        }
        if self.dynamic_invocation_arguments.is_some() {
            return self.checked_dynamic_ordered_arguments_v1(call);
        }
        for (ordinal, argument) in self.ordered_arguments.iter().enumerate() {
            let opaque = call
                .arguments
                .iter()
                .find(|(index, _, _)| *index as usize == ordinal);
            match (opaque, argument) {
                    (Some((index, site, _)), crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::BorrowedActual { ordinal: actual, site: observed })
                        if actual == index && observed == site => {}
                    (Some((index, site, _)), crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Expression { ordinal: actual, site: observed })
                        if actual == index
                            && *actual as usize == ordinal
                            && observed == site
                            && call.source.argument_sites().get(ordinal) == Some(observed) => {}
                    (None, crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Expression { ordinal: actual, site: observed })
                        if *actual as usize == ordinal
                            && call.source.argument_sites().get(ordinal) == Some(observed) => {}
                    (None, crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Integer(_)) => {}
                    (None, crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Scalar(binding))
                        if binding.owner() == call.call.owner() => {}
                    _ => {
                        return Err(freeze("borrowed-entry/ordered-arguments-identity"));
                    }
                }
        }
        if self.opaque_actuals.len() != call.arguments.len() {
            return Err(freeze("borrowed-entry/actuals-cardinality"));
        }
        for (actual, (ordinal, site, formal)) in
            self.opaque_actuals.iter().zip(call.arguments.iter())
        {
            if actual.ordinal != *ordinal
                || &actual.site != site
                || actual.formal != *formal
                || formal.owner() != call.callee
            {
                return Err(freeze("borrowed-entry/actuals-identity"));
            }
        }
        Ok(&self.ordered_arguments)
    }

    fn checked_dynamic_ordered_arguments_v1(
        &self,
        call: &super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    ) -> Result<&[LocalCallArgumentV1], String> {
        let reject = || freeze("borrowed-entry/dynamic-ordered-arguments-identity");
        let dynamic = self
            .dynamic_invocation_arguments
            .as_ref()
            .ok_or_else(reject)?;
        let original = call.source.require_instance()?;
        let target = dynamic.source.target();
        let sites = original.argument_sites();
        if !self.opaque_actuals.is_empty()
            || dynamic.source.call_site() != &call.call
            || target.owner() != call.call.owner()
            || target.call_site() != call.call.site()
            || target.result_site() != call.call.site()
            || target.receiver_site() != original.receiver_site()
            || target.receiver_binding() != original.receiver_binding()?
            || target.dispatch().selector() != original.target().name()
            || target.dispatch().arity() != original.target().arity()
            || target.dispatch().arity() as usize != sites.len()
            || dynamic.source.argument_sites() != sites
            || dynamic.candidates.len() != sites.len()
            || dynamic.arguments.len() != sites.len()
        {
            return Err(reject());
        }
        for (ordinal, ((candidate, source), argument)) in dynamic
            .candidates
            .iter()
            .zip(target.arguments())
            .zip(self.ordered_arguments.iter())
            .enumerate()
        {
            if candidate.ordinal as usize != ordinal
                || candidate.ordinal != source.ordinal()
                || candidate.site != *source.site()
                || candidate.site != sites[ordinal]
                || !matches!(argument, LocalCallArgumentV1::Expression {
                    ordinal: observed, site
                } if *observed as usize == ordinal && site == &candidate.site)
            {
                return Err(reject());
            }
            let slot = dynamic.arguments.get(&candidate.ordinal).ok_or_else(reject)?;
            let plan = match slot {
                ArgumentExpressionV1::Source(plan) => plan,
                ArgumentExpressionV1::Qualified(frame) => frame.source(),
            };
            let Some((expression_call, expression_ordinal)) = plan.root().call_argument()
            else {
                return Err(reject());
            };
            if plan.owner() != call.call.owner()
                || expression_call.owner() != call.call.owner()
                || expression_call.site() != call.call.site()
                || *expression_ordinal as usize != ordinal
                || expression_call.arity() != target.dispatch().arity()
                || expression_call.arguments().len() != sites.len()
                || expression_call.arguments().iter().zip(target.arguments()).any(
                    |(observed, expected)| {
                        observed.ordinal() != expected.ordinal()
                            || observed.site() != expected.site()
                    },
                )
                || plan
                    .nodes()
                    .first()
                    .is_none_or(|node| node.site() != &candidate.site)
            {
                return Err(reject());
            }
        }
        Ok(&self.ordered_arguments)
    }
}

/// Qualification refines the existing ordinal product; it never creates a
/// second plan/frame inventory or makes the original actual executable.
#[derive(Debug, Clone)]
pub(super) enum ArgumentExpressionV1 {
    Source(Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>),
    Qualified(
        Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>,
    ),
}

/// Dynamic invocation arguments keep their source plans and checked frames in
/// the same pending actual row used by the call observer. The target loan is
/// the argument-domain authority; this product adds no signature or ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DynamicInvocationArgumentSourcesV1 {
    pub(super) source: crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1,
    pub(super) candidates: Box<[BorrowedCallActualCandidateV1]>,
    pub(super) arguments: std::collections::BTreeMap<u32, ArgumentExpressionV1>,
}

impl std::ops::Deref for ArgumentExpressionV1 {
    type Target = Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Source(plan) => plan,
            Self::Qualified(frame) => frame.source(),
        }
    }
}
impl From<Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>>
    for ArgumentExpressionV1
{
    fn from(
        plan: Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
    ) -> Self {
        Self::Source(plan)
    }
}
impl PartialEq for ArgumentExpressionV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Source(left), Self::Source(right)) => Rc::ptr_eq(left, right),
            (Self::Qualified(left), Self::Qualified(right)) => Rc::ptr_eq(left, right),
            _ => false,
        }
    }
}
impl Eq for ArgumentExpressionV1 {}

pub(super) use super::argument_source::bind_original_argument_plans_v1;
use super::argument_source::validate_original_argument_plans_v1;

impl instance_source::InstanceSourceActualIdentityV1 {
    pub(super) fn matches_incoming_v1(
        &self,
        call: &super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    ) -> Result<bool, String> {
        Ok(&self.source == call.source.require_instance()? && self.incoming_arguments == call.arguments)
    }

    pub(super) fn same_original_source_v1(&self, other: &Self) -> bool {
        self.source == other.source
            && self.incoming_arguments == other.incoming_arguments
            && self.candidates == other.candidates
            && self.array_loans == other.array_loans
            && self.field_loans == other.field_loans
    }

}

/// The shared actual constructor consumes real Read or Expression evidence.
/// These remain distinct source kinds with their own final membership checks.
pub(super) fn validate_computed_actual_source_v1(
    source: &BorrowedFormalActualSourceV1,
    actual: &BorrowedCallActualCandidateV1,
    call: &OwnedExprSiteV1,
    formal: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1,
) -> Result<(), String> {
    match source {
        BorrowedFormalActualSourceV1::Read(read) => {
            if let Some(view) = read.declared_read_v1() {
                if !matches!(&actual.value, BorrowedCallActualValueV1::DeclaredRead(original) if original == view)
                    || !matches!(&formal.kind, CallableParameterContractKindV1::DeclaredObject(class) if class.as_ref() == read.class()) {
                    return Err(freeze("borrowed-actual/array-read-source-drift"));
                }
            }
            if read.site().owner() != call.owner() || read.site().site() != &actual.site {
                return Err(freeze("borrowed-actual/array-read-source-drift"));
            }
            if let BorrowedCallActualValueV1::MethodCall(method) = &actual.value {
                if !read.corroborates_method_source_v1(method) {
                    return Err(freeze("borrowed-actual/method-original-source-drift"));
                }
            }
        }
        BorrowedFormalActualSourceV1::Expression(expression) => {
            let frame = expression.frame();
            if frame.source().owner() != call.owner()
                || frame
                    .source()
                    .nodes()
                    .first()
                    .is_none_or(|node| node.site() != &actual.site)
                || !frame.source().root().call_argument().is_some_and(|(outer, ordinal)| outer.site() == call.site() && *ordinal == actual.ordinal)
                || formal.ordinal != actual.ordinal
                || !matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle)
            {
                return Err(freeze("borrowed-actual/expression-source-drift"));
            }
            if let BorrowedCallActualValueV1::BorrowedCarrier(original) = &actual.value {
                let loan = frame.source_loan();
                let same = match original {
                    BorrowedCarrierOriginV1::Local(expected) => loan.borrowed_carrier_v1()
                        .is_some_and(|actual| actual.same_local_carrier_v1(expected)),
                    BorrowedCarrierOriginV1::ComputedRoot(expected) => Rc::ptr_eq(expected, frame),
                };
                if !same || !frame.is_borrowed_carrier_v1() {
                    return Err(freeze("borrowed-actual/expression-source-drift"));
                }
            }
            if let BorrowedCallActualValueV1::String(value) = &actual.value {
                use crate::mir::resolved_value_profile::{
                    expression_class::ExpressionValueClassV1 as Class,
                    expression_plan::ExpressionNodeSourceV1 as Node,
                    expression_projection::ExpressionLeafClassV1 as Leaf,
                };
                if !matches!(frame.source().nodes()[0].source(),
                    Node::Literal(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(original)) if original == value)
                    || frame.is_i64()
                    || frame.evaluation().root_class() != Leaf::Value(Class::String)
                {
                    return Err(freeze("borrowed-actual/expression-source-drift"));
                }
            }
        }
        BorrowedFormalActualSourceV1::Scalar {
            binding,
            kind: SourceScalarKind::Integer,
        } if matches!(actual.value, BorrowedCallActualValueV1::Unknown)
            && binding.owner() == call.owner()
            && formal.ordinal == actual.ordinal
            && formal.kind.is_ordinary_borrowed_handle() => {}
        BorrowedFormalActualSourceV1::LocalObjectBinding { binding, .. }
            if matches!(
                actual.value,
                BorrowedCallActualValueV1::Binding(actual_binding)
                    if actual_binding == *binding
            )
                && binding.owner() == call.owner()
                && formal.ordinal == actual.ordinal
                && formal.kind.is_ordinary_borrowed_handle() => {}
        _ => {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[borrowed-actual] expression-or-read required call={call:?} ordinal={} site={:?} value={:?} source_kind={}",
                    actual.ordinal, actual.site, actual.value, match source {
                        BorrowedFormalActualSourceV1::Read(_) => "read",
                        BorrowedFormalActualSourceV1::Expression(_) => "expression",
                        BorrowedFormalActualSourceV1::Scalar { .. } => "scalar",
                        BorrowedFormalActualSourceV1::LocalObjectBinding { .. } => "local-object",
                        _ => "other",
                    });
            }
            return Err(freeze("borrowed-actual/expression-or-read-required"));
        }
    }
    Ok(())
}

pub(super) fn original_i64_argument_v1(
    owner: FunctionOwnerIdV1,
    actual: &BorrowedCallActualValueV1,
) -> Option<LocalCallArgumentV1> {
    match actual {
        BorrowedCallActualValueV1::Integer(value) => Some(LocalCallArgumentV1::Integer(*value)),
        BorrowedCallActualValueV1::Scalar(binding, SourceScalarKind::Integer) if binding.owner() == owner => {
            Some(LocalCallArgumentV1::Scalar(*binding))
        }
        _ => None,
    }
}
