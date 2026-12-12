//! Completed semantic argument qualification at the real covered Prefix point.
//! Mandatory entry requirements remain obligations, not physical descriptors.
use super::super::{BindingRefV1, OwnedExprSiteV1, SourceExprSiteV1, SourceScalarKind};
use super::*;
use crate::mir::normal_callable_semantic_package::{
    ArgumentExpressionSourceLoanV1, BorrowedFormalEntryReadRequirementV1,
};
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class, expression_plan::ExpressionPlanRootV1,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckedStaticArgumentTransportV1 {
    I64,
    Text,
    Carrier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CheckedArgumentExpressionFrameV1 {
    evaluation: CheckedExpressionEvaluationV1,
    source_loan: ArgumentExpressionSourceLoanV1,
    static_transport: Option<CheckedStaticArgumentTransportV1>,
}
impl CheckedArgumentExpressionFrameV1 {
    pub(crate) fn matches_argument_site_v1(
        &self,
        call: &OwnedExprSiteV1,
        ordinal: u32,
        site: &SourceExprSiteV1,
    ) -> bool {
        let source = self.source();
        source.owner() == call.owner()
            && std::rc::Rc::ptr_eq(self.source_loan().plan(), source)
            && self.evaluation().reference_coverage_is_exact()
            && matches!(
                source.root(),
                ExpressionPlanRootV1::CallArgument { call: original, ordinal: original_ordinal, .. }
                    if original.owner() == call.owner()
                        && original.site() == call.site()
                        && *original_ordinal == ordinal
                        && original.arguments().get(ordinal as usize).is_some_and(|argument|
                            argument.ordinal() == ordinal && argument.site() == site)
                        && source.nodes().first().is_some_and(|root| root.site() == site)
            )
    }

    pub(crate) fn is_i64(&self) -> bool {
        self.evaluation.root_class() == Leaf::Value(Class::I64)
    }
    /// The qualified frame owns the class used by the static source lender.
    pub(crate) fn corroborates_static_result_v1(&self) -> bool {
        let source = &self.source_loan;
        let expected = static_argument_result_class_v1(source);
        self.evaluation.root_class() == Leaf::Value(expected)
            || self.checks_text_destination_v1()
    }

    pub(crate) fn checks_text_destination_v1(&self) -> bool {
        self.source_loan.has_text_destination_v1()
            && self.evaluation.has_checked_text_operand_v1()
    }

    pub(crate) fn is_computed_borrowed_carrier_v1(&self) -> bool {
        computed_carrier_matches_v1(&self.evaluation, &self.source_loan)
    }

    pub(crate) fn defers_dynamic_argument_end_v1(&self) -> bool {
        self.is_computed_borrowed_carrier_v1()
            || self.source_loan.preserves_original_kind()
                && owned_dynamic_operator_root_v1(&self.evaluation)
    }

    pub(crate) fn static_transport_v1(&self) -> Option<CheckedStaticArgumentTransportV1> {
        self.static_transport
    }

    pub(crate) fn is_borrowed_carrier_v1(&self) -> bool {
        self.static_transport == Some(CheckedStaticArgumentTransportV1::Carrier)
    }

    pub(crate) fn has_scalar_completion(&self) -> bool {
        self.is_i64() || self.source_loan.preserves_original_kind()
            && !self.defers_dynamic_argument_end_v1()
            && matches!(self.evaluation.root_class(),
                Leaf::Value(Class::Dynamic | Class::Bool | Class::Null))
    }
    /// Argument purpose obtains independent Text residence for a readonly root.
    pub(crate) fn materializes_root(&self) -> bool {
        !self.has_scalar_completion()
            && !self.defers_dynamic_argument_end_v1()
            && self.evaluation.owned_text_root_node_v1().is_none()
    }
    pub(crate) fn evaluation(&self) -> &CheckedExpressionEvaluationV1 {
        &self.evaluation
    }
    pub(crate) fn source_loan(&self) -> &ArgumentExpressionSourceLoanV1 {
        &self.source_loan
    }
    pub(crate) fn source(&self) -> &Rc<ExpressionSourcePlanV1> {
        self.evaluation.source()
    }
    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        self.evaluation.prior_homes()
    }
    pub(crate) fn references(&self) -> BTreeMap<usize, (BindingRefV1, SourceScalarKind)> {
        self.evaluation
            .references()
            .iter()
            .filter_map(|(&node, read)| match read {
                CheckedExpressionReferenceV1::Scalar(read) => {
                    Some((node, (read.binding(), read.kind())))
                }
                _ => None,
            })
            .collect()
    }
    pub(crate) fn transfers_node(&self, node: usize) -> bool {
        self.evaluation.transfers_node(node)
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn qualify_argument_expression_v1<E>(
    core: ArgumentExpressionSourceLoanV1,
    statement: &SourceStmtSiteV1,
    prior_homes: &[LiveHomeV1],
    text_reads: &[BorrowedFormalEntryReadRequirementV1],
    finite_entry_reads: &[crate::mir::normal_callable_semantic_package::FiniteEntryReadV1],
    dynamic_entry_reads: &[crate::mir::normal_callable_semantic_package::DynamicEntryReadV1],
    loop_dynamic_reads: &[super::super::LoopDynamicReadV1],
    local_dynamic_reads: Vec<(usize, Rc<super::CheckedInitializerExpressionFrameV1>)>,
    text_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<(BindingRefV1, BindingRefV1)>,
    local_text: &super::super::local_flow::LocalExpressionTextReadsV1,
    scalar_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<super::super::CurrentScalarReadV1>,
    field_request: &mut impl FnMut(&SourceExprSiteV1) -> Option<LocalFieldReadRequestV1>,
    source_call: &mut impl FnMut(
        &OwnedExprSiteV1,
    ) -> Result<Option<super::leaves::ExpressionCallSourceV1>, E>,
    can_install: &mut impl FnMut(&HomeExpressionPlanV1) -> bool,
    field_batch: &mut impl FnMut(
        &[LocalFieldReadRequestV1],
        super::super::LocalFieldReadDemandV1,
    ) -> Result<bool, E>,
) -> Result<Option<HomeExpressionPlanV1>, E> {
    let source = Rc::clone(core.plan());
    let ExpressionPlanRootV1::CallArgument {
        statement: original,
        call,
        ordinal,
    } = source.root()
    else {
        return Ok(None);
    };
    let Some(root) = source.nodes().first() else {
        return Ok(None);
    };
    if original != statement
        || call.owner() != source.owner()
        || call
            .arguments()
            .get(*ordinal as usize)
            .is_none_or(|arg| arg.ordinal() != *ordinal || arg.site() != root.site())
    {
        return Ok(None);
    }
    if let Some(resolver) = core.resolver_source() {
        let method = resolver.source();
        if method.owner() != source.owner()
            || root.site() != method.site()
            || !matches!(root.source(), ExpressionNodeSourceV1::MethodCall)
        {
            return Ok(None);
        }
    } else if !core.requires_i64_v1()
        && !core.preserves_original_kind()
        && !core.has_text_destination_v1()
        && !core.ordinary_call_is(root.site())
        && !matches!(
            root.source(),
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::String(_))
                | ExpressionNodeSourceV1::Reference(
                    crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(_)
                )
        )
        && !root.binary().is_some_and(|binary| {
            binary.operator() == crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
        })
    {
        return Ok(None);
    }
    if !source.admits_prior_homes_v1(prior_homes) {
        return Ok(None);
    }
    if !source.children_always_known_v1() {
        return Ok(None);
    }
    if crate::config::env::builder_debug_enabled() {
        eprintln!(
            "[argument-expression] source preflight complete nodes={}",
            source.nodes().len()
        );
    }
    let mut seed_nodes = std::collections::BTreeSet::new();
    let mut finite_proofs = BTreeMap::new();
    for read in finite_entry_reads {
        let requirement = read.requirement();
        let node = requirement.node();
        if !core.signed_operand_contains(requirement.read())
            || text_reference(requirement.read())
                != Some((requirement.binding(), requirement.formal().1))
            || source.nodes().get(node).is_none_or(|original| {
                original.site() != requirement.read()
                    || !matches!(original.source(), ExpressionNodeSourceV1::Reference(
                        crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)
                    ) if *binding == requirement.binding())
            })
            || !read.signed_only()
            || read.leaf_class(None) != Some(Leaf::Value(Class::I64))
            || !seed_nodes.insert(node)
            || finite_proofs
                .insert(
                    node,
                    CheckedExpressionReferenceV1::FiniteEntry {
                        read: read.clone(),
                        exclusion: None,
                    },
                )
                .is_some()
        {
            return Ok(None);
        }
    }
    let mut dynamic_proofs = BTreeMap::new();
    for read in dynamic_entry_reads {
        let requirement = read.requirement();
        let node = requirement.node();
        if !core.dynamic_operand_contains(requirement.read())
            || text_reference(requirement.read())
                != Some((requirement.binding(), requirement.formal().1))
            || source.nodes().get(node).is_none_or(|original| {
                original.site() != requirement.read()
                    || !matches!(original.source(), ExpressionNodeSourceV1::Reference(
                        crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)
                    ) if *binding == requirement.binding())
            })
            || !read.corroborates_original_read_v1()
            || !seed_nodes.insert(node)
            || dynamic_proofs
                .insert(
                    node,
                    CheckedExpressionReferenceV1::DynamicEntry(read.clone()),
                )
                .is_some()
        {
            return Ok(None);
        }
    }
    let mut loop_dynamic_proofs = BTreeMap::new();
    for read in loop_dynamic_reads {
        let Some(node) = source
            .nodes()
            .iter()
            .position(|original| original.site() == read.read())
        else {
            return Ok(None);
        };
        if source
            .nodes()
            .iter()
            .filter(|original| original.site() == read.read())
            .count()
            != 1
            || !core.dynamic_operand_contains(read.read())
            || !read.matches_source_node(&source, node)
            || !seed_nodes.insert(node)
            || loop_dynamic_proofs
                .insert(
                    node,
                    CheckedExpressionReferenceV1::LoopDynamic(read.clone()),
                )
                .is_some()
        {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[argument-expression] loop Dynamic source rejected read={:?} node={node} core_dynamic={} source_match={} duplicate_site={}",
                    read.read(), core.dynamic_operand_contains(read.read()), read.matches_source_node(&source, node),
                    source.nodes().iter().filter(|original| original.site() == read.read()).count() != 1);
            }
            return Ok(None);
        }
    }

    let mut static_reads = Vec::new();
    let mut residence_reads = Vec::new();
    for (index, node) in source.nodes().iter().enumerate() {
        let ExpressionNodeSourceV1::Reference(
            crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding),
        ) = node.source()
        else {
            continue;
        };
        if !core.text_operand_is(node.site()) {
            continue;
        }
        if let Some(read) = local_text.statics.get(node.site()).cloned() {
            if read.read() != node.site() || read.binding() != *binding || !seed_nodes.insert(index)
            {
                return Ok(None);
            }
            static_reads.push(read);
        } else if let Some((current, root, acquisition)) = local_text.residences.get(node.site()).cloned() {
            if current != *binding
                || root != acquisition.binding()
                || acquisition.source().owner() != source.owner()
                || (acquisition.owns_root()
                    && !prior_homes.contains(&LiveHomeV1::Text(acquisition.clone())))
                || !seed_nodes.insert(index)
            {
                return Ok(None);
            }
            residence_reads.push(super::initializer_expression::TextResidenceReadV1::new(
                index,
                current,
                root,
                acquisition,
            ));
        }
    }
    for read in text_reads {
        if !Rc::ptr_eq(read.source_plan(), &source)
            || !core.text_operand_is(read.read())
            || text_reference(read.read()) != Some((read.binding(), read.formal().1))
        {
            return Ok(None);
        }
        let index = read.node();
        if source.nodes().get(index).is_none_or(|node| node.site() != read.read()
            || !matches!(node.source(), ExpressionNodeSourceV1::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) if *binding == read.binding()))
            || !seed_nodes.insert(index) { return Ok(None); }
    }
    if crate::config::env::builder_debug_enabled() {
        eprintln!(
            "[argument-expression] reference seeds complete loop_dynamic={}",
            loop_dynamic_reads.len()
        );
    }
    let Some(prepared) = super::leaves::prepare_expression_calls_v1(
        &source,
        super::leaves::ExpressionLeafProfileV1::Argument,
        &BTreeMap::new(),
        prior_homes,
        source_call,
    )?
    else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[argument-expression] nested source call preparation failed");
        }
        return Ok(None);
    };
    let Some(core_i64_inputs) = prepared.i64_core_input_reference_nodes_v1() else {
        return Ok(None);
    };
    let mut initial = Vec::new();
    if let Some(frame) = core.borrowed_carrier_v1() {
        let proof = CheckedExpressionReferenceV1::DynamicInvocationResult(Rc::clone(frame));
        if !proof.matches_node(&source, 0)
            || prepared.transfers_node_v1(0)
            || !frame.dynamic_home_binding_v1().is_some_and(|owner|
                prior_homes.contains(&LiveHomeV1::Stable(owner)))
            || !seed_nodes.insert(0)
        {
            return Ok(None);
        }
        initial.push((0, proof));
    }
    for (node, frame) in local_dynamic_reads {
        // The selected call owns transferred receiver and argument reads.
        if prepared.transfers_node_v1(node) {
            continue;
        }
        if !seed_nodes.insert(node) {
            return Ok(None);
        }
        initial.push((node, CheckedExpressionReferenceV1::DynamicInvocationResult(frame)));
    }
    for (node, proof) in finite_proofs
        .into_iter()
        .chain(dynamic_proofs)
        .chain(loop_dynamic_proofs)
    {
        if prepared.transfers_node_v1(node) {
            return Ok(None);
        }
        initial.push((node, proof));
    }
    for read in static_reads {
        let Some(node) = source
            .nodes()
            .iter()
            .position(|node| node.site() == read.read())
        else {
            return Ok(None);
        };
        if !prepared.transfers_node_v1(node) {
            initial.push((node, CheckedExpressionReferenceV1::StaticText(read)));
        }
    }
    for read in residence_reads {
        if !prepared.transfers_node_v1(read.node()) {
            initial.push((read.node(), CheckedExpressionReferenceV1::Residence(read)));
        }
    }
    for read in text_reads {
        if !prepared.transfers_node_v1(read.node()) {
            initial.push((
                read.node(),
                CheckedExpressionReferenceV1::ArgumentEntry(read.clone()),
            ));
        }
    }
    for (node, original) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(node) || seed_nodes.contains(&node) {
            continue;
        }
        if let Some(read) = local_text.joins.get(original.site()).cloned() {
            let proof = CheckedExpressionReferenceV1::LoopText(read);
            if !proof.matches_node(&source, node) {
                return Ok(None);
            }
            initial.push((node, proof));
            continue;
        }
        if !(core.signed_operand_contains(original.site()) || core_i64_inputs.contains(&node)) {
            continue;
        }
        let Some(read) = scalar_reference(original.site()) else {
            continue;
        };
        let kind = read.kind();
        let proof = CheckedExpressionReferenceV1::Scalar(CheckedScalarReferenceV1::Original(read));
        if !proof.matches_node(&source, node)
            || !(kind == SourceScalarKind::Integer
                || core.preserves_original_kind() && kind == SourceScalarKind::Bool)
        {
            return Ok(None);
        }
        initial.push((node, proof));
    }
    let Ok((evaluation, fields, _)) = super::qualification::qualify_expression_evaluation_v1(
        prepared,
        initial,
        &mut |_| None,
        &mut |_| None,
        &mut |_| None,
        &mut |_| None,
        field_request,
    )?
    else {
        return Ok(None);
    };
    let expected = static_argument_result_class_v1(&core);
    let accepted_class = if core.has_text_destination_v1() {
        evaluation.root_class() == Leaf::Value(Class::String)
            || evaluation.has_checked_text_operand_v1()
    } else if core.requires_computed_carrier_v1() {
        computed_carrier_matches_v1(&evaluation, &core)
    } else if core.preserves_original_kind() {
        match evaluation.root_class() {
            Leaf::Value(Class::I64 | Class::Bool | Class::String | Class::Null) => true,
            Leaf::Value(Class::Dynamic) => matches!(evaluation.references().get(&0),
                Some(CheckedExpressionReferenceV1::DynamicEntry(_)))
                || evaluation.borrowed_dynamic_carrier_read_v1(0)
                || owned_dynamic_operator_root_v1(&evaluation),
            _ => false,
        }
    } else {
        evaluation.root_class() == Leaf::Value(expected)
    };
    if !accepted_class
        || evaluation.transfers_node(0)
    {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[argument-expression] root rejected class={:?} expected={expected:?} transferred={}", evaluation.root_class(), evaluation.transfers_node(0));
        }
        return Ok(None);
    }
    if core.resolver_source().is_some_and(|original| {
        !evaluation
            .cores()
            .get(&0)
            .is_some_and(|retained| std::ptr::eq(retained.source(), original))
    }) {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[argument-expression] original Core source differs from retained Core node");
        }
        return Ok(None);
    }
    let static_transport = static_argument_transport_v1(&evaluation, &core);
    let frame = Rc::new(CheckedArgumentExpressionFrameV1 {
        static_transport,
        evaluation,
        source_loan: core,
    });
    if !frame.evaluation().reference_coverage_is_exact() {
        return Ok(None);
    }
    let candidate = HomeExpressionPlanV1 {
        argument_frame: Some(frame),
        ..HomeExpressionPlanV1::for_source(Rc::clone(&source))
    };
    ExpressionPlanInstallationV1::with_fields(candidate, &fields, can_install, field_batch)
        .map(Result::ok)
}

