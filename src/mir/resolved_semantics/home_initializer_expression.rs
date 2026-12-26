//! Original Local initializer purpose over the shared checked expression body.
use super::super::{BindingRefV1, SourceExprSiteV1};
use super::*;
use crate::mir::normal_callable_semantic_package::FiniteEntryReadV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class, expression_plan::ExpressionPlanRootV1,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(crate) struct TextResidenceReadV1 {
    node: usize,
    binding: BindingRefV1,
    root: BindingRefV1,
    acquisition: TextResidenceAcquisitionV1,
}
impl PartialEq for TextResidenceReadV1 {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
            && self.binding == other.binding
            && self.root == other.root
            && self.acquisition.same_source(&other.acquisition)
    }
}
impl Eq for TextResidenceReadV1 {}
impl TextResidenceReadV1 {
    pub(super) fn new(
        node: usize,
        binding: BindingRefV1,
        root: BindingRefV1,
        acquisition: TextResidenceAcquisitionV1,
    ) -> Self {
        Self {
            node,
            binding,
            root,
            acquisition,
        }
    }
    pub(crate) fn node(&self) -> usize {
        self.node
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn root(&self) -> BindingRefV1 {
        self.root
    }
    pub(crate) fn acquisition(&self) -> &TextResidenceAcquisitionV1 {
        &self.acquisition
    }
}
type SignedRootSum = Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InitializerDestinationV1 {
    signed_root_sum: Option<SignedRootSum>,
    dynamic_alias: Option<LiveHomeV1>,
}

pub(crate) type CheckedInitializerExpressionFrameV1 = CheckedBindingWriteV1<InitializerDestinationV1>;
impl CheckedInitializerExpressionFrameV1 {
    pub(crate) fn signed_root_sum(
        &self,
    ) -> Option<&Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>> {
        self.destination.signed_root_sum.as_ref()
    }
    pub(crate) fn text_acquisition_v1(self: &Rc<Self>) -> TextResidenceAcquisitionV1 {
        TextResidenceAcquisitionV1::from_initializer(Rc::clone(self))
    }
    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        self.evaluation.prior_homes()
    }
    pub(crate) fn entry_reads(&self) -> Vec<&FiniteEntryReadV1> {
        self.evaluation
            .references()
            .values()
            .filter_map(|read| match read {
                CheckedExpressionReferenceV1::FiniteEntry { read, .. } => Some(read),
                _ => None,
            })
            .collect()
    }
    pub(crate) fn plain_literal_v1(&self) -> Option<&super::super::ResolvedLiteralSourceV1> {
        if self.owns_root() {
            return None;
        }
        let ExpressionNodeSourceV1::Literal(literal) = self.source().nodes().first()?.source() else {
            return None;
        };
        Some(literal)
    }
    pub(crate) fn reuses_initializer_v1(&self) -> bool {
        self.is_text_residence()
            || self.owns_dynamic_result_v1()
            || self.reuses_null_literal_v1()
    }

