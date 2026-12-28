//! Source-class projection of ONE retained original plan. Every structural
//! child remains an obligation; a known parent class cannot erase an unknown
//! argument, receiver or opaque prelude. This is not an execution proof.
use super::expression_children::{binary_children_v1, ExpressionChildrenV1};
use super::expression_class::{
    binary_expression_class_v1, ExpressionClassIssueV1, ExpressionValueClassV1,
};
use super::expression_plan::{ExpressionNodeSourceV1, ExpressionSourcePlanV1};
use crate::mir::resolved_semantics::ResolvedLiteralSourceV1;
use std::collections::BTreeMap;

/// Pure finite source classes. This carries no read, ABI or execution right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExpressionClassSetV1(u8);
impl ExpressionClassSetV1 {
    fn bit(class: ExpressionValueClassV1) -> u8 {
        use ExpressionValueClassV1::*;
        match class { I64 => 1, String => 2, Dynamic => 4, Bool => 8, Null => 16, Opaque => 32, BoxReference => 64, F64 => 128 }
    }
    pub(crate) fn iter(self) -> impl Iterator<Item = ExpressionValueClassV1> {
        use ExpressionValueClassV1::*;
        [I64, String, Dynamic, Bool, Null, Opaque, BoxReference, F64].into_iter().filter(move |class| self.0 & Self::bit(*class) != 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionLeafClassV1 {
    Value(ExpressionValueClassV1),
    Values(ExpressionClassSetV1),
    /// Source identity/qualification, never an Integer operand.
    Identity,
    Unresolved,
}
impl ExpressionLeafClassV1 {
    pub(crate) fn from_classes(classes: impl IntoIterator<Item = ExpressionValueClassV1>) -> Option<Self> {
        let bits = classes.into_iter().fold(0, |bits, class| bits | ExpressionClassSetV1::bit(class));
        let set = ExpressionClassSetV1(bits);
        let mut classes = set.iter();
        let first = classes.next()?;
        Some(if classes.next().is_none() { Self::Value(first) } else { Self::Values(set) })
    }
    pub(crate) fn value_classes(self) -> Option<ExpressionClassSetV1> {
        match self {
            Self::Value(class) => Some(ExpressionClassSetV1(ExpressionClassSetV1::bit(class))),
            Self::Values(set) => Some(set),
            _ => None,
        }
    }
}

pub(crate) fn project_expression_class_v1(
    plan: &ExpressionSourcePlanV1,
    leaf: impl FnMut(usize) -> ExpressionLeafClassV1,
) -> Option<ExpressionValueClassV1> {
    match project_expression_nodes_v1(plan, &std::collections::BTreeSet::new(), leaf)?.first()? {
        ExpressionLeafClassV1::Value(value) => Some(*value),
        _ => None,
    }
}

/// Type information used only for a diagnostic, even when the operation has
/// no checked execution route yet. Source child obligations still apply.
pub(crate) fn project_expression_type_v1(
    plan: &ExpressionSourcePlanV1,
    leaf: impl FnMut(usize) -> ExpressionLeafClassV1,
) -> Option<ExpressionValueClassV1> {
    match project_expression_subtree_nodes_v1(plan, &Default::default(), None, true, leaf)?.first()? {
        ExpressionLeafClassV1::Value(value) => Some(*value),
        _ => None,
    }
}

/// A transferred subtree is qualified by the caller's retained whole-input
/// loan. This projection grants no such loan: its consumer must prove exact
/// original call/argument membership. Opaque/missing children still refuse.
pub(crate) fn project_expression_nodes_v1(
    plan: &ExpressionSourcePlanV1,
    transferred: &std::collections::BTreeSet<usize>,
    leaf: impl FnMut(usize) -> ExpressionLeafClassV1,
) -> Option<Vec<ExpressionLeafClassV1>> {
    project_expression_subtree_nodes_v1(plan, transferred, None, false, leaf)
}

/// Qualify a child without imposing obligations on its unvisited siblings.
pub(crate) fn project_expression_subtree_class_v1(
    plan: &ExpressionSourcePlanV1,
    node: usize,
    transferred: &std::collections::BTreeSet<usize>,
    leaf: impl FnMut(usize) -> ExpressionLeafClassV1,
) -> Option<ExpressionLeafClassV1> {
    let site = plan.nodes().get(node)?.site().node();
    project_expression_subtree_nodes_v1(plan, transferred, Some(site), false, leaf)?
        .get(node).copied()
}

fn project_expression_subtree_nodes_v1(
    plan: &ExpressionSourcePlanV1,
    transferred: &std::collections::BTreeSet<usize>,
    root: Option<&crate::mir::resolved_semantics::SourceNodeSiteV1>,
    type_only: bool,
    mut leaf: impl FnMut(usize) -> ExpressionLeafClassV1,
) -> Option<Vec<ExpressionLeafClassV1>> {
    use ExpressionLeafClassV1 as Class;
    if transferred.iter().any(|index| *index >= plan.nodes().len()) { return None; }
    let mut nodes = vec![Class::Unresolved; plan.nodes().len()];
    let mut values: BTreeMap<_, ExpressionLeafClassV1> = BTreeMap::new();
    for index in plan.ordered_postorder_v1().ok()? {
        let node = &plan.nodes()[index];
        if root.is_some_and(|root| !node.site().node().segments().starts_with(root.segments())) {
            continue;
        }
        let ExpressionChildrenV1::Known(children) = node.children() else {
            return None;
        };
        for child in children {
            if values
                .get(&child.site)
                .is_none_or(|value| *value == Class::Unresolved)
            {
                return None;
            }
        }
        let value = if transferred.contains(&index) { Class::Identity }
            else if let Some(tail) = plan.transparent_tail_node_v1(index) { nodes[tail] }
            else { match node.source() {
            ExpressionNodeSourceV1::Literal(literal) => Class::Value(match literal {
                ResolvedLiteralSourceV1::Integer(_)
                | ResolvedLiteralSourceV1::TypedInteger { .. } => ExpressionValueClassV1::I64,
                ResolvedLiteralSourceV1::String(_) => ExpressionValueClassV1::String,
                ResolvedLiteralSourceV1::Bool(_) => ExpressionValueClassV1::Bool,
                ResolvedLiteralSourceV1::Null => ExpressionValueClassV1::Null,
                ResolvedLiteralSourceV1::Float(_) => ExpressionValueClassV1::F64,
                ResolvedLiteralSourceV1::Void => return None,
            }),
            ExpressionNodeSourceV1::Binary(binary) => {
                let [lhs, rhs] = binary_children_v1(node.site(), binary)?;
                let (Some(lhs), Some(rhs)) =
                    (values.get(lhs), values.get(rhs))
                else {
                    return None;
                };
                let mut results = Vec::new();
                for lhs in lhs.value_classes()?.iter() {
                    for rhs in rhs.value_classes()?.iter() {
                        let class = match binary_expression_class_v1(binary.operator(), lhs, rhs) {
                            Ok(class) => class,
                            Err(ExpressionClassIssueV1::FloatExecutionUnavailable) if type_only =>
                                ExpressionValueClassV1::F64,
                            Err(_) => return None,
                        };
                        results.push(class);
                    }
                }
                Class::from_classes(results)?
            }
            // Their source operation/tail obligations are not closed by merely
            // lending a class to an enclosing operator.
            // `not` reads its operand's truth; a condition admits it.
            ExpressionNodeSourceV1::Unary(_) if plan.not_operand_node_v1(index).is_some_and(|operand|
                matches!(nodes[operand], Class::Value(ExpressionValueClassV1::Bool
                    | ExpressionValueClassV1::I64 | ExpressionValueClassV1::Dynamic))) =>
                Class::Value(ExpressionValueClassV1::Bool),
            ExpressionNodeSourceV1::Unary(_) => {
                let operand = plan.copy_operand_node_v1(index)?;
                match nodes[operand] {
                    value @ Class::Value(ExpressionValueClassV1::I64 | ExpressionValueClassV1::Bool) => value,
                    _ => return None,
                }
            }
            ExpressionNodeSourceV1::Conditional => return None,
            _ => leaf(index),
        } };
        nodes[index] = value;
        if value == Class::Unresolved || values.insert(node.site().clone(), value).is_some() {
            return None;
        }
    }
    Some(nodes)
}
