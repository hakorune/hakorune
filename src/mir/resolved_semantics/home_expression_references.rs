//! Retained source-read obligations and seeding of the same checked evaluation.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
/// Existing purpose proofs live once, at the exact active source node. These
/// obligations are not physical operands; entry/residence fulfillment is later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckedExpressionReferenceV1 {
    NullableResult(NullableResultReferenceV1),
    Alias(Rc<CheckedExpressionOperationLoanV1>),
    /// A local Dynamic result borrowed from its exact initializer call frame.
    /// The frame grants neither a concrete payload type nor ownership transfer.
    DynamicInvocationResult(Rc<super::super::CheckedInitializerExpressionFrameV1>),
    StaticText(super::super::StaticTextReadV1),
    Residence(super::initializer_expression::TextResidenceReadV1),
    LoopText(super::super::LoopTextReadV1),
    ArgumentEntry(crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1),
    DynamicEntry(crate::mir::normal_callable_semantic_package::DynamicEntryReadV1),
    LoopDynamic(super::super::LoopDynamicReadV1),
    FiniteEntry {
        read: crate::mir::normal_callable_semantic_package::FiniteEntryReadV1,
        exclusion: Option<Rc<super::super::SourceNullExclusionV1>>,
    },
    Scalar(CheckedScalarReferenceV1),
    /// A Local read the prefix proves directly (`DirectLocalReadV1`).
    Direct(DirectLocalReadV1),
    /// A Float Local read by `print`; `acquisition` is always `None`.
    FloatLocal(DirectLocalReadV1),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionReadDemandV1 {
    /// The prefix's own value: a borrow, a stored null or a Float.
    Declared,
    /// The checked original read.
    Original,
    /// A plain lexical scalar read.
    Lexical,
    /// Not built: a stored Map result has no emitting read yet.
    Pending,
}

/// Which producers a consumer's own contract accepts as a finite source. The
/// Dynamic equality contract keeps Core and operator sources; display also
/// reads the value range a completed ordinary call proves.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FiniteSourcesV1 {
    CoreAndOperator,
    WithOrdinaryCall,
}

/// Whether an expression node's value comes from a result with a finite set of
/// candidates: its own Core, its own checked operator (`+` yields Integer or
/// Text, `-` Integer), or the source behind the local it reads.
pub(super) fn node_result_finite_v1(
    node: usize,
    cores: &std::collections::BTreeMap<
        usize,
        crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    >,
    operations: &[std::rc::Rc<super::operator_loan::CheckedExpressionOperationLoanV1>],
    references: &std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
    sources: FiniteSourcesV1,
) -> bool {
    use crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1 as Normal;
    match cores.get(&node) {
        Some(core) => core.result_finite_v1(),
        None => operations.iter().any(|loan| loan.node() == node
                && loan.normal_result_v1() == Some(Normal::SelfContainedNonAliasingDynamicCarrier))
            || references.get(&node).is_some_and(|read| read.original_result_finite_v1(sources)),
    }
}

/// The same answer for a whole evaluation, including an ordinary call at its root.
pub(super) fn evaluation_result_finite_v1(
    evaluation: &super::evaluation::CheckedExpressionEvaluationV1,
    sources: FiniteSourcesV1,
) -> bool {
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1;
    evaluation.is_literal_carrier_v1()
        || node_result_finite_v1(0, evaluation.cores(), evaluation.operations(), evaluation.references(), sources)
        || sources == FiniteSourcesV1::WithOrdinaryCall && evaluation.calls().iter().any(|call| {
            call.site().owner() == evaluation.source().owner()
                && call.site().site() == evaluation.source().nodes()[0].site()
                && matches!(call.result_source(), Some(LocalCallResultSourceV1::Ordinary(loan))
                    if loan.result_finite_v1())
        })
}