    pub(crate) fn reuses_null_literal_v1(&self) -> bool {
        self.source().root().initializer()
            .is_some_and(|initializer| initializer.declared_type_name().is_none())
            && matches!(self.plain_literal_v1(), Some(super::super::ResolvedLiteralSourceV1::Null
                | super::super::ResolvedLiteralSourceV1::Float(_)))
    }
    pub(crate) fn is_i64(&self) -> bool {
        self.evaluation.root_class() == Leaf::Value(Class::I64)
    }
    /// An exact Bool Local produced by a verified expression.
    pub(crate) fn is_bool(&self) -> bool {
        self.evaluation.root_class() == Leaf::Value(Class::Bool)
    }
    pub(crate) fn is_text_residence(&self) -> bool {
        self.checks_text_destination_v1()
            || self.evaluation.root_class() == Leaf::Value(Class::String)
                && (self.evaluation.owned_text_root_node_v1().is_some()
                    || self.evaluation.text_snapshot_root_v1().is_some())
    }
    pub(crate) fn checks_text_destination_v1(&self) -> bool {
        self.source().root().initializer().is_some_and(declares_text_v1)
            && self.evaluation.has_checked_text_operand_v1()
    }
    /// A Text-proven Array dynamic get is an owned carrier; the Local owns a Text snapshot of it.
    pub(crate) fn materializes_root(&self) -> bool {
        self.is_text_residence() && self.evaluation.owned_text_root_node_v1().is_none()
    }
    pub(crate) fn owns_dynamic_result_v1(&self) -> bool {
        self.evaluation.owns_dynamic_root_v1() && !self.checks_text_destination_v1()
    }
    /// An alias borrows the original carrier without acquiring a Home.
    pub(crate) fn is_dynamic_alias(&self) -> bool {
        self.destination.dynamic_alias.is_some()
    }
    pub(crate) fn is_dynamic_value(&self) -> bool {
        self.owns_dynamic_result_v1() || self.is_dynamic_alias()
    }
    pub(crate) fn dynamic_support_v1(&self) -> Option<LiveHomeV1> {
        if self.owns_dynamic_result_v1() {
            return Some(LiveHomeV1::Stable(self.binding()));
        }
        self.destination.dynamic_alias.clone()
    }
    pub(crate) fn live_dynamic_support_v1(&self, homes: &[LiveHomeV1]) -> Option<LiveHomeV1> {
        let support = self.dynamic_support_v1()?;
        if support.supports_dynamic_read_v1(homes) {
            return Some(support);
        }
        if !self.owns_dynamic_result_v1() {
            return self.evaluation.references().get(&0)?.live_lexical_dynamic_support_v1(homes);
        }
        let mut matching = homes.iter().filter(|home| matches!(home,
            LiveHomeV1::DynamicRebind(frame) if frame.moved_dynamic_initializer_v2()
                .is_some_and(|original| std::ptr::eq(original.as_ref(), self))));
        let support = matching.next()?;
        matching.next().is_none().then(|| support.clone())
    }
    pub(crate) fn dynamic_home_binding_v1(&self) -> Option<BindingRefV1> {
        match self.dynamic_support_v1()? {
            LiveHomeV1::Stable(binding) => Some(binding),
            _ => None,
        }
    }
    pub(crate) fn owns_root(&self) -> bool {
        self.evaluation.owned_result_nodes().contains(&0) || self.checks_text_destination_v1()
    }
}

fn dynamic_alias_support_v1(evaluation: &CheckedExpressionEvaluationV1) -> Option<LiveHomeV1> {
    if evaluation.root_class() != Leaf::Value(Class::Dynamic)
        || evaluation.source().nodes().len() != 1
        || evaluation.owned_result_nodes().contains(&0)
    {
        return None;
    }
    let original = evaluation.references().get(&0)?;
    if !original.is_lexical_dynamic_carrier_v1() {
        return None;
    }
    original.live_lexical_dynamic_support_v1(evaluation.prior_homes())
}