/// An existing checked operation can lend its owned result to the call.
/// Its Dynamic input must be an actual carrier, rather than a tagged formal.
fn owned_dynamic_operator_root_v1(evaluation: &CheckedExpressionEvaluationV1) -> bool {
    use crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1;
    if evaluation.root_class() != Leaf::Value(Class::Dynamic)
        || !evaluation.owned_result_nodes().contains(&0)
    {
        return false;
    }
    let source = evaluation.source();
    let Some(binary) = source.nodes()[0].binary() else {
        return false;
    };
    let Some(left) = source.nodes().iter().position(|node| node.site() == binary.lhs()) else {
        return false;
    };
    evaluation.operations().iter().any(|operation| {
        operation.node() == 0
            && Rc::ptr_eq(operation.source(), source)
            && operation.normal_result_v1()
                == Some(DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier)
    }) && (evaluation.borrowed_dynamic_carrier_read_v1(left)
        || evaluation.class(left) == Some(Leaf::Value(Class::Dynamic))
            && evaluation.owned_result_nodes().contains(&left))
}

fn computed_carrier_matches_v1(
    evaluation: &CheckedExpressionEvaluationV1,
    loan: &ArgumentExpressionSourceLoanV1,
) -> bool {
    let source = evaluation.source();
    if !loan.requires_computed_carrier_v1()
        || evaluation.root_class() != Leaf::Value(Class::Dynamic)
        || !evaluation.owned_result_nodes().contains(&0)
        || !Rc::ptr_eq(source, loan.plan())
    {
        return false;
    }
    let Some(method) = loan.computed_carrier_root_v1() else {
        use crate::mir::dynamic_operator_contract::DynamicOperatorFamilyV1;
        return evaluation.operations().iter().any(|operation| {
            operation.node() == 0 && Rc::ptr_eq(operation.source(), source)
                && operation.single_envelope().is_some_and(|envelope| {
                    envelope.domain().family() == DynamicOperatorFamilyV1::Sub
                })
        });
    };
    source.owner() == method.owner()
        && source.nodes().first().is_some_and(|node|
            node.site() == method.site() && matches!(node.source(), ExpressionNodeSourceV1::MethodCall))
        && (evaluation.calls().iter().any(|call|
            call.site().site() == method.site()
                && call.dynamic_invocation_result_lifecycle_v1().is_some())
            || evaluation.cores().get(&0).is_some_and(|core|
                std::sync::Arc::ptr_eq(core.source().source(), method)
                    && core.is_array_dynamic_get_v1() && core.owns_result()))
}

