//! Checked body of one original expression, borrowed by its purpose wrapper.
//! Acquisitions are source templates; only the physical Normal edge owns a value.
use super::*;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::home_new_prefix::local_flow::PrefixLocalFlow;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1;
use crate::mir::resolved_semantics::{OwnedExprSiteV1, SourceExprSiteV1};
use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
use std::collections::BTreeSet;
use crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1 as ResultKind;

/// Templates for source-node acquisitions, not already acquired runtime owners.
/// Only the matching checked operation Normal may acquire an owned String.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CheckedExpressionEvaluationV1 {
    pub(super) source: Rc<ExpressionSourcePlanV1>,
    pub(super) prior_homes: Box<[LiveHomeV1]>,
    pub(super) ownership: ExpressionOwnershipV1,
    pub(super) order: Box<[usize]>,
    pub(super) classes: Box<[ExpressionLeafClassV1]>,
    pub(super) calls: Box<[LocalCallObservationV1]>,
    pub(super) cores: std::collections::BTreeMap<
        usize,
        crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    >,
    pub(super) references: std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
    pub(super) operations: Box<[Rc<CheckedExpressionOperationLoanV1>]>,
    pub(super) assignment_proof: Option<CheckedExpressionOperationProofV1>,
    pub(super) owned_results: Box<[usize]>,
    pub(in crate::mir::resolved_semantics) scalar_carrier_return: Option<crate::mir::callable_result_representation::NormalReturnValueV1>,
    pub(super) transferred_inputs: BTreeSet<usize>,
    /// Values a Boolean context consumes that are not Bool; each is read once
    /// as Bool (types.md 3).
    pub(super) truth_nodes: BTreeSet<usize>,
    /// The root is a Text literal written into a carrier of its own.
    pub(in crate::mir::resolved_semantics) literal_carrier: bool,
    /// The root is a Text literal a rebinding writes as a non-owning constant.
    pub(in crate::mir::resolved_semantics) text_constant: bool,
}
impl CheckedExpressionEvaluationV1 {
    /// A Bool is its own truth; an Integer is tested for being non-zero and a
    /// tagged value has its truth at run time (types.md 3).
    pub(super) fn boolean_context_truth_nodes_v1(&self) -> BTreeSet<usize> {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Value;
        (0..self.source.nodes().len())
            .filter(|node| self.source.boolean_context_node_v1(*node)
                && matches!(self.class(*node),
                    Some(ExpressionLeafClassV1::Value(Value::Dynamic | Value::I64))))
            .collect()
    }
    /// The retained source laws decide whether the evaluation can Fault.
    pub(crate) fn body_requires_fault_frame_v1(
        &self,
        mut checked_field: impl FnMut(&OwnedExprSiteV1) -> Option<bool>,
    ) -> bool {
        if self.assignment_envelope_v1().is_some() || self.materializes_dynamic_root_v1()
            || !self.calls.is_empty()
            || !self.owned_results.is_empty()
            || self
                .cores
                .values()
                .any(|core| core.source().target().frame_free_read_law_v1().is_none())
        {
            return true;
        }
        self.order.iter().any(|&index| {
            let node = &self.source.nodes()[index];
            let checked = if matches!(
                node.source(),
                ExpressionNodeSourceV1::Shape(
                    crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }
                )
            ) {
                checked_field(&OwnedExprSiteV1::new(
                    self.source.owner(),
                    node.site().clone(),
                ))
            } else {
                None
            };
            self.node_requires_fault_frame_v1(index, checked)
        })
    }

    /// One node's retained operation law, shared by frame and cleanup admission.
    pub(crate) fn node_requires_fault_frame_v1(
        &self,
        index: usize,
        checked_field: Option<bool>,
    ) -> bool {
        let Some(node) = self.source.nodes().get(index) else {
            return true;
        };
        if let Some(core) = self.cores.get(&index) {
            return core.source().target().frame_free_read_law_v1().is_none();
        }
        if matches!(node.source(), ExpressionNodeSourceV1::MethodCall) {
            return true;
        }
        if self.owned_results.contains(&index) {
            return true;
        }
        // Testing the truth of a tagged value asks the runtime.
        if self.truth_node_v1(index) && self.class(index) == Some(ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic)) {
            return true;
        }
        if let Some(loan) = self.operations.iter().find(|loan| loan.node() == index) {
            return loan.scalar_copy_v1().is_none()
                && loan.integer_operator_v1().is_none()
                && !matches!(self.comparison_plan_v1(index), Ok(Some(plan)) if !plan.requires_fault_frame());
        }
        matches!(
            node.source(),
            ExpressionNodeSourceV1::Shape(
                crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }
            )
        ) && checked_field != Some(false)
    }

    pub(crate) fn source(&self) -> &Rc<ExpressionSourcePlanV1> {
        &self.source
    }
    pub(crate) fn ownership_v1(&self) -> &ExpressionOwnershipV1 {
        &self.ownership
    }

    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }
    pub(crate) fn ordered_nodes(&self) -> &[usize] {
        &self.order
    }
    pub(crate) fn calls(&self) -> &[LocalCallObservationV1] {
        &self.calls
    }
    pub(crate) fn cores(
        &self,
    ) -> &std::collections::BTreeMap<
        usize,
        crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    > {
        &self.cores
    }
    pub(crate) fn materialized_dynamic_read_v1(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::DynamicEntryReadV1> {
        match self.references.get(&0)? {
            CheckedExpressionReferenceV1::DynamicEntry(read)
                if read.materializes_return_v1() => Some(read),
            _ => None,
        }
    }

    pub(crate) fn materializes_dynamic_root_v1(&self) -> bool {
        self.scalar_carrier_return.is_some() || self.materialized_dynamic_read_v1().is_some()
            || self.literal_carrier
    }

    pub(crate) fn is_literal_carrier_v1(&self) -> bool {
        self.literal_carrier
    }

    pub(crate) fn is_text_constant_v1(&self) -> bool {
        self.text_constant
    }

    /// The root literal is emitted as a recorded constant of its own.
    /// The one string constant this value is: a String literal, or a read whose
    /// only reaching definition is one. Lowering and its check both read this.
    pub(crate) fn constant_text_v1(&self) -> Option<&str> {
        use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
        match self.source().nodes().first()?.source() {
            Node::Literal(Literal::String(text)) => Some(text),
            Node::Reference(_) => match self.references().get(&0)? {
                crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::StaticText(read) => Some(read.utf8()),
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn records_root_literal_v1(&self) -> bool {
        self.literal_carrier || self.text_constant
    }

    /// The root ends up in a Dynamic carrier: its own result, or the one its
    /// destination acquires for a literal.
    pub(crate) fn holds_carrier_root_v1(&self) -> bool {
        match self.assignment_envelope_v1() {
            Some(envelope) => envelope.normal_result() == ResultKind::SelfContainedNonAliasingDynamicCarrier,
            None => self.literal_carrier || self.owned_results.contains(&0),
        }
    }

    /// A lone Text literal stays the constant a `local` of it would be.
    pub(in crate::mir::resolved_semantics) fn keep_text_constant_v1(&mut self) -> bool {
        self.text_constant = self.is_lone_text_literal_v1();
        self.text_constant
    }

    fn is_lone_text_literal_v1(&self) -> bool {
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
        use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
        // A literal root has no children.
        self.source.nodes().first().is_some_and(|root| match root.source() {
            Node::Literal(literal) => matches!(literal, Literal::String(_)),
            _ => false,
        })
    }

    /// A lone Text literal is written into a Dynamic carrier, so it can meet
    /// the carrier that another path keeps.
    pub(in crate::mir::resolved_semantics) fn carry_text_literal_v1(&mut self) -> bool {
        if !self.is_lone_text_literal_v1() {
            return false;
        }
        self.literal_carrier = true;
        true
    }

    pub(in crate::mir) fn scalar_carrier_return_v1(&self) -> Option<crate::mir::callable_result_representation::NormalReturnValueV1> {
        self.scalar_carrier_return
    }

    /// A Dynamic local may act as an opaque String carrier only when this
    /// exact read is backed by its live, checked invocation-result Home.
    /// This keeps arbitrary Dynamic values out of the String operation domain.
    pub(crate) fn dynamic_local_carrier_read_v1(&self, node: usize) -> bool {
        self.references.get(&node).is_some_and(CheckedExpressionReferenceV1::is_lexical_dynamic_carrier_v1)
            && self.borrowed_dynamic_carrier_read_v1(node)
    }

    pub(crate) fn borrowed_dynamic_carrier_read_v1(&self, node: usize) -> bool {
        let Some(reference) = self.references.get(&node) else {
            return false;
        };
        reference.matches_node(&self.source, node)
            && !self.owned_result_nodes().contains(&node)
            && reference.has_live_dynamic_carrier_v2(&self.prior_homes)
    }
    pub(crate) fn borrowed_carrier_operand_v1(
        &self,
        node: usize,
        operand: &crate::mir::instruction::StringInvokeOperand,
    ) -> crate::mir::instruction::StringInvokeOperand {
        use crate::mir::instruction::StringInvokeOperand as Operand;
        match operand {
            Operand::Dynamic(value) if self.dynamic_local_carrier_read_v1(node) => {
                Operand::DynamicCarrier(*value)
            }
            _ => operand.clone(),
        }
    }
    /// The two operands a checked Dynamic `+` borrows: a local carrier read is
    /// an opaque carrier, a formal stays a tagged pair.
    pub(crate) fn dynamic_add_operands_v1(
        &self,
        sites: [&SourceExprSiteV1; 2],
        left: crate::mir::instruction::StringInvokeOperand,
        right: crate::mir::instruction::StringInvokeOperand,
    ) -> [crate::mir::instruction::StringInvokeOperand; 2] {
        [(sites[0], left), (sites[1], right)].map(|(site, operand)| {
            match self.source.nodes().iter().position(|node| node.site() == site) {
                Some(node) => self.borrowed_carrier_operand_v1(node, &operand),
                None => operand,
            }
        })
    }
    pub(crate) fn owned_add_v1(
        &self, normal: ResultKind, sites: [&SourceExprSiteV1; 2],
        left: crate::mir::instruction::StringInvokeOperand, right: crate::mir::instruction::StringInvokeOperand,
    ) -> Result<crate::mir::instruction::InvokeOperation, String> {
        use crate::mir::instruction::{InvokeOperation, StringInvokeOperation};
        match normal {
            ResultKind::OwnedStringValue => Ok(InvokeOperation::String(StringInvokeOperation::Add {
                left, right: self.display_operand_v1(sites[1], right),
            })),
            ResultKind::SelfContainedNonAliasingDynamicCarrier => {
                let [left, right] = self.dynamic_add_operands_v1(sites, left, right);
                Ok(InvokeOperation::DynamicAdd { left, right })
            }
            _ => Err("[freeze:print-expression/operator-result]".into()),
        }
    }

    /// The operand a display consumes (`print`, the String Add right side): a
    /// Dynamic result is an opaque carrier and a Bool scalar stays a Bool.
    pub(crate) fn display_operand_v1(
        &self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
        operand: crate::mir::instruction::StringInvokeOperand,
    ) -> crate::mir::instruction::StringInvokeOperand {
        use crate::mir::instruction::StringInvokeOperand as Operand;
        let Some(node) = self
            .source
            .nodes()
            .iter()
            .position(|node| node.site() == site)
        else {
            return operand;
        };
        match operand {
            Operand::Dynamic(_) => self.borrowed_carrier_operand_v1(node, &operand),
            Operand::NormalInteger(value)
                if matches!(self.references.get(&node),
                Some(CheckedExpressionReferenceV1::Scalar(read)) if read.kind() == super::super::SourceScalarKind::Bool) =>
            {
                Operand::NormalBool(value)
            }
            // A Float literal or a Float Local, from the node's own class.
            Operand::NormalInteger(value)
                if self.class(node) == Some(ExpressionLeafClassV1::Value(
                    crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::F64)) =>
            {
                Operand::NormalFloat(value)
            }
            _ => operand,
        }
    }
    pub(crate) fn references(
        &self,
    ) -> &std::collections::BTreeMap<usize, CheckedExpressionReferenceV1> {
        &self.references
    }
    /// Install source-qualified Core receiver reads into the same reference
    /// map consumed by expression evaluation and original-use closure.
    pub(crate) fn retain_core_text_entry_reads_v1(&mut self) -> bool {
        let mut reads = std::collections::BTreeMap::new();
        for core in self.cores.values() {
            let Some(read) = core.text_entry_receiver_read() else {
                continue;
            };
            if !core.matches_plan(&self.source, core.node())
                || !Rc::ptr_eq(read.source_plan(), &self.source)
                || reads
                    .insert(read.node(), read.clone())
                    .is_some_and(|previous| previous != *read)
            {
                return false;
            }
        }
        for (node, read) in reads {
            match self.references.get(&node) {
                Some(CheckedExpressionReferenceV1::ArgumentEntry(previous))
                    if previous == &read => {}
                // Initializer qualification may already hold the stronger
                // finite-domain entry read for this exact source node. The
                // Core receiver contract is co-located in that proof's
                // requirement; retain one source reference, not two lanes
                // competing for the same evaluated read.
                Some(CheckedExpressionReferenceV1::FiniteEntry { read: finite, .. })
                    if finite.requirement() == &read => {}
                Some(_) => return false,
                None => {
                    self.references
                        .insert(node, CheckedExpressionReferenceV1::ArgumentEntry(read));
                }
            }
        }
        true
    }
    /// Every active value reference has exactly one retained original proof.
    /// Receiver identities and transferred ordinary-call inputs keep their own
    /// owners; neither becomes a reference permission in this evaluation.
    pub(crate) fn reference_coverage_is_exact(&self) -> bool {
        let expected: BTreeSet<_> = self
            .order
            .iter()
            .copied()
            .filter(|&node| {
                !self.transfers_node(node)
                    && !self.node_is_identity(node)
                    && matches!(
                        self.source.nodes()[node].source(),
                        ExpressionNodeSourceV1::Reference(_)
                    )
            })
            .collect();
        expected.len() == self.references.len()
            && self.references.iter().all(|(&node, proof)| {
                expected.contains(&node) && proof.matches_node(&self.source, node)
            })
    }
    pub(crate) fn operations(&self) -> &[Rc<CheckedExpressionOperationLoanV1>] {
        &self.operations
    }
    pub(crate) fn owned_result_nodes(&self) -> &[usize] {
        &self.owned_results
    }
    /// The class a consumer receives. `classes` keeps the source kind; the
    /// literal carrier is a transport request laid over it, not a new kind.
    pub(crate) fn class(&self, node: usize) -> Option<ExpressionLeafClassV1> {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        let source = self.classes.get(node).copied()?;
        Some(match node {
            0 if self.literal_carrier => ExpressionLeafClassV1::Value(Class::Dynamic),
            _ => source,
        })
    }
    pub(crate) fn assignment_scalar_v1(&self) -> Option<&Rc<ExpressionScalarOperationLoanV1>> {
        match &self.assignment_proof {
            Some(CheckedExpressionOperationProofV1::Scalar(scalar)) => Some(scalar),
            _ => None,
        }
    }
    pub(crate) fn assignment_envelope_v1(&self) -> Option<&'static VerifiedDynamicOperatorExecutionEnvelopeV1> {
        let Some(CheckedExpressionOperationProofV1::Dynamic(envelopes)) = &self.assignment_proof else { return None; };
        envelopes.first().copied()
    }
    pub(crate) fn root_class(&self) -> ExpressionLeafClassV1 {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        if let Some(envelope) = self.assignment_envelope_v1() {
            return ExpressionLeafClassV1::Value(match envelope.normal_result() {
                ResultKind::OwnedStringValue => Class::String,
                _ => Class::Dynamic,
            });
        }
        self.class(0).expect("a checked expression has a root node")
    }
    /// Borrow only the original eager inputs of one String comparison. The
    /// enclosing Bool tree still owns conditional reach; no AST is re-rooted.
    pub(crate) fn text_comparison_input_order_v1(&self, comparison: usize) -> Option<Vec<usize>> {
        self.comparison_input_order_v1(comparison, false)
    }
    /// Bool conditions may additionally compare one exact owned Dynamic call
    /// result with String. The Loop recipe keeps its narrower text-only lane.
    pub(crate) fn bool_condition_comparison_input_order_v1(
        &self,
        comparison: usize,
    ) -> Option<Vec<usize>> {
        self.comparison_input_order_v1(comparison, true)
    }
    /// Operation eligibility is independent of a purpose's input schedule.
    /// The complete expression and a conditional subtree lend the same source loan.
    /// The same eager-input scope serves Text comparison and synchronous
    /// field presence. Presence currently requires a passive exact Text leaf:
    /// computed key effects must not move ahead of receiver field evaluation.
    pub(crate) fn scalar_invoke_input_order_v1(&self, root: usize) -> Option<Vec<usize>> {
        if self.truth_node_v1(root) {
            return self.eager_subtree_order_v1(root, true);
        }
        if let Some(order) = self.bool_condition_comparison_input_order_v1(root) {
            return Some(order);
        }
        let core = self.cores.get(&root)?;
        if !core.matches_plan(&self.source, root)
            || core.field_map().is_none()
            || !core.source().target().checked_map_presence_law_v1()
        {
            return None;
        }
        let [argument] = core.source().source().arguments() else {
            return None;
        };
        let node = self
            .source
            .nodes()
            .iter()
            .position(|node| node.site() == argument.site())?;
        let original = &self.source.nodes()[node];
        if self.class(node) != Some(ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String))
            || self.transfers_node(node)
            || !matches!(original.children(), crate::mir::resolved_value_profile::expression_children::ExpressionChildrenV1::Known(children) if children.is_empty())
            || !matches!(original.source(), ExpressionNodeSourceV1::Reference(_)
                | ExpressionNodeSourceV1::Literal(super::super::ResolvedLiteralSourceV1::String(_))) { return None; }
        Some(vec![node])
    }
    /// A scalar consumer evaluates only the eager part of its original subtree.
    /// Call-owned inputs are handled by their own writer.
    pub(super) fn eager_subtree_order_v1(&self, root: usize, include_root: bool) -> Option<Vec<usize>> {
        use crate::mir::resolved_value_profile::expression_children::{
            ExpressionChildReachV1, ExpressionChildrenV1,
        };
        let prefix = self.source.nodes().get(root)?.site().node().segments();
        let mut inputs = Vec::new();
        for &node in &self.order {
            let original = &self.source.nodes()[node];
            if !original.site().node().segments().starts_with(prefix)
                || node == root && !include_root
                || self.transfers_node(node) && !self.is_core_path_receiver_v1(node)
                    && self.direct_array_receiver_v1(node).is_none()
            {
                continue;
            }
            let ExpressionChildrenV1::Known(children) = original.children() else { return None };
            if children.iter().any(|child| child.reach != ExpressionChildReachV1::Always) {
                return None;
            }
            inputs.push(node);
        }
        Some(inputs)
    }

    pub(crate) fn truth_node_v1(&self, node: usize) -> bool {
        self.truth_nodes.contains(&node)
    }
    pub(crate) fn transfers_node(&self, node: usize) -> bool {
        self.transferred_inputs.contains(&node)
    }
    pub(crate) fn owned_root_node_v1(&self) -> Option<usize> {
        let mut node = 0;
        while let Some(tail) = self.source.transparent_tail_node_v1(node) {
            node = tail;
        }
        self.owned_result_nodes().contains(&node).then_some(node)
    }
    /// Owned carrier and owned Text are distinct acquisitions. A proved Text
    /// payload still needs a snapshot before a Text destination can own it.
    pub(crate) fn text_snapshot_root_v1(&self) -> Option<usize> {
        let node = self.owned_root_node_v1()?;
        (self.class(node) == Some(ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String))
            && self.cores.get(&node).is_some_and(|core|
                core.is_array_dynamic_get_v1() && core.proves_text_result_v1())).then_some(node)
    }
    /// A typed destination can check an original live Dynamic borrow or carrier.
    pub(crate) fn has_checked_text_operand_v1(&self) -> bool {
        self.root_class() == ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic,
        ) && (self.owned_root_node_v1().is_some()
            || matches!(self.references().get(&0), Some(
                CheckedExpressionReferenceV1::DynamicEntry(_)
                    | CheckedExpressionReferenceV1::DynamicInvocationResult(_)
            )))
    }

    /// Stable Home for a checked Dynamic acquisition at the original root.
    pub(crate) fn owns_dynamic_root_v1(&self) -> bool {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;
        self.root_class() == ExpressionLeafClassV1::Value(ExpressionValueClassV1::Dynamic)
            && (self.cores.get(&0).is_some_and(|core|
                core.local_array_v1().is_some() && core.is_array_dynamic_get_v1())
                || self.operations().iter().any(|loan| loan.node() == 0 && loan.normal_result_v1()
                    == Some(crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier))
                || self.calls().iter().any(|call| {
                    call.site().owner() == self.source.owner()
                        && call.site().site() == self.source.nodes()[0].site()
                        && call.dynamic_invocation_result_lifecycle_v1().is_some()
                }))
    }
    pub(crate) fn owns_result_v1(&self) -> bool {
        self.assignment_envelope_v1().is_some() || self.owned_result_nodes().contains(&0)
    }
    pub(crate) fn owns_text_result_v1(&self) -> bool {
        self.assignment_envelope_v1().map_or_else(
            || self.owned_text_root_node_v1().is_some(),
            |envelope| envelope.normal_result() == ResultKind::OwnedStringValue,
        )
    }
    pub(crate) fn owned_text_root_node_v1(&self) -> Option<usize> {
        let node = self.owned_root_node_v1()?;
        (self.class(node) == Some(ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String))
            && self.text_snapshot_root_v1().is_none()).then_some(node)
    }
    pub(crate) fn direct_array_receiver_v1(
        &self,
        node: usize,
    ) -> Option<&crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1> {
        let site = self.source.nodes().get(node)?.site();
        let mut cores = self.cores.values().filter(|core| {
            core.matches_plan(&self.source, core.node())
                && core.field_array_access_v1().is_some_and(|array| {
                    array.receiver_alias_v1().is_none()
                        && array.receiver().site() == site
                        && array.matches_expression_receiver_v1(&self.source)
                })
        });
        let core = cores.next()?;
        cores.next().is_none().then_some(core)
    }
    pub(crate) fn node_is_identity(&self, node: usize) -> bool {
        self.classes.get(node) == Some(&ExpressionLeafClassV1::Identity)
    }
}

