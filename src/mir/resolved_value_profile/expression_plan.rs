//! One immutable original-source expression plan, shared by its qualified uses.
//! Nodes retain syntax and unresolved needs; this owner grants no execution.
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

#[path = "expression_field_path.rs"]
mod field_path;
pub(crate) use field_path::OriginalExpressionFieldPathV1;

use super::expression_children::{
    expression_children_v1, ExpressionChildIssueV1, ExpressionChildrenV1,
};
use super::expression_root::{statement_expression_root_v1, StatementExpressionRoleV1};
use super::expression_source::{expression_source_v1, ResolvedExpressionSourceV1};
use crate::mir::resolved_semantics::{
    BodyExpressionShapeV1, CallableSemanticSourceLedgerView, FunctionOwnerIdV1, OperationSiteV1, OwnedExprSiteV1, OwnerSourceReadsV1,
    ResolvedAssignmentFormV1, ResolvedAssignmentSourceV1, ResolvedBinaryExpressionSourceV1, ResolvedInitializerRelationV1,
    ResolvedLexicalRefV1, ResolvedLiteralSourceV1, ResolvedMethodCallReceiverSourceV1,
    SourceBindingSiteV1, SourceExprSiteV1, SourcePathSegmentV1, SourcePathV1, SourceStmtSiteV1,
    VerifiedResolvedBodyShapeInventoryV1, VerifiedResolvedMethodCallSourceV1,
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ExpressionPlanRootV1 {
    CallArgument {
        statement: SourceStmtSiteV1,
        call: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
        ordinal: u32,
    },
    /// One actual of the original New, never a fabricated Call/initializer.
    NewArgument {
        statement: SourceStmtSiteV1,
        construction: crate::mir::resolved_semantics::ResolvedNewExpressionSourceV1,
        ordinal: u32,
    },
    LocalInitializer {
        statement: SourceStmtSiteV1,
        initializer: ResolvedInitializerRelationV1,
    },
    Assignment {
        assignment: ResolvedAssignmentSourceV1,
    },
    /// The subscript of an index assignment's target (`values[i] = v`):
    /// evaluated before the assignment's value.
    IndexSubscript {
        assignment: ResolvedAssignmentSourceV1,
        subscript: SourceExprSiteV1,
    },
    /// One element of an Array literal, evaluated before it is appended.
    ArrayElement {
        statement: SourceStmtSiteV1,
        element: SourceExprSiteV1,
    },
    IfCondition {
        statement: SourceStmtSiteV1,
        condition: SourceExprSiteV1,
        bundle: crate::mir::resolved_semantics::ResolvedIfRegionBundleV1,
    },
    LoopCondition {
        statement: SourceStmtSiteV1,
        condition: SourceExprSiteV1,
        bundle: crate::mir::resolved_semantics::ResolvedLoopRegionBundleV1,
        frame: crate::mir::resolved_semantics::LoopExecutionFrameKeyV1,
    },
    Statement {
        statement: SourceStmtSiteV1,
        role: StatementExpressionRoleV1,
        value: SourceExprSiteV1,
    },
}

impl ExpressionPlanRootV1 {
    pub(crate) fn call_argument(
        &self,
    ) -> Option<(&Arc<VerifiedResolvedMethodCallSourceV1>, &u32)> {
        match self {
            Self::CallArgument { call, ordinal, .. } => Some((call, ordinal)),
            _ => None,
        }
    }

    pub(crate) fn call_argument_at(
        &self,
        ordinal: u32,
    ) -> Option<&Arc<VerifiedResolvedMethodCallSourceV1>> {
        let (call, position) = self.call_argument()?;
        (*position == ordinal).then_some(call)
    }

    pub(crate) fn expression_site(&self) -> Option<&SourceExprSiteV1> {
        match self {
            Self::CallArgument { call, .. } => Some(call.site()),
            Self::NewArgument { construction, .. } => Some(construction.site()),
            Self::LocalInitializer { initializer, .. } => initializer.initializer_site(),
            Self::Assignment { assignment } => Some(assignment.rhs_site()),
            Self::IndexSubscript { subscript, .. } => Some(subscript),
            Self::ArrayElement { element, .. } => Some(element),
            Self::IfCondition { condition, .. } | Self::LoopCondition { condition, .. } => Some(condition),
            Self::Statement { value, .. } => Some(value),
        }
    }
    pub(crate) fn statement(&self) -> &SourceStmtSiteV1 {
        match self {
            Self::CallArgument { statement, .. } | Self::NewArgument { statement, .. } | Self::LocalInitializer { statement, .. } | Self::Statement { statement, .. }
            | Self::IfCondition { statement, .. } | Self::LoopCondition { statement, .. } | Self::ArrayElement { statement, .. } => {
                statement
            }
            Self::Assignment { assignment } | Self::IndexSubscript { assignment, .. } => assignment.statement_site(),
        }
    }
    pub(crate) fn initializer(&self) -> Option<&ResolvedInitializerRelationV1> {
        match self {
            Self::LocalInitializer { initializer, .. } => Some(initializer),
            Self::CallArgument { .. } | Self::NewArgument { .. } | Self::Statement { .. } | Self::Assignment { .. }
            | Self::IndexSubscript { .. } | Self::IfCondition { .. } | Self::LoopCondition { .. } | Self::ArrayElement { .. } => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ExpressionNodeSourceV1 {
    Binary(ResolvedBinaryExpressionSourceV1),
    Literal(ResolvedLiteralSourceV1),
    Reference(ResolvedLexicalRefV1),
    Unary(crate::mir::resolved_semantics::ResolvedUnaryExpressionSourceV1),
    Conditional,
    /// Exact original sites remain requests to the existing call/input issuer.
    MethodCall,
    ReceiverQualification {
        call: SourceExprSiteV1,
        receiver: ResolvedMethodCallReceiverSourceV1,
    },
    /// Field/receiver/opaque structure is not a value-class proof.
    Shape(BodyExpressionShapeV1),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ExpressionSourceNodeV1 {
    site: SourceExprSiteV1,
    source: ExpressionNodeSourceV1,
    children: ExpressionChildrenV1,
}
impl ExpressionSourceNodeV1 {
    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }
    pub(crate) fn source(&self) -> &ExpressionNodeSourceV1 {
        &self.source
    }
    pub(crate) fn children(&self) -> &ExpressionChildrenV1 {
        &self.children
    }
    pub(crate) fn binary(&self) -> Option<&ResolvedBinaryExpressionSourceV1> {
        match &self.source {
            ExpressionNodeSourceV1::Binary(row) => Some(row),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ExpressionSourcePlanV1 {
    owner: FunctionOwnerIdV1,
    root: ExpressionPlanRootV1,
    nodes: Box<[ExpressionSourceNodeV1]>,
    assignment_read: Option<usize>,
}
impl ExpressionSourcePlanV1 {
    pub(crate) fn expression_operation_site_v1(&self, node: usize) -> OperationSiteV1 {
        OperationSiteV1::Expression(OwnedExprSiteV1::new(self.owner(), self.nodes[node].site().clone()))
    }

    pub(crate) fn operation_expression_node_v1(&self, site: &OperationSiteV1) -> Option<usize> {
        let OperationSiteV1::Expression(site) = site else { return None; };
        if site.owner() != self.owner() { return None; }
        self.nodes.iter().position(|node| node.site() == site.site())
    }

    pub(crate) fn result_operation_site_v1(&self) -> OperationSiteV1 {
        if self.assignment_operation().is_some() {
            OperationSiteV1::Assignment(self.owner(), self.root().statement().clone())
        } else {
            self.expression_operation_site_v1(self.value_node_v1(0))
        }
    }

    pub(crate) fn assignment_operation(&self) -> Option<(crate::mir::BinaryOp, usize)> {
        let ExpressionPlanRootV1::Assignment { assignment } = &self.root else { return None };
        use crate::mir::{BinaryOp, resolved_semantics::ResolvedBinaryOperatorV1 as Op};
        let operator = match assignment.form() {
            ResolvedAssignmentFormV1::Compound(Op::Add) => BinaryOp::Add,
            ResolvedAssignmentFormV1::Compound(Op::Multiply) => BinaryOp::Mul,
            ResolvedAssignmentFormV1::Compound(Op::Subtract) => BinaryOp::Sub,
            ResolvedAssignmentFormV1::Compound(Op::Divide) => BinaryOp::Div,
            _ => return None,
        };
        Some((operator, self.assignment_read?))
    }
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }
    pub(crate) fn root(&self) -> &ExpressionPlanRootV1 {
        &self.root
    }
    pub(crate) fn contains_copy_v1(&self) -> bool { (0..self.nodes.len()).any(|index| self.copy_operand_node_v1(index).is_some()) }

    pub(crate) fn copy_operand_node_v1(&self, index: usize) -> Option<usize> {
        let ExpressionNodeSourceV1::Unary(unary) = self.nodes.get(index)?.source() else { return None; };
        if !unary.is_explicit_copy_v1() { return None; }
        self.nodes.iter().position(|node| node.site() == unary.operand())
    }

    pub(crate) fn unary_operand_node_v1(&self, index: usize) -> Option<(crate::mir::UnaryOp, usize)> {
        use crate::mir::{resolved_semantics::ResolvedUnaryOperatorV1, UnaryOp};
        let ExpressionNodeSourceV1::Unary(unary) = self.nodes.get(index)?.source() else { return None; };
        let op = match unary.operator() {
            ResolvedUnaryOperatorV1::Not => UnaryOp::Not,
            ResolvedUnaryOperatorV1::Minus => UnaryOp::Neg,
            _ => return None,
        };
        let operand = self.nodes.iter().position(|node| node.site() == unary.operand())?;
        Some((op, operand))
    }

    pub(crate) fn not_operand_node_v1(&self, index: usize) -> Option<usize> {
        let (op, operand) = self.unary_operand_node_v1(index)?;
        (op == crate::mir::UnaryOp::Not).then_some(operand)
    }

    /// A Boolean context: the root of a condition, and wherever they are
    /// placed an operand of `and`/`or` or of `not`. types.md gives each Dynamic value a truth there.
    pub(crate) fn boolean_context_node_v1(&self, index: usize) -> bool {
        use crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::{And, Or};
        let Some(site) = self.nodes.get(index).map(|node| node.site()) else { return false; };
        index == 0 && matches!(self.root,
            ExpressionPlanRootV1::IfCondition { .. } | ExpressionPlanRootV1::LoopCondition { .. })
            || self.nodes.iter().filter_map(|node| node.binary()).any(|binary|
                matches!(binary.operator(), And | Or) && (binary.lhs() == site || binary.rhs() == site))
            || (0..self.nodes.len()).any(|node| self.not_operand_node_v1(node) == Some(index))
    }

    pub(crate) fn nodes(&self) -> &[ExpressionSourceNodeV1] {
        &self.nodes
    }
    /// Every node's children are known and always evaluated (no conditional reach).
    pub(crate) fn children_always_known_v1(&self) -> bool {
        self.conditional_child_reach_v1() == Some(false)
    }

    /// The sealed tree has complete child relations and at least one conditional edge.
    pub(crate) fn has_conditional_children_v1(&self) -> bool {
        self.conditional_child_reach_v1() == Some(true)
    }

    fn conditional_child_reach_v1(&self) -> Option<bool> {
        use super::expression_children::ExpressionChildReachV1;
        self.nodes.iter().try_fold(false, |conditional, node| {
            let ExpressionChildrenV1::Known(children) = node.children() else {
                return None;
            };
            Some(conditional || children.iter().any(|child| {
                child.reach != ExpressionChildReachV1::Always
            }))
        })
    }
    /// Prior Homes belong to this source's owner and bind each binding once.
    pub(crate) fn admits_prior_homes_v1(&self, homes: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1]) -> bool {
        let mut unique = BTreeSet::new();
        homes.iter().all(|home| home.owner() == self.owner && unique.insert(home.binding()))
    }
    /// A Call sits below an operation node (Binary), so a direct-argument
    /// walk from the root Call cannot reach it.
    pub(crate) fn has_call_below_operation_v1(&self) -> bool {
        self.nodes.iter().filter(|node| node.binary().is_some()).any(|operation| {
            self.nodes.iter().any(|call| matches!(call.source(), ExpressionNodeSourceV1::MethodCall)
                && call.site().node().segments().starts_with(operation.site().node().segments()))
        })
    }
    /// Exact original containment, including inputs delegated to another Call.
    /// This locates a source container; it grants no execution or packet loan.
    pub(crate) fn contains_call_site_v1(&self, site: &crate::mir::resolved_semantics::OwnedExprSiteV1) -> bool {
        site.owner() == self.owner && self.nodes.iter().any(|node|
            node.site() == site.site() && matches!(node.source(),
                ExpressionNodeSourceV1::MethodCall))
    }
    /// Structural identity only: an empty-prelude BlockExpr lends its exact
    /// unique always-evaluated tail, without adding an operation or owner.
    pub(crate) fn transparent_tail_node_v1(&self, index: usize) -> Option<usize> {
        let node = self.nodes.get(index)?;
        if !matches!(node.source(), ExpressionNodeSourceV1::Shape(
            crate::mir::resolved_semantics::BodyExpressionShapeV1::BlockExpr { .. })) { return None; }
        let crate::mir::resolved_value_profile::expression_children::ExpressionChildrenV1::Known(children) = node.children() else { return None };
        let [child] = children.as_slice() else { return None };
        if child.role != crate::mir::resolved_semantics::SourcePathSegmentV1::BlockExprTail
            || child.reach != crate::mir::resolved_value_profile::expression_children::ExpressionChildReachV1::Always { return None; }
        self.nodes.iter().position(|node| node.site() == &child.site)
    }

    /// Follow transparent source nodes to the node that actually produces the value.
    pub(crate) fn value_node_v1(&self, mut index: usize) -> usize {
        while let Some(tail) = self.transparent_tail_node_v1(index) {
            index = tail;
        }
        index
    }
    pub(crate) fn compares_with_proven_text_v1(
        &self,
        operand: usize,
        mut exact_text_read: impl FnMut(&SourceExprSiteV1) -> bool,
    ) -> bool {
        let Some(operand) = self.nodes.get(operand) else {
            return false;
        };
        self.nodes_outside_calls()
            .filter_map(|(_, node)| node.binary())
            .filter(|binary| binary.operator().compare_op().is_some())
            .filter_map(|binary| {
                if binary.lhs() == operand.site() {
                    Some(binary.rhs())
                } else if binary.rhs() == operand.site() {
                    Some(binary.lhs())
                } else {
                    None
                }
            })
            .any(|other| {
                exact_text_read(other) || self.nodes.iter().any(|node| {
                    node.site() == other && matches!(node.source(),
                        ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::String(_)))
                })
            })
    }

    /// Locate a value whose own parent operation admits the tagged String-add
    /// input. The source solver still qualifies all operand classes together.
    pub(crate) fn string_add_rhs_v1(&self, read: &SourceExprSiteV1) -> Option<&SourceExprSiteV1> {
        self.nodes_outside_calls()
            .filter_map(|(_, node)| node.binary())
            .find(|binary| binary.operator().text_left_returns_text() && binary.rhs() == read)
            .map(|binary| binary.lhs())
    }

    /// Parent-expression source demand only. Call inputs need their own source
    /// consumer; their literal/read descendants do not select the outer value.
    /// This structural query grants no transfer or execution permission.
    pub(crate) fn nodes_outside_calls(&self) -> impl Iterator<Item = (usize, &ExpressionSourceNodeV1)> {
        self.nodes.iter().enumerate().filter(|(_, leaf)| !self.nodes.iter().any(|node|
            matches!(node.source(), ExpressionNodeSourceV1::MethodCall)
                && leaf.site().node().segments().starts_with(node.site().node().segments())))
    }
    /// Children precede their parent in declared LHS/RHS/argument order.
    /// This is structural order only: conditional child reach remains on the
    /// SAME plan and must never be promoted into eager execution permission.
    pub(crate) fn ordered_postorder_v1(&self) -> Result<Vec<usize>, ExpressionChildIssueV1> {
        let mut rhs = self.ordered_subtree_v1(0, false)?;
        if let Some(read) = self.assignment_read {
            if rhs.contains(&read) { return Err(ExpressionChildIssueV1::ChildIdentity); }
            rhs.insert(0, read);
        }
        Ok(rhs)
    }

    /// Enumerate a selected source site's eager children in evaluation order.
    /// The caller still owns the control path on which the site was reached.
    pub(crate) fn ordered_eager_subtree_v1(&self, site: &SourceExprSiteV1)
        -> Result<Vec<usize>, ExpressionChildIssueV1>
    {
        let root = self.nodes.iter().position(|node| node.site() == site)
            .ok_or(ExpressionChildIssueV1::MissingSource)?;
        self.ordered_subtree_v1(root, true)
    }

    fn ordered_subtree_v1(&self, root: usize, eager: bool)
        -> Result<Vec<usize>, ExpressionChildIssueV1>
    {
        use super::expression_children::ExpressionChildReachV1;
        use ExpressionChildIssueV1 as Issue;
        if self.nodes.is_empty() { return Err(Issue::MissingSource); }
        let indices: std::collections::BTreeMap<_, _> = self.nodes.iter().enumerate()
            .map(|(index, node)| (node.site().clone(), index)).collect();
        if indices.len() != self.nodes.len() { return Err(Issue::ChildIdentity); }
        let mut pending = vec![(root, false)];
        let mut seen = BTreeSet::new();
        let mut ordered = Vec::with_capacity(self.nodes.len());
        while let Some((index, finishing)) = pending.pop() {
            if finishing { ordered.push(index); continue; }
            if !seen.insert(index) { return Err(Issue::ChildIdentity); }
            let ExpressionChildrenV1::Known(children) = self.nodes[index].children()
                else { return Err(Issue::MissingSource); };
            pending.push((index, true));
            for child in children.iter().rev() {
                if eager && child.reach != ExpressionChildReachV1::Always {
                    return Err(Issue::ChildIdentity);
                }
                pending.push((*indices.get(&child.site).ok_or(Issue::ChildIdentity)?, false));
            }
        }
        if !eager && ordered.len() + usize::from(self.assignment_read.is_some()) != self.nodes.len() {
            return Err(Issue::ChildIdentity);
        }
        Ok(ordered)
    }

    /// Exact root-to-leaf original field nodes. This is source structure only:
    /// each edge still needs its own class, declaration and live-root proof.
    pub(crate) fn field_path_v1(
        &self, site: &SourceExprSiteV1,
    ) -> Option<(crate::mir::resolved_semantics::BindingRefV1, Vec<usize>)> {
        let mut current = site;
        let mut fields = Vec::new();
        loop {
            let (index, node) = self.nodes.iter().enumerate()
                .find(|(_, node)| node.site() == current)?;
            match node.source() {
                ExpressionNodeSourceV1::Shape(BodyExpressionShapeV1::FieldAccess { object, .. }) => {
                    let expected = SourcePathV1::from_node(current.node())
                        .child(SourcePathSegmentV1::Receiver).expr();
                    let ExpressionChildrenV1::Known(children) = node.children() else { return None; };
                    if object != &expected || children.len() != 1
                        || children[0].role != SourcePathSegmentV1::Receiver
                        || children[0].site != *object || fields.contains(&index)
                    { return None; }
                    fields.push(index);
                    current = object;
                }
                ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding))
                | ExpressionNodeSourceV1::Shape(BodyExpressionShapeV1::Me {
                    receiver: crate::mir::resolved_semantics::BodyMeReceiverV1::Lexical(binding), ..
                }) if binding.owner() == self.owner && !fields.is_empty() => {
                    fields.reverse();
                    return Some((*binding, fields));
                }
                _ => return None,
            }
        }
    }

    /// The existing direct-read adapter retains its one-edge restriction.
    /// A nested path never gains direct receiver/Home permission here.
    pub(crate) fn field_read_node_v1(
        &self, site: &SourceExprSiteV1, receiver_site: &SourceExprSiteV1,
        receiver: crate::mir::resolved_semantics::BindingRefV1, name: &str,
    ) -> Option<usize> {
        let (root, fields) = self.field_path_v1(site)?;
        let [index] = fields.as_slice() else { return None; };
        let ExpressionNodeSourceV1::Shape(BodyExpressionShapeV1::FieldAccess { object, field, .. }) =
            self.nodes[*index].source() else { return None; };
        (root == receiver && object == receiver_site && field.as_ref() == name).then_some(*index)
    }
    pub(crate) fn has_opaque_obligations(&self) -> bool {
        self.nodes
            .iter()
            .any(|node| matches!(node.children, ExpressionChildrenV1::Opaque | ExpressionChildrenV1::Block { .. }))
    }
}

/// Borrow only the original initializer relation; no statement shape is needed
/// for the existing shape-independent scalar Local cohort.
pub(crate) fn local_expression_source_plan_v1(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: Option<&VerifiedResolvedBodyShapeInventoryV1>,
    initializer: &ResolvedInitializerRelationV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let SourceBindingSiteV1::Local { statement, .. } = initializer.declaration_site() else {
        return Err(Issue::ChildIdentity);
    };
    if initializer.binding().owner() != ledger.owner()
        || ledger.initializer(initializer.declaration_site()) != Some(initializer)
        || !ledger.source_site_inventory().contains_statement(statement)
    {
        return Err(Issue::ChildIdentity);
    }
    let site = initializer.initializer_site().ok_or(Issue::MissingSource)?;
    build_plan(
        ledger,
        shape,
        ExpressionPlanRootV1::LocalInitializer {
            statement: statement.clone(),
            initializer: initializer.clone(),
        },
        site,
    )
}

/// An assignment retains its original target, RHS and Plain/Compound form.
/// The RHS plan is not the stored-value proof of a compound assignment.
/// Assignment rows have no statement-to-Value relation; validate their actual
/// sealed row and both canonical expression sites instead of inventing one.
pub(crate) fn assignment_expression_source_plan_v1(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    assignment: &ResolvedAssignmentSourceV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    if shape.owner() != ledger.owner() {
        return Err(Issue::ForeignOwner);
    }
    let inventory = ledger.source_site_inventory();
    let mut rows = shape
        .assignment_sources()
        .iter()
        .filter(|row| row.statement_site() == assignment.statement_site());
    let path = SourcePathV1::from_node(assignment.statement_site().node());
    if rows.next() != Some(assignment)
        || rows.next().is_some()
        || !inventory.contains_statement(assignment.statement_site())
        || assignment.target_site() != &path.child(SourcePathSegmentV1::Target).expr()
        || assignment.rhs_site() != &path.child(SourcePathSegmentV1::Value).expr()
        || !inventory.contains_expression(assignment.target_site())
        || !inventory.contains_expression(assignment.rhs_site())
        || ledger.assignment_target(assignment.target_site()).is_none()
    {
        return Err(Issue::ChildIdentity);
    }
    build_plan(
        ledger,
        Some(shape),
        ExpressionPlanRootV1::Assignment {
            assignment: assignment.clone(),
        },
        assignment.rhs_site(),
    )
}

pub(crate) fn rebind_expression_source_plan_v1(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    assignment: &ResolvedAssignmentSourceV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::BindingRebind;
    use ExpressionChildIssueV1 as Issue;
    let mut plan = assignment_expression_source_plan_v1(ledger, shape, assignment)?;
    if assignment.form() == ResolvedAssignmentFormV1::Plain { return Ok(plan); }
    let site = assignment.target_site();
    let Some(BindingRebind(binding)) = ledger.assignment_target(site) else { return Err(Issue::ChildIdentity) };
    let Some(reference @ ResolvedLexicalRefV1::Local(read)) = ledger.variable_ref(site) else { return Err(Issue::ChildIdentity) };
    if read != *binding { return Err(Issue::ChildIdentity); }
    let plan_mut = Rc::get_mut(&mut plan).ok_or(Issue::ChildIdentity)?;
    let mut nodes = std::mem::take(&mut plan_mut.nodes).into_vec();
    plan_mut.assignment_read = Some(nodes.len());
    nodes.push(ExpressionSourceNodeV1 {
        site: site.clone(), source: ExpressionNodeSourceV1::Reference(reference),
        children: expression_children_v1(ledger, Some(shape), site)?,
    });
    plan_mut.nodes = nodes.into_boxed_slice();
    plan.assignment_operation().ok_or(Issue::MissingSource)?;
    Ok(plan)
}

/// The original subscript on a resolved IndexWrite target.
pub(crate) fn index_write_subscript_expression_source_plan_v1(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    assignment: &ResolvedAssignmentSourceV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    if shape.owner() != ledger.owner() {
        return Err(Issue::ForeignOwner);
    }
    let subscript = SourcePathV1::from_node(assignment.target_site().node())
        .child(SourcePathSegmentV1::Argument(0)).expr();
    if !shape.assignment_sources().iter().any(|row| row == assignment)
        || !matches!(ledger.assignment_target(assignment.target_site()),
            Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::IndexWrite { .. }))
        || !ledger.source_site_inventory().contains_expression(&subscript)
    {
        return Err(Issue::ChildIdentity);
    }
    build_plan(
        ledger,
        Some(shape),
        ExpressionPlanRootV1::IndexSubscript { assignment: assignment.clone(), subscript: subscript.clone() },
        &subscript,
    )
}

/// One element of the Array literal at `literal`, in source order.
pub(crate) fn array_element_expression_source_plan_v1(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    literal: &SourceExprSiteV1,
    element: &SourceExprSiteV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    if shape.owner() != ledger.owner() {
        return Err(Issue::ForeignOwner);
    }
    let statement = ledger.source_site_inventory().containing_statement(element)
        .filter(|_| ledger.array_literal_source(literal).is_some_and(|elements| elements.contains(element)))
        .ok_or(Issue::ChildIdentity)?
        .clone();
    build_plan(ledger, Some(shape), ExpressionPlanRootV1::ArrayElement { statement, element: element.clone() }, element)
}

pub(crate) fn statement_expression_source_plan_v1(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    statement: &SourceStmtSiteV1,
) -> Result<Option<Rc<ExpressionSourcePlanV1>>, ExpressionChildIssueV1> {
    let Some(root) = statement_expression_root_v1(ledger, shape, statement)? else {
        return Ok(None);
    };
    build_plan(
        ledger,
        Some(shape),
        ExpressionPlanRootV1::Statement {
            statement: statement.clone(),
            role: root.role,
            value: root.value.clone(),
        },
        root.value,
    )
    .map(Some)
}

/// The resolver's exact If bundle owns this root; the shared builder retains
/// every original child and conditional reach without granting execution.
pub(crate) fn condition_expression_source_plan_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let bundle = *input.core().if_region_bundle(statement).map_err(|_| Issue::MissingSource)?;
    let condition = SourcePathV1::from_node(statement.node())
        .child(SourcePathSegmentV1::IfCondition).expr();
    let exact = input.core().with_if_region_for_condition(&condition, |row|
        row.site() == statement && row.bundle() == bundle).map_err(|_| Issue::MissingSource)?;
    if !exact { return Err(Issue::ForeignOwner); }
    build_condition_source_plan_v1(input, statement, condition.clone(), SourcePathSegmentV1::IfCondition,
        ExpressionPlanRootV1::IfCondition { statement: statement.clone(), condition, bundle })
}