fn static_argument_transport_v1(
    evaluation: &CheckedExpressionEvaluationV1,
    source: &ArgumentExpressionSourceLoanV1,
) -> Option<CheckedStaticArgumentTransportV1> {
    use CheckedStaticArgumentTransportV1 as Transport;
    match evaluation.root_class() {
        Leaf::Value(Class::I64) => Some(Transport::I64),
        Leaf::Value(Class::String) => Some(Transport::Text),
        Leaf::Value(Class::Dynamic) if source.has_text_destination_v1() => Some(Transport::Text),
        Leaf::Value(Class::Dynamic)
            if source.requires_computed_carrier_v1()
                || source.borrowed_carrier_v1().is_some_and(|original| {
                    evaluation.dynamic_local_carrier_read_v1(0)
                        && matches!(evaluation.references().get(&0),
                            Some(CheckedExpressionReferenceV1::DynamicInvocationResult(frame))
                                if Rc::ptr_eq(frame, original))
                }) =>
        {
            Some(Transport::Carrier)
        }
        _ => None,
    }
}

fn static_argument_result_class_v1(
    source: &ArgumentExpressionSourceLoanV1,
) -> Class {
    if source.requires_i64_v1() {
        Class::I64
    } else if source.borrowed_carrier_v1().is_some() || source.requires_computed_carrier_v1() {
        Class::Dynamic
    } else {
        Class::String
    }
}