fn producer_result_finite_v1(
    producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1,
    sources: FiniteSourcesV1,
) -> bool {
    use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
    match producer {
        Producer::Initializer(frame) => evaluation_result_finite_v1(frame.evaluation(), sources),
        Producer::BindingRebind(frame) if frame.is_lexical_dynamic_rebind_v1() =>
            evaluation_result_finite_v1(frame.evaluation(), sources),
        // An acquired arm is a source literal.
        Producer::BranchNormal(source) => source.incoming().iter()
            .all(|(_, _, input)| input.carrier()
                .is_none_or(|carrier| producer_result_finite_v1(carrier, sources))),
        _ => false,
    }
}

/// A Local read the prefix proves at its read site: the one stable live Home
/// of the binding, acquired in this owner (`acquisition`), or the stored null
/// (`None`). It lends identity or nullness only; no share moves, and it is
/// never an Alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirectLocalReadV1 {
    pub(crate) site: crate::mir::resolved_semantics::SourceExprSiteV1,
    pub(crate) binding: super::super::BindingRefV1,
    pub(crate) acquisition: Option<crate::mir::resolved_semantics::OwnedExprSiteV1>,
}
impl CheckedExpressionReferenceV1 {
    /// How this read's value is obtained. Every consumer reads this one
    /// answer; `None` is a read the general expression path lends itself.
    pub(crate) fn read_demand_v1(&self) -> Option<ExpressionReadDemandV1> {
        use super::super::NullableResultReferenceV1 as Nullable;
        use ExpressionReadDemandV1 as Demand;
        Some(match self {
            Self::Alias(_) | Self::Direct(_) | Self::FloatLocal(_)
                | Self::NullableResult(Nullable::DeclaredFrom(_)) => Demand::Declared,
            Self::Scalar(read) if read.original_read().is_some() => Demand::Original,
            Self::Scalar(_) => Demand::Lexical,
            Self::NullableResult(Nullable::StoredMapGet(_)) => Demand::Pending,
            Self::FiniteEntry { .. } | Self::DynamicEntry(_) | Self::NullableResult(_)
                | Self::DynamicInvocationResult(_) | Self::LoopText(_) | Self::LoopDynamic(_) => Demand::Original,
            Self::StaticText(_) | Self::Residence(_) | Self::ArgumentEntry(_) => return None,
        })
    }
    pub(crate) fn is_lexical_dynamic_carrier_v1(&self) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        match self {
            Self::DynamicInvocationResult(_) => true,
            Self::LoopDynamic(read) => match read.producer() {
                Producer::BranchNormal(_) => true,
                Producer::BindingRebind(frame) => frame.is_lexical_dynamic_rebind_v1(),
                _ => false,
            },
            _ => false,
        }
    }
    /// Follow a local carrier to the evaluation that produced its value. An
    /// alias has no Core of its own and asks the read it was made from.
    fn original_result_finite_v1(&self, sources: FiniteSourcesV1) -> bool {
        match self {
            Self::DynamicInvocationResult(frame) => evaluation_result_finite_v1(frame.evaluation(), sources),
            // A straight-line rebinding holds what its right-hand side made,
            // and an If join holds what either arm brought.
            Self::LoopDynamic(read) => producer_result_finite_v1(read.producer(), sources),
            _ => false,
        }
    }
    pub(crate) fn is_static_argument_local_carrier_v1(&self) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        match self {
            Self::DynamicInvocationResult(_) => true,
            Self::LoopDynamic(read) => matches!(read.producer(), Producer::BranchNormal(_)),
            _ => false,
        }
    }

    pub(crate) fn same_local_carrier_v1(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::DynamicInvocationResult(expected), Self::DynamicInvocationResult(actual)) =>
                Rc::ptr_eq(expected, actual),
            (Self::LoopDynamic(expected), Self::LoopDynamic(actual)) =>
                expected.same_lexical_read_v1(actual),
            _ => false,
        }
    }

    pub(crate) fn live_lexical_dynamic_support_v1(&self, homes: &[LiveHomeV1]) -> Option<LiveHomeV1> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        let home = match self {
            Self::DynamicInvocationResult(frame) => return frame.live_dynamic_support_v1(homes),
            Self::LoopDynamic(read) => match read.producer() {
                Producer::BindingRebind(frame) if frame.is_lexical_dynamic_rebind_v1() =>
                    LiveHomeV1::DynamicRebind(Rc::clone(frame)),
                Producer::BranchNormal(source) => LiveHomeV1::DynamicBranch(Rc::clone(source)),
                _ => return None,
            },
            _ => return None,
        };
        home.supports_dynamic_read_v1(homes).then_some(home)
    }

    pub(crate) fn has_live_dynamic_carrier_v2(&self, homes: &[LiveHomeV1]) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::{
            SourceLoopDynamicProducerV1 as Producer, SourceLoopValueProducerV1,
        };
        if self.is_lexical_dynamic_carrier_v1() {
            return self.live_lexical_dynamic_support_v1(homes).is_some();
        }
        let Self::LoopDynamic(read) = self else { return false; };
        match read.producer() {
            Producer::BindingRebind(frame) => frame.retains_dynamic_root_v2()
                && homes.contains(&LiveHomeV1::DynamicRebind(Rc::clone(frame))),
            Producer::Header(basis) => basis.admits_dynamic_rebind_home_v2(homes)
                && read.producer().invocation_home_v1().is_some_and(|support| {
                    if support == basis.binding() {
                        basis.owned_dynamic_entry_home_v2().is_some()
                    } else {
                        homes.contains(&LiveHomeV1::Stable(support))
                    }
                }),
            Producer::After { product, binding } if product.source.rebinds_dynamic_carrier_v2(*binding) =>
                homes.contains(&LiveHomeV1::LoopCarrier {
                    binding: *binding,
                    producer: SourceLoopValueProducerV1::Dynamic(read.producer().clone()),
                }),
            producer => producer.invocation_home_v1()
                .is_some_and(|owner| homes.contains(&LiveHomeV1::Stable(owner))),
        }
    }

    pub(crate) fn source_entry_requirement_v1(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1> {
        match self {
            Self::ArgumentEntry(read) => Some(read),
            Self::FiniteEntry { read, .. } => Some(read.requirement()),
            Self::DynamicEntry(read) if read.corroborates_original_read_v1() => Some(read.requirement()),
            Self::Scalar(CheckedScalarReferenceV1::CheckedAddOperand { read, .. }) if read.corroborates_original_read_v1() => Some(read.requirement()),
            _ => None,
        }
    }

    pub(crate) fn binding(&self) -> super::super::BindingRefV1 {
        match self {
            Self::Alias(loan) => {
                let CheckedExpressionOperationProofV1::NullableAliasNull { binding, .. } =
                    loan.proof
                else {
                    unreachable!("qualified alias reference")
                };
                binding
            }
            Self::NullableResult(frame) => frame.binding(),
            Self::DynamicInvocationResult(frame) => frame.binding(),
            Self::StaticText(read) => read.binding(),
            Self::Residence(read) => read.binding(),
            Self::LoopText(read) => read.binding(),
            Self::ArgumentEntry(read) => read.binding(),
            Self::DynamicEntry(read) => read.requirement().binding(),
            Self::LoopDynamic(read) => read.binding(),
            Self::FiniteEntry { read, .. } => read.requirement().binding(),
            Self::Scalar(read) => read.binding(),
            Self::Direct(read) | Self::FloatLocal(read) => read.binding,
        }
    }
    pub(crate) fn matches_node(&self, source: &Rc<ExpressionSourcePlanV1>, node: usize) -> bool {
        let Some(original) = source.nodes().get(node) else {
            return false;
        };
        if self.binding().owner() != source.owner()
            || !matches!(original.source(),
            ExpressionNodeSourceV1::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding))
                if *binding == self.binding())
        {
            return false;
        }
        match self {
            Self::Alias(loan) => {
                Rc::ptr_eq(loan.source(), source)
                    && loan
                        .nullable_alias_null_v1()
                        .is_some_and(|(reference, _)| reference == node)
            }
            Self::NullableResult(frame) => {
                frame.site().owner() == source.owner() && frame.matches_source()
            }
            Self::FloatLocal(read) => read.site == *original.site(),
            Self::DynamicInvocationResult(frame) => {
                frame.is_dynamic_value()
                    && frame.source().owner() == source.owner()
                    && frame.binding() == self.binding()
            }
            Self::StaticText(read) => read.read() == original.site(),
            Self::Residence(read) => {
                read.node() == node
                    && read.root() == read.acquisition().binding()
                    && read.acquisition().source().owner() == source.owner()
                    && read.acquisition().is_text_residence()
            }
            Self::LoopText(read) => read.matches_source_node(source, node),
            Self::ArgumentEntry(read) => {
                Rc::ptr_eq(read.source_plan(), source)
                    && read.node() == node
                    && read.read() == original.site()
            }
            Self::DynamicEntry(read) => {
                Rc::ptr_eq(read.requirement().source_plan(), source)
                    && read.requirement().node() == node
                    && read.requirement().read() == original.site()
                    && read.corroborates_original_read_v1()
            }
            Self::LoopDynamic(read) => read.matches_source_node(source, node),
            Self::FiniteEntry { read, exclusion } => {
                Rc::ptr_eq(read.requirement().source_plan(), source)
                    && read.requirement().node() == node
                    && read.requirement().read() == original.site()
                    && read.execution_leaf_class_v1(exclusion.as_deref()).is_some()
            }
            Self::Scalar(CheckedScalarReferenceV1::CheckedAddOperand { read, binary }) => {
                let requirement = read.requirement();
                read.corroborates_original_read_v1()
                    && Rc::ptr_eq(requirement.source_plan(), source)
                    && requirement.node() == node
                    && requirement.read() == original.site()
                    && binary.owner() == source.owner()
                    && source.nodes().iter().any(|parent| parent.site() == binary.site()
                        && parent.binary().is_some_and(|parent| parent.operator()
                            == crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                            && (parent.lhs() == original.site() || parent.rhs() == original.site())))
            }
            Self::Scalar(read) => read
                .original_read()
                .is_none_or(|read| read.read() == original.site()),
            Self::Direct(read) => read.site == *original.site()
                && read.acquisition.as_ref().is_none_or(|acquisition| acquisition.owner() == source.owner()),
        }
    }
}