/// Original Loop condition purpose. Membership owns its frame and region;
/// keeping source children never grants Header, Home or execution permission.
pub(crate) fn loop_condition_expression_source_plan_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let bundle = *input.core().loop_region_bundle(statement).map_err(|_| Issue::MissingSource)?;
    let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| Issue::ForeignOwner)?;
    let membership = ledger.resolved_loop_source(statement).map_err(|_| Issue::MissingSource)?;
    if !membership.source().matches_identity(input.core().function_origin(), input.core().source_kind(), statement)
        || membership.scope_region() != bundle.loop_pair() {
        return Err(Issue::ForeignOwner);
    }
    let condition = SourcePathV1::from_node(statement.node()).child(SourcePathSegmentV1::LoopCondition).expr();
    let frame = membership.frame().clone();
    build_condition_source_plan_v1(input, statement, condition.clone(), SourcePathSegmentV1::LoopCondition,
        ExpressionPlanRootV1::LoopCondition { statement: statement.clone(), condition, bundle, frame })
}

/// One source inventory and exact child-relation check for both condition kinds.
fn build_condition_source_plan_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1, condition: SourceExprSiteV1, role: SourcePathSegmentV1,
    root: ExpressionPlanRootV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let shape = input.body_shape().ok_or(Issue::MissingSource)?;
    let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| Issue::ForeignOwner)?;
    if shape.owner() != input.owner() || ledger.owner() != input.owner() {
        return Err(Issue::ForeignOwner);
    }
    let inventory = ledger.source_site_inventory();
    if !inventory.contains_statement(statement) || !inventory.contains_expression(&condition) {
        return Err(Issue::MissingSource);
    }
    let mut relations = shape.relations().iter().filter(|row|
        row.parent() == statement.node() && row.role() == &role);
    if relations.next().is_none_or(|row| row.child() != &condition) || relations.next().is_some() {
        return Err(Issue::ChildIdentity);
    }
    build_plan(&ledger, Some(shape), root, &condition)
}