pub(in crate::mir::resolved_semantics) fn declares_text_v1(
    initializer: &crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
) -> bool {
    initializer.declared_type_name()
        .is_some_and(crate::mir::declared_type_storage::is_declared_text_type_name_v1)
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn qualify_initializer_expression_v1<E>(
    prepared: super::leaves::PreparedExpressionCallsV1,
    entry_reads: &[FiniteEntryReadV1],
    dynamic_entry_reads: &[crate::mir::normal_callable_semantic_package::DynamicEntryReadV1],
    checked_add_reads: &[(crate::mir::normal_callable_semantic_package::DynamicEntryReadV1, crate::mir::resolved_semantics::OwnedExprSiteV1)],
    dynamic_local_reference: &mut impl FnMut(
        &SourceExprSiteV1,
    ) -> Option<CheckedExpressionReferenceV1>,
    signed_root_sum: Option<Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>>,
    // A selected source Loop body evaluates even a scalar literal or plain
    // read through one complete frame; the caller proves that context.
    loop_scalar_frame: bool,
    entry_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<(BindingRefV1, BindingRefV1)>,
    entry_refinement: &mut impl FnMut(
        &SourceExprSiteV1,
        BindingRefV1,
        BindingRefV1,
    ) -> Option<
        Rc<crate::mir::resolved_semantics::home_new_prefix::SourceNullExclusionV1>,
    >,
    local_text: &super::super::local_flow::LocalExpressionTextReadsV1,
    scalar_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<super::super::CurrentScalarReadV1>,
    field_request: &mut impl FnMut(&SourceExprSiteV1) -> Option<LocalFieldReadRequestV1>,
    can_install: &mut impl FnMut(&HomeExpressionPlanV1) -> bool,
    field_batch: &mut impl FnMut(
        &[LocalFieldReadRequestV1],
        super::super::LocalFieldReadDemandV1,
    ) -> Result<bool, E>,
) -> Result<Option<HomeExpressionPlanV1>, E> {
    if !prepared.is_local_initializer() {
        return Ok(None);
    }
    let prior_homes = prepared.prior_homes().to_vec();
    let source = Rc::clone(prepared.source());
    let has_core = prepared.has_core();
    let ExpressionPlanRootV1::LocalInitializer { initializer, .. } = source.root() else {
        return Ok(None);
    };
    if initializer.binding().owner() != source.owner()
        || source.nodes().first().map(|node| node.site()) != initializer.initializer_site()
    {
        return Ok(None);
    }
    if !source.admits_prior_homes_v1(&prior_homes) {
        return Ok(None);
    }
    if !source.children_always_known_v1() {
        return Ok(None);
    }
    let mut initial = Vec::new();
    for (node, original) in source.nodes().iter().enumerate() {
        if prepared.is_active_reference(node) {
            if let Some(read) = dynamic_local_reference(original.site()) {
                initial.push((node, read));
            }
        }
    }
    for read in entry_reads {
        let requirement = read.requirement();
        if entry_reference(requirement.read())
            != Some((requirement.binding(), requirement.formal().1))
        {
            return Ok(None);
        }
        let exclusion = entry_refinement(
            requirement.read(),
            requirement.binding(),
            requirement.formal().1,
        );
        initial.push((
            requirement.node(),
            CheckedExpressionReferenceV1::FiniteEntry {
                read: read.clone(),
                exclusion,
            },
        ));
    }
    for read in dynamic_entry_reads {
        let requirement = read.requirement();
        if entry_reference(requirement.read())
            != Some((requirement.binding(), requirement.formal().1))
            || !read.corroborates_original_read_v1()
        {
            return Ok(None);
        }
        initial.push((
            requirement.node(),
            CheckedExpressionReferenceV1::DynamicEntry(read.clone()),
        ));
    }
    for (read, binary) in checked_add_reads {
        let requirement = read.requirement();
        if entry_reference(requirement.read())
            != Some((requirement.binding(), requirement.formal().1))
            || !read.corroborates_original_read_v1()
        {
            return Ok(None);
        }
        initial.push((
            requirement.node(),
            CheckedExpressionReferenceV1::Scalar(
                super::evaluation::CheckedScalarReferenceV1::CheckedAddOperand {
                    read: read.clone(),
                    binary: binary.clone(),
                },
            ),
        ));
    }
    let Ok((evaluation, fields, _)) = super::qualification::qualify_expression_evaluation_v1(
        prepared,
        initial,
        &mut |site| local_text.statics.get(site).cloned(),
        &mut |site| local_text.residences.get(site).cloned(),
        &mut |site| local_text.joins.get(site).cloned(),
        &mut |site| {
            scalar_reference(site).map(super::evaluation::CheckedScalarReferenceV1::Original)
        },
        field_request,
    )?
    else {
        return Ok(None);
    };
    let classes = &evaluation.classes;
    let reference_proofs = evaluation.references();
    let root_call = evaluation
        .calls()
        .iter()
        .find(|call| call.site().site() == source.nodes()[0].site());
    let signed_current = signed_root_sum.as_ref().is_some_and(|sum| {
        sum.signed_only()
            && matches!(
                source.nodes()[0].source(),
                ExpressionNodeSourceV1::Reference(_)
            )
            && matches!(reference_proofs.get(&0), Some(CheckedExpressionReferenceV1::Scalar(read))
            if read.original_read().is_some_and(|read| read.read() == source.nodes()[0].site()))
    });
    if signed_root_sum.is_some() && (!signed_current || classes[0] != Leaf::Value(Class::I64)) {
        return Ok(None);
    }
    let dynamic_owned_root = evaluation.owns_dynamic_root_v1();
    let dynamic_alias = (!declares_text_v1(initializer))
        .then(|| dynamic_alias_support_v1(&evaluation)).flatten();
    // R16: a root comparison over exact operands is a Bool Local. The comparison table names
    // the family; the shared qualifier admits the operand classes.
    let bool_comparison = classes[0] == Leaf::Value(Class::Bool)
        && source.nodes()[0].binary().is_some_and(|binary| {
            crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(
                binary.operator(),
            )
            .is_some()
        });
    let copy_root = source.copy_operand_node_v1(0).is_some();
    let bool_read = evaluation.cores().get(&0).is_some_and(|core|
        core.scalar_read_result_class_v1() == Some(Class::Bool));
    let bool_root = bool_comparison
        || (classes[0] == Leaf::Value(Class::Bool)
            && (copy_root || bool_read || source.not_operand_node_v1(0).is_some()));
    if evaluation.transfers_node(0)
        || (!matches!(classes[0], Leaf::Value(Class::String | Class::I64))
            && !dynamic_owned_root
            && dynamic_alias.is_none()
            && !(declares_text_v1(initializer) && evaluation.has_checked_text_operand_v1())
            && !bool_root
            // A Float root is one literal constant; no operator yields one.
            && !(classes[0] == Leaf::Value(Class::F64)
                && matches!(source.nodes()[0].source(), ExpressionNodeSourceV1::Literal(_))))
        || (classes[0] == Leaf::Value(Class::I64)
            && !has_core
            && root_call.is_none()
            && !entry_reads
                .iter()
                .any(|read| read.requirement().node() == 0 && read.signed_only())
            && !signed_current
            && !loop_scalar_frame
            && source.nodes()[0].binary().is_none()
            && !copy_root)
    {
        return Ok(None);
    }
    // Destination owns the installed Text root; child acquisitions stay in
    // the common ordered evaluation regardless of the destination's class.
    if classes[0] == Leaf::Value(Class::String) && !evaluation.owned_result_nodes().contains(&0) {
        return Ok(None);
    }
    let Some(candidate) = initializer_plan_v1(evaluation, InitializerDestinationV1 {
        signed_root_sum,
        dynamic_alias,
    }) else {
        return Ok(None);
    };
    Ok(ExpressionPlanInstallationV1::with_fields(candidate, &fields, can_install, field_batch)?.ok())
}

/// A previously unqualified Loop Local can gain an execution frame only
/// when the source join acquires its exact reaching initializer.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn qualify_branch_literal_initializer_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    initializer: &crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
    proof: &crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1,
    homes: &[LiveHomeV1],
) -> Option<HomeExpressionPlanV1> {
    let definition = initializer.initializer_site()?;
    if proof.binding() != initializer.binding() || !proof.acquires_initializer_v1(definition) {
        return None;
    }
    let ledger = input.forest().callable_source_ledger(input.owner()).ok()?;
    let source = crate::mir::resolved_value_profile::expression_plan::local_expression_source_plan_v1(
        &ledger, input.body_shape(), initializer,
    ).ok()?;
    if !source.admits_prior_homes_v1(homes) {
        return None;
    }
    let prepared = super::leaves::prepare_expression_calls_v1::<std::convert::Infallible>(
        &source, super::leaves::ExpressionLeafProfileV1::LocalInitializer,
        &BTreeMap::new(), homes, &mut |_| Ok(None),
    ).ok()??;
    let (evaluation, fields, _) = super::qualification::qualify_expression_evaluation_v1::<std::convert::Infallible>(
        prepared, Vec::new(), &mut |_| None, &mut |_| None, &mut |_| None,
        &mut |_| None, &mut |_| None,
    ).ok()?.ok()?;
    if !fields.is_empty() {
        return None;
    }
    initializer_plan_v1(evaluation, InitializerDestinationV1 {
        signed_root_sum: None,
        dynamic_alias: None,
    })
}

