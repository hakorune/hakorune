//! Current Text residences retain their original acquisition, never Object Home.
use super::super::{
    BindingRebindDestinationV1, CheckedBindingRebindFrameV1, CheckedInitializerExpressionFrameV1,
};
use super::*;
use super::super::SourceLoopValueProducerV1;
use crate::mir::resolved_semantics::source_value_flow::{
    SourceValueOriginV1, SourceValueRefV1, VerifiedSourceValueFlowV1,
};
use std::rc::Rc;
use std::sync::Arc;

/// One live source obligation. Text retains the exact acquisition, while
/// existing non-rebindable Homes keep their stable binding identity.
#[derive(Clone)]
pub(crate) enum LiveHomeV1 {
    Stable(BindingRefV1),
    Acquired { binding: BindingRefV1, site: OwnedExprSiteV1 },
    /// A new-derived Home retains its original acquisition after transfer.
    Moved { origin: BindingRefV1, binding: BindingRefV1 },
    Text(TextResidenceAcquisitionV1),
    TextBranch(Rc<BranchNormalTextSourceV1>),
    DynamicRebind(Rc<CheckedBindingRebindFrameV1>),
    DynamicBranch(Rc<BranchNormalDynamicSourceV1>),
    LoopCarrier {
        binding: BindingRefV1,
        producer: SourceLoopValueProducerV1,
    },
}
impl std::fmt::Debug for LiveHomeV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stable(binding) => f.debug_tuple("Stable").field(binding).finish(),
            Self::Acquired { binding, site } => f.debug_struct("Acquired")
                .field("binding", binding).field("site", site).finish(),
            Self::Moved { origin, binding } => f.debug_struct("Moved")
                .field("origin", origin).field("binding", binding).finish(),
            Self::Text(source) => f.debug_tuple("Text").field(source).finish(),
            Self::TextBranch(source) => f.debug_struct("TextBranch")
                .field("binding", &source.binding()).field("statement", source.site()).finish(),
            // These proofs retain the source flow and evaluation graph. The
            // binding and statement are enough to locate either live Home.
            Self::DynamicRebind(frame) => f.debug_struct("DynamicRebind")
                .field("binding", &frame.target())
                .field("statement", frame.source().root().statement()).finish(),
            Self::DynamicBranch(source) => f.debug_struct("DynamicBranch")
                .field("binding", &source.binding()).field("statement", source.site()).finish(),
            Self::LoopCarrier { binding, producer } => f.debug_struct("LoopCarrier")
                .field("binding", binding).field("class", &producer.class()).finish(),
        }
    }
}
impl LiveHomeV1 {
    pub(crate) fn binding(&self) -> BindingRefV1 {
        match self {
            Self::Stable(binding) | Self::Acquired { binding, .. } => *binding,
            Self::Moved { binding, .. } | Self::LoopCarrier { binding, .. } => *binding,
            Self::Text(source) => source.binding(),
            Self::TextBranch(source) => source.binding(),
            Self::DynamicRebind(frame) => frame.target(),
            Self::DynamicBranch(source) => source.binding(),
        }
    }
    pub(crate) fn value_producer_v1(&self) -> Option<SourceLoopValueProducerV1> {
        use super::super::{SourceLoopDynamicProducerV1 as Dynamic, SourceLoopTextProducerV1 as Text};
        use SourceLoopValueProducerV1 as Producer;
        Some(match self {
            Self::Text(source) => Producer::Text(Text::Residence(source.clone())),
            Self::TextBranch(source) => Producer::Text(Text::BranchNormal(Rc::clone(source))),
            Self::DynamicRebind(source) => Producer::Dynamic(Dynamic::BindingRebind(Rc::clone(source))),
            Self::DynamicBranch(source) => Producer::Dynamic(Dynamic::BranchNormal(Rc::clone(source))),
            Self::LoopCarrier { producer, .. } => producer.clone(),
            Self::Stable(_) | Self::Acquired { .. } | Self::Moved { .. } => return None,
        })
    }
    pub(crate) fn owner(&self) -> crate::mir::resolved_semantics::FunctionOwnerIdV1 {
        self.binding().owner()
    }
    pub(crate) fn supports_dynamic_read_v1(&self, homes: &[Self]) -> bool {
        homes.contains(self) && match self {
            Self::DynamicBranch(source) => source.supports_dynamic_inputs_v1(homes),
            _ => true,
        }
    }
    pub(crate) fn stable_origin(&self) -> Option<BindingRefV1> {
        match self {
            Self::Stable(binding) | Self::Acquired { binding, .. } => Some(*binding),
            Self::Moved { origin, .. } => Some(*origin),
            Self::Text(_) | Self::TextBranch(_) | Self::DynamicRebind(_) | Self::DynamicBranch(_) | Self::LoopCarrier { .. } => None,
        }
    }
    pub(crate) fn is_stable_binding(&self, binding: BindingRefV1) -> bool {
        self.stable_origin().is_some() && self.binding() == binding
    }
}
impl PartialEq for LiveHomeV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Stable(a), Self::Stable(b)) => a == b,
            (Self::Acquired { binding: a, site: x }, Self::Acquired { binding: b, site: y }) => a == b && x == y,
            (Self::Moved { origin: a, binding: x }, Self::Moved { origin: b, binding: y }) => a == b && x == y,
            (Self::Text(a), Self::Text(b)) => a.same_source(b),
            (Self::TextBranch(a), Self::TextBranch(b)) => a == b,
            (Self::DynamicRebind(a), Self::DynamicRebind(b)) => Rc::ptr_eq(a, b),
            (Self::DynamicBranch(a), Self::DynamicBranch(b)) => Rc::ptr_eq(a, b),
            (Self::LoopCarrier { binding: a, producer: x },
             Self::LoopCarrier { binding: b, producer: y }) => a == b && x == y,
            _ => false,
        }
    }
}
impl Eq for LiveHomeV1 {}