/// Source purpose for one exact original actual. The nearest registered
/// statement is topology, never a claim that its Prefix is covered.
pub(crate) fn call_argument_expression_source_plan_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    call: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    ordinal: u32,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| Issue::ForeignOwner)?;
    owner_call_argument_expression_source_plan_v1(&ledger, input.body_shape(), call, ordinal)
}

pub(crate) fn owner_call_argument_expression_source_plan_v1(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: Option<&VerifiedResolvedBodyShapeInventoryV1>,
    call: &Arc<VerifiedResolvedMethodCallSourceV1>,
    ordinal: u32,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let inventory = ledger.source_site_inventory();
    if call.owner() != ledger.owner()
        || !ledger.method_call_source_v1(call.site()).is_some_and(|original| Arc::ptr_eq(original, call))
        || !inventory.contains_expression(call.site())
    { return Err(Issue::ChildIdentity); }
    let argument = call.arguments().get(ordinal as usize).filter(|argument| argument.ordinal() == ordinal)
        .ok_or(Issue::ChildIdentity)?;
    if !argument.site().is_argument_of(call.site(), ordinal) || !inventory.contains_expression(argument.site()) {
        return Err(Issue::ChildIdentity);
    }
    let statement = inventory.containing_statement(call.site()).ok_or(Issue::MissingSource)?;
    build_plan(ledger, shape, ExpressionPlanRootV1::CallArgument {
        statement: statement.clone(), call: std::sync::Arc::clone(call), ordinal,
    }, argument.site())
}