pub(super) fn owned_result_nodes(
    order: &[usize],
    add: &[usize],
    cores: &std::collections::BTreeMap<
        usize,
        crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    >,
    calls: &std::collections::BTreeMap<usize, LocalCallObservationV1>,
) -> Box<[usize]> {
    order.iter().copied().filter(|node| add.contains(node) || cores.get(node).is_some_and(|core| core.owns_result())
        || calls.get(node).is_some_and(|call| call.result() == super::super::LocalCallResultClassV1::Text
            && matches!(call.result_source(), Some(super::super::LocalCallResultSourceV1::Ordinary(loan)) if loan.result() == super::super::LocalCallResultClassV1::Text))
        || calls.get(node).is_some_and(|call| call.dynamic_invocation_result_lifecycle_v1().is_some())).collect()
}

pub(crate) use super::references::{CheckedExpressionReferenceV1, CheckedScalarReferenceV1, DirectLocalReadV1, ExpressionReadDemandV1};
pub(super) use super::references::seed_current_expression_references_with_loop_text_v1;

/// Shared original Text evaluation for terminal values and passive Map keys.
/// The purpose chooses the source root; this function grants no result/Home ABI.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn qualify_text_evaluation_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    purpose_site: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
    calls: &[crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1],
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
    field_text_source: Option<
        &crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
    >,
) -> Result<
    Result<
        std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>,
        &'static str,
    >,
    E,