/// Source-owned identity of one Text acquisition. Consumers borrow its origin;
/// they do not turn another purpose into an initializer or issue a second Home.
#[derive(Debug, Clone)]
pub(crate) struct TextResidenceAcquisitionV1 {
    origin: TextResidenceOriginV1,
}
#[derive(Debug, Clone)]
enum TextResidenceOriginV1 {
    Initializer(Rc<CheckedInitializerExpressionFrameV1>),
    Rebind(Rc<CheckedBindingRebindFrameV1>),
}
impl PartialEq for TextResidenceAcquisitionV1 {
    fn eq(&self, other: &Self) -> bool {
        self.same_source(other)
    }
}
impl Eq for TextResidenceAcquisitionV1 {}
impl TextResidenceAcquisitionV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn from_initializer(
        frame: Rc<CheckedInitializerExpressionFrameV1>,
    ) -> Self {
        assert!(
            frame.is_text_residence(),
            "Text installation requires an owned Text root"
        );
        Self {
            origin: TextResidenceOriginV1::Initializer(frame),
        }
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn from_rebind(
        frame: Rc<CheckedBindingRebindFrameV1>,
    ) -> Self {
        assert!(
            frame.is_text_residence(),
            "Text rebind requires an owned Text root"
        );
        Self {
            origin: TextResidenceOriginV1::Rebind(frame),
        }
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        match &self.origin {
            TextResidenceOriginV1::Initializer(frame) => frame.binding(),
            TextResidenceOriginV1::Rebind(frame) => frame.target(),
        }
    }
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        match (&self.origin, &other.origin) {
            (TextResidenceOriginV1::Initializer(a), TextResidenceOriginV1::Initializer(b)) => {
                Rc::ptr_eq(a, b)
            }
            (TextResidenceOriginV1::Rebind(a), TextResidenceOriginV1::Rebind(b)) => {
                Rc::ptr_eq(a, b)
            }
            _ => false,
        }
    }
    pub(crate) fn initializer_origin_v1(&self) -> Option<&Rc<CheckedInitializerExpressionFrameV1>> {
        match &self.origin {
            TextResidenceOriginV1::Initializer(frame) => Some(frame),
            _ => None,
        }
    }
    pub(crate) fn rebind_origin_v1(&self) -> Option<&Rc<CheckedBindingRebindFrameV1>> {
        match &self.origin {
            TextResidenceOriginV1::Rebind(frame) => Some(frame),
            _ => None,
        }
    }
    /// Original source coordinate only; not an evaluation or ownership grant.
    /// Initializer and Rebind acquisitions refer to their original root expression.
    pub(crate) fn source(
        &self,
    ) -> &Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1> {
        match &self.origin {
            TextResidenceOriginV1::Initializer(frame) => frame.source(),
            TextResidenceOriginV1::Rebind(frame) => frame.source(),
        }
    }
    pub(crate) fn owns_root(&self) -> bool {
        match &self.origin {
            TextResidenceOriginV1::Initializer(frame) => frame.owns_root(),
            TextResidenceOriginV1::Rebind(frame) => frame.is_text_residence(),
        }
    }
    pub(crate) fn is_text_residence(&self) -> bool {
        match &self.origin {
            TextResidenceOriginV1::Initializer(frame) => frame.is_text_residence(),
            TextResidenceOriginV1::Rebind(frame) => frame.is_text_residence(),
        }
    }
}