/// Borrow the exact original New and ordinal. All siblings and overrides stay
/// on the root for later source replay; this grants no argument execution.
pub(crate) fn new_argument_expression_source_plan_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    new_site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ordinal: u32,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| Issue::ForeignOwner)?;
    let inventory = ledger.source_site_inventory();
    if input.owner() != new_site.owner() || ledger.owner() != input.owner()
        || !inventory.contains_expression(new_site.site()) { return Err(Issue::ChildIdentity); }
    let construction = input.core().expression_source().construction(new_site.site()).ok_or(Issue::MissingSource)?;
    let argument = construction.arguments().get(ordinal as usize).ok_or(Issue::ChildIdentity)?;
    if construction.site() != new_site.site() || !argument.is_argument_of(new_site.site(), ordinal)
        || !inventory.contains_expression(argument) { return Err(Issue::ChildIdentity); }
    let statement = inventory.containing_statement(new_site.site()).ok_or(Issue::MissingSource)?;
    build_plan(&ledger, input.body_shape(), ExpressionPlanRootV1::NewArgument {
        statement: statement.clone(), construction: construction.clone(), ordinal,
    }, argument)
}

fn build_plan(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: Option<&VerifiedResolvedBodyShapeInventoryV1>,
    root: ExpressionPlanRootV1,
    site: &SourceExprSiteV1,
) -> Result<Rc<ExpressionSourcePlanV1>, ExpressionChildIssueV1> {
    use ExpressionChildIssueV1 as Issue;
    let mut pending = vec![site.clone()];
    let mut seen = BTreeSet::new();
    let mut nodes = Vec::new();
    while let Some(site) = pending.pop() {
        if !seen.insert(site.clone()) {
            return Err(Issue::ChildIdentity);
        }
        // The sealed signed immediate has the same constant representation
        // as integer literals. There is no runtime operand to evaluate.
        if let Some(value) = ledger.negative_integer_immediate(&site) {
            nodes.push(ExpressionSourceNodeV1 {
                site,
                source: ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Integer(value)),
                children: ExpressionChildrenV1::Known(Vec::new()),
            });
            continue;
        }
        if let Some(bits) = ledger.negative_float_immediate(&site) {
            nodes.push(ExpressionSourceNodeV1 {
                site,
                source: ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Float(bits)),
                children: ExpressionChildrenV1::Known(Vec::new()),
            });
            continue;
        }
        let children = expression_children_v1(ledger, shape, &site)?;
        let source = match expression_source_v1(ledger, shape, &site).ok_or(Issue::MissingSource)? {
            ResolvedExpressionSourceV1::Binary(row) => ExpressionNodeSourceV1::Binary(row.clone()),
            ResolvedExpressionSourceV1::Literal(row) => {
                ExpressionNodeSourceV1::Literal(row.clone())
            }
            ResolvedExpressionSourceV1::Reference(row) => ExpressionNodeSourceV1::Reference(row),
            ResolvedExpressionSourceV1::Unary(row) => ExpressionNodeSourceV1::Unary(row.clone()),
            ResolvedExpressionSourceV1::Conditional(_) => ExpressionNodeSourceV1::Conditional,
            ResolvedExpressionSourceV1::MethodCall(_) => ExpressionNodeSourceV1::MethodCall,
            ResolvedExpressionSourceV1::ReceiverQualification(row) => {
                ExpressionNodeSourceV1::ReceiverQualification {
                    call: row.site().clone(),
                    receiver: row.receiver(),
                }
            }
            ResolvedExpressionSourceV1::Shape(row) => ExpressionNodeSourceV1::Shape(row.clone()),
        };
        if let ExpressionChildrenV1::Known(children) = &children {
            // Preorder retains original child order; branch reach remains on
            // each parent relation and is not flattened into unconditional use.
            pending.extend(children.iter().rev().map(|child| child.site.clone()));
        }
        // A block with statements keeps a separate body and tail. Descend
        // through its ordinary body before evaluating the tail.
        nodes.push(ExpressionSourceNodeV1 {
            site,
            source,
            children,
        });
    }
    Ok(Rc::new(ExpressionSourcePlanV1 {
        owner: ledger.owner(),
        root,
        nodes: nodes.into_boxed_slice(),
        assignment_read: None,
    }))
}