> {
    let prepared = prepare_value_evaluation_v1(
        input,
        source,
        SelectedReadsV1::default(),
        purpose_site,
        locals,
        homes,
        calls,
        actuals,
        field_text_source,
        &std::collections::BTreeMap::new(),
        None,
        None,
        &mut |_| None,
    )?;
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
    let (evaluation, fields) = match take_value_classes_v1(prepared, &[Class::String]) {
        Ok(taken) => taken,
        Err(reason) => return Ok(Err(reason)),
    };
    Ok(if fields.is_empty() {
        Ok(evaluation)
    } else {
        Err("evaluation-requests-field-reads")
    })
}

#[path = "home_expression_value_preparation.rs"]
mod value_preparation;
pub(in crate::mir::resolved_semantics::home_new_prefix) use value_preparation::{
    prepare_value_evaluation_v1, take_value_classes_v1, SelectedReadsV1,
};

#[path = "home_expression_comparison_nodes.rs"]
mod comparison_nodes;

pub(crate) use comparison_nodes::{ComparisonExecutionKindV1, ComparisonExecutionPlanV1};

#[path = "home_expression_ownership.rs"]
mod ownership;
pub(crate) use ownership::{
    attach_expression_entry_facts_v1, expression_entry_facts_at_v1, ExpressionCallEntryFactsV1,
    AcquireBoxShareV1, CountedArrayMapReadV1, CountedMapSlotReadV1, ExpressionOwnershipStateV1, ExpressionOwnershipV1,
};