/// Existing class obligations and original current reads share one node slot.
/// Only Original may later be fulfilled as a physical operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckedScalarReferenceV1 {
    Obligation {
        binding: super::super::BindingRefV1,
        kind: super::super::SourceScalarKind,
    },
    Original(super::super::CurrentScalarReadV1),
    /// A formal read that only its checked Add use may read as an integer:
    /// the comparison before it completed normally, so the package answers
    /// `CheckedAddOperand` for this owner, formal, read site and parent
    /// binary. It lends the formal's own Entry value; the formal itself
    /// keeps its declared class, and no other use is covered.
    CheckedAddOperand {
        read: crate::mir::normal_callable_semantic_package::DynamicEntryReadV1,
        binary: crate::mir::resolved_semantics::OwnedExprSiteV1,
    },
}
impl CheckedScalarReferenceV1 {
    pub(crate) fn binding(&self) -> super::super::BindingRefV1 {
        match self {
            Self::Obligation { binding, .. } => *binding,
            Self::Original(read) => read.binding(),
            Self::CheckedAddOperand { read, .. } => read.requirement().binding(),
        }
    }
    pub(crate) fn kind(&self) -> super::super::SourceScalarKind {
        match self {
            Self::Obligation { kind, .. } => *kind,
            Self::Original(read) => read.kind(),
            Self::CheckedAddOperand { .. } => super::super::SourceScalarKind::Integer,
        }
    }
    /// Only an Obligation carries no physical value to lend.
    pub(crate) fn is_obligation_v1(&self) -> bool {
        matches!(self, Self::Obligation { .. })
    }
    pub(crate) fn original_read(&self) -> Option<&super::super::CurrentScalarReadV1> {
        match self {
            Self::Original(read) => Some(read),
            Self::Obligation { .. } | Self::CheckedAddOperand { .. } => None,
        }
    }
}