fn initializer_plan_v1(
    evaluation: CheckedExpressionEvaluationV1,
    destination: InitializerDestinationV1,
) -> Option<HomeExpressionPlanV1> {
    let source = Rc::clone(evaluation.source());
    let binding = source.root().initializer()?.binding();
    let frame = Rc::new(CheckedBindingWriteV1::new(evaluation, binding, destination));
    let candidate = HomeExpressionPlanV1 {
        initializer_frame: Some(super::InitializerFrameV1::Evaluation(frame)),
        ..HomeExpressionPlanV1::for_source(Rc::clone(&source))
    };
    candidate.is_consistent().then_some(candidate)
}

/// The existing alias/null law lends its same non-owning Bool to the ordinary
/// evaluator; Eq/Ne permission does not come from the general Dynamic domain.
pub(crate) fn qualify_alias_null_initializer_v1(
    source: Rc<ExpressionSourcePlanV1>,
    binding: BindingRefV1,
    root: BindingRefV1,
    class: Box<str>,
    homes: &[LiveHomeV1],
) -> Option<HomeExpressionPlanV1> {
    source.root().initializer()?;
    let binary = source.nodes().first()?.binary()?;
    let index = |site| source.nodes().iter().position(|node| node.site() == site);
    let (left, right) = (index(binary.lhs())?, index(binary.rhs())?);
    let (reference, null) = if matches!(
        source.nodes()[left].source(),
        ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Null)
    ) {
        (right, left)
    } else {
        (left, right)
    };
    let loan = Rc::new(CheckedExpressionOperationLoanV1 {
        plan: Rc::clone(&source),
        node: 0,
        proof: CheckedExpressionOperationProofV1::NullableAliasNull {
            reference,
            null,
            binding,
            root,
            class,
        },
    });
    loan.nullable_alias_null_v1()?;
    let order = source.ordered_postorder_v1().ok()?;
    let mut classes = vec![Leaf::Unresolved; source.nodes().len()];
    classes[0] = Leaf::Value(Class::Bool);
    classes[reference] = Leaf::Value(Class::BoxReference);
    classes[null] = Leaf::Value(Class::Null);
    if order.iter().any(|node| classes[*node] == Leaf::Unresolved) {
        return None;
    }
    let evaluation = CheckedExpressionEvaluationV1 {
        scalar_carrier_return: None,
        literal_carrier: false,
        text_constant: false,
        source,
        prior_homes: homes.into(),
        ownership: crate::mir::resolved_semantics::home_new_prefix::ExpressionOwnershipV1::entry(
            homes,
        ),
        order: order.into(),
        classes: classes.into(),
        calls: Box::new([]),
        cores: BTreeMap::new(),
        references: BTreeMap::from([(
            reference,
            CheckedExpressionReferenceV1::Alias(Rc::clone(&loan)),
        )]),
        operations: vec![loan].into(),
        owned_results: Box::new([]),
        transferred_inputs: Default::default(),
        truth_nodes: Default::default(),
    };
    // This evaluation bypasses the shared qualifier, so it checks its own
    // reference coverage once here.
    if !evaluation.reference_coverage_is_exact() {
        return None;
    }
    initializer_plan_v1(evaluation, InitializerDestinationV1 {
        signed_root_sum: None,
        dynamic_alias: None,
    })
}