/// The covered read of one original non-owning literal definition. Bytes alone
/// cannot stand in for the reaching definition or the current Prefix state.
#[derive(Debug, Clone)]
pub(crate) struct StaticTextReadV1 {
    read: SourceExprSiteV1,
    binding: BindingRefV1,
    value: SourceValueRefV1,
    origin: SourceValueRefV1,
    definition: SourceExprSiteV1,
    definition_binding: BindingRefV1,
    utf8: Box<str>,
    flow: Arc<VerifiedSourceValueFlowV1>,
}
impl PartialEq for StaticTextReadV1 {
    fn eq(&self, other: &Self) -> bool {
        self.read == other.read
            && self.binding == other.binding
            && self.value == other.value
            && self.origin == other.origin
            && self.definition == other.definition
            && self.definition_binding == other.definition_binding
            && self.utf8 == other.utf8
            && Arc::ptr_eq(&self.flow, &other.flow)
    }
}
impl Eq for StaticTextReadV1 {}
impl StaticTextReadV1 {
    pub(crate) fn read(&self) -> &SourceExprSiteV1 {
        &self.read
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn definition(&self) -> &SourceExprSiteV1 {
        &self.definition
    }
    pub(crate) fn definition_binding(&self) -> BindingRefV1 {
        self.definition_binding
    }
    pub(crate) fn utf8(&self) -> &str {
        &self.utf8
    }
}

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn rebind_destination_v1(
        &self,
        binding: BindingRefV1,
        homes: &HomesV1,
    ) -> Option<(BindingRebindDestinationV1, crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1)> {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        use super::super::expression_plan::BindingRebindModeV1 as Mode;
        let destination = |mode, previous_text| BindingRebindDestinationV1::new(self.input, binding, mode, previous_text);
        if self.can_rebind_integer_v1(binding, homes) {
            return Some((destination(Mode::Local, None), Class::I64));
        }
        if binding.owner() != self.input.owner() {
            return None;
        }
        if let Some(basis) = self.source_loop_header_basis_v1(binding)
            .filter(|basis| basis.entry_producer().class()
                == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String) {
            return Some((destination(Mode::Loop(Rc::clone(basis)), None), Class::String));
        }
        if matches!(self.locals.get(&binding), Some(StoredLocal::TaggedDynamic | StoredLocal::DynamicInvocationResult { .. }))
        {
            if let Some(basis) = self.source_loop_header_basis_v1(binding).filter(|basis| {
                basis.entry_producer().class()
                    == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic
                    && basis.admits_dynamic_rebind_home_v2(homes)
            }) {
                return Some((destination(Mode::Loop(Rc::clone(basis)), None), Class::Dynamic));
            }
        }
        let (mode, class, previous_text) = match self.locals.get(&binding)? {
            StoredLocal::DynamicInvocationResult { frame }
                if self.source_loop_header_basis_v1(binding).is_none() =>
            {
                let support = frame.dynamic_support_v1()?;
                if support.binding() == binding {
                    let aliased = self.locals.iter().any(|(other, local)| *other != binding
                        && matches!(local, StoredLocal::DynamicInvocationResult { frame }
                            if frame.dynamic_home_binding_v1() == Some(binding)));
                    return (!aliased && support.supports_dynamic_read_v1(homes))
                        .then(|| (destination(Mode::CarrierReplacement(Rc::clone(frame)), None), Class::Dynamic));
                }
                (support.binding() != binding && support.supports_dynamic_read_v1(homes))
                    .then_some((Mode::DynamicLocal { support: Some(support), moved: None }, Class::Dynamic, None))
            }
            StoredLocal::LexicalDynamic(SourceLoopDynamicProducerV1::BindingRebind(frame))
                if frame.is_replaceable_dynamic_home_v1(binding, homes)
                    && !homes.iter().skip_while(|home| **home != LiveHomeV1::DynamicRebind(Rc::clone(frame)))
                        .any(|home| matches!(home, LiveHomeV1::TextBranch(_))) =>
            {
                Some((Mode::DynamicReplacement(Rc::clone(frame)), Class::Dynamic,
                    Some(LiveHomeV1::DynamicRebind(Rc::clone(frame)))))
            }
            local @ (StoredLocal::Float | StoredLocal::Null)
                if !homes.iter().any(|home| home.binding() == binding) =>
            {
                let class = if matches!(local, StoredLocal::Float) {
                    Class::F64
                } else {
                    Class::Null
                };
                Some((Mode::Local, class, None))
            }
            StoredLocal::Trivial(Some(SourceScalarKind::Bool))
                if !homes.iter().any(|home| home.binding() == binding) =>
            {
                Some((Mode::Local, Class::Bool, None))
            }
            StoredLocal::NamedArrayHolder(source) if source.binding() == binding => {
                let home = LiveHomeV1::Acquired { binding, site: source.construction() };
                homes.contains(&home).then_some((Mode::Local, Class::BoxReference, Some(home)))
            }
            StoredLocal::StaticText { .. }
                if !homes.iter().any(|home| home.binding() == binding) =>
            {
                Some((Mode::Local, Class::String, None))
            }
            StoredLocal::Text { root, acquisition } if *root == binding => {
                Some((Mode::Local, Class::String, Some(LiveHomeV1::Text(acquisition.clone()))))
            }
            StoredLocal::TextBranch { source } => {
                Some((Mode::Local, Class::String, Some(LiveHomeV1::TextBranch(source.clone()))))
            }
            StoredLocal::LoopText { product } => Some((Mode::Local, Class::String, Some(
                LiveHomeV1::LoopCarrier {
                    binding,
                    producer: SourceLoopValueProducerV1::Text(
                        SourceLoopTextProducerV1::After { product: product.clone(), binding },
                    ),
                },
            ))),
            _ => None,
        }?;
        let destination = destination(mode, previous_text);
        destination.matches_replaced_home_v1(binding, homes).then_some((destination, class))
    }
    /// Untyped lexical slots can replace a Home-neutral value with a fresh
    /// Dynamic result. Existing logical Loop ports retain their class.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn scalar_can_rebind_dynamic_v1(
        &self, binding: BindingRefV1,
    ) -> bool {
        self.source_loop_header_basis_v1(binding).is_none()
            && self.input.core().expression_source().sole_initializer(binding)
                .is_some_and(|row| row.declared_type_name().is_none())
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn install_text_rebind(
        &mut self,
        frame: Rc<CheckedBindingRebindFrameV1>,
    ) {
        let root = frame.target();
        self.store(
            root,
            StoredLocal::Text {
                root,
                acquisition: frame.text_acquisition_v1(),
            },
        );
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn install_static_text(
        &mut self,
        binding: BindingRefV1,
        definition: SourceExprSiteV1,
    ) {
        self.store(binding, StoredLocal::StaticText { definition });
    }
    /// The binding a literal definition wrote: its `local`, or a rebinding.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn static_definition_binding_v1(
        &self,
        definition: &SourceExprSiteV1,
    ) -> Option<BindingRefV1> {
        let function = self.input.core();
        let mut declared = function
            .expression_source()
            .initializers()
            .filter(|row| row.initializer_site() == Some(definition));
        if let Some(first) = declared.next() {
            return declared.next().is_none().then(|| first.binding());
        }
        let mut written = self.input.body_shape()?.assignment_sources().iter()
            .filter(|row| row.rhs_site() == definition);
        let row = written.next()?;
        if written.next().is_some() {
            return None;
        }
        match function.assignment_target(row.target_site())? {
            crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::BindingRebind(target) => Some(*target),
            _ => None,
        }
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn static_text_reference(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<StaticTextReadV1> {
        let function = self.input.core();
        let ResolvedLexicalRefV1::Local(binding) = function.variable_ref(site)? else {
            return None;
        };
        let StoredLocal::StaticText { definition } = self.locals.get(&binding)? else {
            return None;
        };
        let flow = function.expression_source().value_flow()?;
        let value = flow.read(site, binding)?;
        let origin = flow.alias_terminal_with_read_site(value, |original| {
            let read = crate::mir::resolved_value_profile::expression_children::value_site_v1(self.input, original);
            let reference = function.variable_ref(&read)?;
            Some((read, reference))
        }, |_| false)?;
        let SourceValueOriginV1::Expression(original) = flow.origin(origin)? else {
            return None;
        };
        if original != definition {
            return None;
        }
        let produced_at = crate::mir::resolved_value_profile::expression_children::value_site_v1(self.input, original);
        let ResolvedLiteralSourceV1::String(utf8) =
            function.expression_source().literal(&produced_at)?
        else {
            return None;
        };
        let definition_binding = self.static_definition_binding_v1(original)?;
        if definition_binding.owner() != binding.owner() {
            return None;
        }
        Some(StaticTextReadV1 {
            read: site.clone(),
            binding,
            value,
            origin,
            definition: original.clone(),
            definition_binding,
            utf8: utf8.clone(),
            flow: Arc::clone(flow),
        })
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn retain_null_exclusion(
        &mut self,
        proof: Rc<super::super::SourceNullExclusionV1>,
    ) {
        self.null_exclusions.insert(proof.root_binding(), proof);
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn entry_null_exclusion(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        root: BindingRefV1,
    ) -> Option<Rc<super::super::SourceNullExclusionV1>> {
        let flow = self.input.core().expression_source().value_flow()?;
        let value = flow.read(site, binding)?;
        self.null_exclusions
            .get(&root)
            .filter(|proof| {
                proof.corroborates(flow, value, root, |site| {
                    self.input.core().variable_ref(site)
                })
            })
            .map(Rc::clone)
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn text_reference(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(BindingRefV1, BindingRefV1, TextResidenceAcquisitionV1)> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        let StoredLocal::Text { root, acquisition } = self.locals.get(&binding)? else {
            return None;
        };
        // An alias cannot silently follow the same binding's newer acquisition.
        let StoredLocal::Text {
            root: live,
            acquisition: current,
        } = self.locals.get(root)?
        else {
            return None;
        };
        (*live == *root && *root == acquisition.binding() && acquisition.same_source(current))
            .then(|| (binding, *root, acquisition.clone()))
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn install_text_initializer(
        &mut self,
        frame: Rc<CheckedInitializerExpressionFrameV1>,
    ) {
        let acquisition = TextResidenceAcquisitionV1::from_initializer(frame);
        let root = acquisition.binding();
        self.store(root, StoredLocal::Text { root, acquisition });
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn install_text_alias(
        &mut self,
        binding: BindingRefV1,
        root: BindingRefV1,
        acquisition: TextResidenceAcquisitionV1,
    ) {
        self.store(binding, StoredLocal::Text { root, acquisition });
    }
}

#[derive(Default)]
pub(in crate::mir::resolved_semantics::home_new_prefix) struct LocalExpressionTextReadsV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) statics: BTreeMap<SourceExprSiteV1, StaticTextReadV1>,
    pub(in crate::mir::resolved_semantics::home_new_prefix) residences: BTreeMap<SourceExprSiteV1, (BindingRefV1, BindingRefV1, TextResidenceAcquisitionV1)>,
    pub(in crate::mir::resolved_semantics::home_new_prefix) joins: BTreeMap<SourceExprSiteV1, LoopTextReadV1>,
}

impl LocalExpressionTextReadsV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn collect(
        &mut self,
        locals: &PrefixLocalFlow<'_>,
        source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        homes: &[LiveHomeV1],
        checked_root: Option<&SourceExprSiteV1>,
    ) {
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1;
        for node in source.nodes() {
            let site = node.site();
            if Some(site) != checked_root && matches!(node.source(), ExpressionNodeSourceV1::Reference(_)) {
                self.read(locals, site, homes);
            }
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn read(
        &mut self, locals: &PrefixLocalFlow<'_>, site: &SourceExprSiteV1, homes: &[LiveHomeV1],
    ) -> bool {
        if let Some(read) = locals.static_text_reference(site) {
            self.statics.insert(site.clone(), read);
        } else if let Some(read) = locals.text_reference(site) {
            self.residences.insert(site.clone(), read);
        } else if let Some(read) = locals.loop_text_reference_v1(site, homes) {
            self.joins.insert(site.clone(), read);
        } else {
            return false;
        }
        true
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn contains(&self, site: &SourceExprSiteV1) -> bool {
        self.statics.contains_key(site) || self.residences.contains_key(site) || self.joins.contains_key(site)
    }
}

#[cfg(test)]
pub(crate) fn assert_identity_for_test(
    input: ResolvedOwnerLoweringInputV1<'_>,
    frame: Rc<CheckedInitializerExpressionFrameV1>,
    next: &CheckedInitializerExpressionFrameV1,
) {
    use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Read;
    let read = next.evaluation().references().values().filter_map(|read| match read { Read::Residence(read) => Some(read), _ => None }).next().expect("residence read");
    let site = next.source().nodes()[read.node()].site();
    let mut current = PrefixLocalFlow::new(input);
    current.install_text_initializer(Rc::clone(&frame));
    let acquisition = TextResidenceAcquisitionV1::from_initializer(Rc::clone(&frame));
    current.install_text_alias(read.binding(), frame.binding(), acquisition.clone());
    assert!(current
        .text_reference(site)
        .unwrap()
        .2
        .same_source(&acquisition));
    assert!(
        current.observe(site).is_none(),
        "Text is not an Object/Scalar/BoundValue"
    );
    let snapshot = current.clone();
    assert!(
        current.join_branch_at(&snapshot, None),
        "same acquisition survives a branch clone"
    );
    current.install_uninitialized(frame.binding());
    assert!(
        current.text_reference(site).is_none(),
        "invalid root cannot retain an alias"
    );
    assert!(snapshot
        .text_reference(site)
        .unwrap()
        .2
        .same_source(&acquisition));
    let replacement = Rc::new(frame.as_ref().clone());
    current.install_text_initializer(replacement);
    assert!(
        current.text_reference(site).is_none(),
        "alias cannot follow an equal-content acquisition"
    );
    assert!(
        !current.join_branch_at(&snapshot, None),
        "different acquisitions cannot merge by binding name"
    );
}