/// Seed original references once before leaf projection. Candidate selection is
/// purpose-owned; a missing candidate remains unresolved, while a malformed
/// candidate rejects the whole expression. No runtime owner is acquired here.
pub(super) fn seed_expression_references_v1(
    prepared: &mut super::leaves::PreparedExpressionCallsV1,
    initial: Vec<(usize, CheckedExpressionReferenceV1)>,
    order: &[usize],
    candidate: &mut impl FnMut(
        usize,
        &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Result<Option<CheckedExpressionReferenceV1>, ()>,
) -> Option<std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>> {
    let source = Rc::clone(prepared.source());
    let mut proofs = std::collections::BTreeMap::new();
    // Initial loans are a list: duplicate source reads must reject, even after
    // the first loan has resolved its node and made it inactive.
    for (node, proof) in initial {
        seed_reference_v1(prepared, &source, node, proof, &mut proofs)?;
    }
    for interval in crate::mir::resolved_value_profile::expression_children::evaluation_intervals_v1(order) {
        seed_reference_interval_v1(prepared, &source, interval, candidate, &mut proofs)?;
    }
    Some(proofs)
}

fn seed_reference_interval_v1(
    prepared: &mut super::leaves::PreparedExpressionCallsV1,
    source: &Rc<ExpressionSourcePlanV1>,
    order: &[usize],
    candidate: &mut impl FnMut(
        usize,
        &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Result<Option<CheckedExpressionReferenceV1>, ()>,
    proofs: &mut std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
) -> Option<()> {
    for &node in order {
        if !prepared.is_active_reference(node) {
            continue;
        }
        let original = source.nodes().get(node)?;
        let Some(proof) = candidate(node, original.site()).ok()? else {
            continue;
        };
        seed_reference_v1(prepared, source, node, proof, proofs)?;
    }
    Some(())
}

fn seed_reference_v1(
    prepared: &mut super::leaves::PreparedExpressionCallsV1,
    source: &Rc<ExpressionSourcePlanV1>,
    node: usize,
    proof: CheckedExpressionReferenceV1,
    proofs: &mut std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
) -> Option<()> {
    use crate::mir::resolved_value_profile::{
        expression_class::ExpressionValueClassV1 as Class,
        expression_projection::ExpressionLeafClassV1 as Leaf,
    };
    if proofs.contains_key(&node) || !proof.matches_node(source, node) {
        return None;
    }
    let class = match &proof {
        CheckedExpressionReferenceV1::Alias(_) => return None,
        CheckedExpressionReferenceV1::NullableResult(frame) => {
            if !frame.accepts_prior_homes(prepared.prior_homes()) {
                return None;
            }
            Leaf::Value(
                if matches!(frame, NullableResultReferenceV1::DeclaredFrom(_)) {
                    Class::BoxReference
                } else {
                    Class::Opaque
                },
            )
        }
        CheckedExpressionReferenceV1::DynamicInvocationResult(_) => {
            if !proof.has_live_dynamic_carrier_v2(prepared.prior_homes()) {
                return None;
            }
            Leaf::Value(Class::Dynamic)
        }
        CheckedExpressionReferenceV1::FloatLocal(_) => Leaf::Value(Class::F64),
        CheckedExpressionReferenceV1::Direct(read) => match &read.acquisition {
            Some(acquisition) if acquisition.owner() == source.owner()
                && prepared.prior_homes().iter().filter(|home| home.is_stable_binding(read.binding)).count() == 1 =>
                Leaf::Value(Class::BoxReference),
            Some(_) => return None,
            None => Leaf::Value(Class::Null),
        },
        CheckedExpressionReferenceV1::Scalar(read) => Leaf::Value(match read.kind() {
            super::super::SourceScalarKind::Integer => Class::I64,
            super::super::SourceScalarKind::Bool => Class::Bool,
        }),
        CheckedExpressionReferenceV1::FiniteEntry { read, exclusion } => {
            read.execution_leaf_class_v1(exclusion.as_deref())?
        }
        CheckedExpressionReferenceV1::Residence(read) => {
            if !read.acquisition().is_text_residence()
                || !prepared
                    .prior_homes()
                    .contains(&LiveHomeV1::Text(read.acquisition().clone()))
            {
                return None;
            }
            Leaf::Value(Class::String)
        }
        CheckedExpressionReferenceV1::DynamicEntry(read) => read.leaf_class(),
        CheckedExpressionReferenceV1::LoopDynamic(_) => Leaf::Value(Class::Dynamic),
        CheckedExpressionReferenceV1::StaticText(_)
        | CheckedExpressionReferenceV1::ArgumentEntry(_)
        | CheckedExpressionReferenceV1::LoopText(_) => Leaf::Value(Class::String),
    };
    if !prepared.seed_reference(node, class) {
        return None;
    }
    proofs.insert(node, proof);
    Some(())
}

/// Current Home references use the same original proof selection for every
/// participating purpose. Purpose-specific entry loans remain with that issuer.
pub(super) fn seed_current_expression_references_with_loop_text_v1(
    prepared: &mut super::leaves::PreparedExpressionCallsV1,
    mut initial: Vec<(usize, CheckedExpressionReferenceV1)>,
    order: &[usize],
    static_reference: &mut impl FnMut(
        &super::super::SourceExprSiteV1,
    ) -> Option<super::super::StaticTextReadV1>,
    residence_reference: &mut impl FnMut(
        &super::super::SourceExprSiteV1,
    ) -> Option<(
        super::super::BindingRefV1,
        super::super::BindingRefV1,
        TextResidenceAcquisitionV1,
    )>,
    loop_text_reference: &mut impl FnMut(
        &super::super::SourceExprSiteV1,
    ) -> Option<super::super::LoopTextReadV1>,
    scalar_reference: &mut impl FnMut(
        &super::super::SourceExprSiteV1,
    ) -> Option<CheckedScalarReferenceV1>,
) -> Option<std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>> {
    use crate::mir::resolved_value_profile::{
        expression_class::ExpressionValueClassV1 as Class,
        expression_projection::ExpressionLeafClassV1 as Leaf,
    };
    let mut entry_classes: std::collections::BTreeMap<_, _> = initial.iter()
        .filter_map(|(_, proof)| {
            let CheckedExpressionReferenceV1::FiniteEntry { read, exclusion } = proof else {
                return None;
            };
            Some((read.requirement().read().clone(), read.leaf_class(exclusion.as_deref())?))
        }).collect();
    for (_, proof) in &mut initial {
        let CheckedExpressionReferenceV1::FiniteEntry { read, exclusion } = proof else {
            continue;
        };
        let Some(left) = prepared.source().string_add_rhs_v1(read.requirement().read()) else {
            continue;
        };
        if prepared.proves_text_operand_v1(left, |site| {
            if let Some(class) = entry_classes.get(site) {
                *class
            } else if static_reference(site).is_some() || residence_reference(site).is_some()
                || loop_text_reference(site).is_some()
            {
                Leaf::Value(Class::String)
            } else {
                Leaf::Unresolved
            }
        }) {
            read.select_tagged_string_add_operand_v1(exclusion.as_deref());
            if let Some(class) = read.execution_leaf_class_v1(exclusion.as_deref()) {
                entry_classes.insert(read.requirement().read().clone(), class);
            }
        }
    }
    seed_expression_references_v1(prepared, initial, order, &mut |node, site| {
        let proof = if let Some(read) = loop_text_reference(site) {
            CheckedExpressionReferenceV1::LoopText(read)
        } else if let Some(read) = static_reference(site) {
            CheckedExpressionReferenceV1::StaticText(read)
        } else if let Some((binding, root, acquisition)) = residence_reference(site) {
            CheckedExpressionReferenceV1::Residence(
                super::initializer_expression::TextResidenceReadV1::new(
                    node,
                    binding,
                    root,
                    acquisition,
                ),
            )
        } else if let Some(read) = scalar_reference(site) {
            CheckedExpressionReferenceV1::Scalar(read)
        } else {
            return Ok(None);
        };
        Ok(Some(proof))
    })
}
