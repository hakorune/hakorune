//! AST-free expression and local-initializer source rows.
//!
//! The shadow traversal observes syntax once. Canonicalization brands local
//! bindings with the resolved owner and publishes passive source relations;
//! it does not assign value classes, effects, Recipe roles, or MIR identity.

use std::collections::BTreeMap;
use std::sync::Arc;
use super::source_value_flow::{SourceValueFlowDraftV1, VerifiedSourceValueFlowV1};

use crate::ast::{ASTNode, BinaryOperator, LiteralValue, UnaryOperator};

use super::shadow::ShadowBindingOrdinalV0;
use super::{
    BindingRefV1, SourceBindingSiteV1, SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1,
    SourcePathV1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedBinaryOperatorV1 {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    And,
    Or,
}

impl ResolvedBinaryOperatorV1 {
    /// A known Text left operand fixes the result class on successful Add.
    pub(crate) const fn text_left_returns_text(self) -> bool {
        matches!(self, Self::Add)
    }

    /// Which kind rule of the operator law this operator follows.
    pub(crate) const fn rule_v1(self) -> crate::mir::dynamic_operator_contract::BinaryRuleV1 {
        use crate::mir::dynamic_operator_contract::BinaryRuleV1 as Rule;
        match self {
            Self::Add => Rule::Add,
            Self::Subtract | Self::Multiply | Self::Divide | Self::Modulo => Rule::Arithmetic,
            Self::BitAnd | Self::BitOr | Self::BitXor | Self::Shl | Self::Shr => Rule::Bitwise,
            Self::Less | Self::Greater | Self::LessEqual | Self::GreaterEqual => Rule::Ordering,
            Self::Equal | Self::NotEqual => Rule::Equality,
            Self::And | Self::Or => Rule::Logical,
        }
    }

    /// The one table from a comparison operator to its published compare; every
    /// other operator answers `None`.
    pub(crate) const fn compare_op(self) -> Option<crate::mir::CompareOp> {
        match self {
            Self::Equal => Some(crate::mir::CompareOp::Eq),
            Self::NotEqual => Some(crate::mir::CompareOp::Ne),
            Self::Less => Some(crate::mir::CompareOp::Lt),
            Self::LessEqual => Some(crate::mir::CompareOp::Le),
            Self::Greater => Some(crate::mir::CompareOp::Gt),
            Self::GreaterEqual => Some(crate::mir::CompareOp::Ge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedUnaryOperatorV1 {
    Copy,
    Move,
    Shared,
    Minus,
    Not,
    BitNot,
    Weak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedUnaryExpressionSourceV1 {
    site: SourceExprSiteV1,
    operator: ResolvedUnaryOperatorV1,
    operand: SourceExprSiteV1,
}

impl ResolvedUnaryExpressionSourceV1 {
    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) fn is_explicit_copy_v1(&self) -> bool { self.operator == ResolvedUnaryOperatorV1::Copy }
    pub(crate) fn is_not_v1(&self) -> bool { self.operator == ResolvedUnaryOperatorV1::Not }

    /// The only syntactic test for an explicit `move`; consumers never compare operators.
    pub(crate) fn is_move(&self) -> bool { self.operator == ResolvedUnaryOperatorV1::Move }

    pub(crate) const fn operator(&self) -> ResolvedUnaryOperatorV1 {
        self.operator
    }

    pub(crate) const fn operand(&self) -> &SourceExprSiteV1 {
        &self.operand
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolvedLiteralSourceV1 {
    Integer(i64),
    TypedInteger {
        value: i64,
        declared_type_name: Box<str>,
    },
    /// A sealed string literal. The payload is sealed with the row — a
    /// consumer never re-reads the source site.
    String(Box<str>),
    /// The IEEE bits of the double.
    Float(u64),
    Bool(bool),
    Null,
    Void,
}

impl ResolvedLiteralSourceV1 {
    pub(super) fn home_neutral_constant(&self) -> Option<crate::mir::ConstValue> {
        use crate::mir::ConstValue;
        Some(match self {
            Self::Integer(value) => ConstValue::Integer(*value),
            Self::String(value) => ConstValue::String(value.to_string()),
            Self::Bool(value) => ConstValue::Bool(*value),
            Self::Null => ConstValue::Null,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedBinaryExpressionSourceV1 {
    site: SourceExprSiteV1,
    operator: ResolvedBinaryOperatorV1,
    lhs: SourceExprSiteV1,
    rhs: SourceExprSiteV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedExpressionIfConsumerV1 {
    parent: SourceNodeSiteV1,
    role: SourcePathSegmentV1,
}

impl ResolvedExpressionIfConsumerV1 {
    pub(crate) const fn parent(&self) -> &SourceNodeSiteV1 {
        &self.parent
    }

    pub(crate) const fn role(&self) -> &SourcePathSegmentV1 {
        &self.role
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedConditionalExpressionSourceV1 {
    site: SourceExprSiteV1,
    condition: SourceExprSiteV1,
    then_block: SourceExprSiteV1,
    then_tail: SourceExprSiteV1,
    else_block: SourceExprSiteV1,
    else_tail: SourceExprSiteV1,
    consumer: ResolvedExpressionIfConsumerV1,
}

impl ResolvedConditionalExpressionSourceV1 {
    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) const fn condition(&self) -> &SourceExprSiteV1 {
        &self.condition
    }

    pub(crate) const fn then_block(&self) -> &SourceExprSiteV1 {
        &self.then_block
    }

    pub(crate) const fn then_tail(&self) -> &SourceExprSiteV1 {
        &self.then_tail
    }

    pub(crate) const fn else_block(&self) -> &SourceExprSiteV1 {
        &self.else_block
    }

    pub(crate) const fn else_tail(&self) -> &SourceExprSiteV1 {
        &self.else_tail
    }

    #[cfg(test)]
    pub(crate) const fn consumer(&self) -> &ResolvedExpressionIfConsumerV1 {
        &self.consumer
    }
}

impl ResolvedBinaryExpressionSourceV1 {
    #[cfg(test)]
    pub(crate) fn from_parts_for_test(
        site: SourceExprSiteV1,
        operator: ResolvedBinaryOperatorV1,
        lhs: SourceExprSiteV1,
        rhs: SourceExprSiteV1,
    ) -> Self {
        Self {
            site,
            operator,
            lhs,
            rhs,
        }
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) const fn operator(&self) -> ResolvedBinaryOperatorV1 {
        self.operator
    }

    pub(crate) const fn lhs(&self) -> &SourceExprSiteV1 {
        &self.lhs
    }

    pub(crate) const fn rhs(&self) -> &SourceExprSiteV1 {
        &self.rhs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedInitializerRelationV1 {
    declaration_site: SourceBindingSiteV1,
    binding: BindingRefV1,
    declared_type_name: Option<Box<str>>,
    initializer_site: Option<SourceExprSiteV1>,
}

impl ResolvedInitializerRelationV1 {
    pub(crate) const fn declaration_site(&self) -> &SourceBindingSiteV1 {
        &self.declaration_site
    }

    pub(crate) const fn binding(&self) -> BindingRefV1 {
        self.binding
    }

    pub(crate) fn declared_type_name(&self) -> Option<&str> {
        self.declared_type_name.as_deref()
    }

    pub(crate) const fn initializer_site(&self) -> Option<&SourceExprSiteV1> {
        self.initializer_site.as_ref()
    }
}

/// Passive named-construction syntax; this is not builtin/provider authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedNewExpressionSourceV1 {
    site: SourceExprSiteV1,
    class: Box<str>,
    arguments: Box<[SourceExprSiteV1]>,
    field_initializers: Box<[(Box<str>, SourceExprSiteV1)]>,
}

impl ResolvedNewExpressionSourceV1 {
    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }
    pub(crate) fn class(&self) -> &str {
        &self.class
    }
    pub(crate) fn arguments(&self) -> &[SourceExprSiteV1] {
        &self.arguments
    }
    pub(crate) fn field_initializers(&self) -> &[(Box<str>, SourceExprSiteV1)] {
        &self.field_initializers
    }
}

#[derive(Debug, Default)]
pub(crate) struct ResolvedExpressionSourceInventoryV1 {
    pub(super) value_flow: Option<Arc<VerifiedSourceValueFlowV1>>,
    binaries: BTreeMap<SourceExprSiteV1, ResolvedBinaryExpressionSourceV1>,
    unaries: BTreeMap<SourceExprSiteV1, ResolvedUnaryExpressionSourceV1>,
    literals: BTreeMap<SourceExprSiteV1, ResolvedLiteralSourceV1>,
    conditionals: BTreeMap<SourceExprSiteV1, ResolvedConditionalExpressionSourceV1>,
    initializers: std::rc::Rc<BTreeMap<SourceBindingSiteV1, ResolvedInitializerRelationV1>>,
    constructions: BTreeMap<SourceExprSiteV1, ResolvedNewExpressionSourceV1>,
    /// Each Array literal's ordered element expressions, by the literal site.
    array_literals: BTreeMap<SourceExprSiteV1, Box<[SourceExprSiteV1]>>,
}

impl ResolvedExpressionSourceInventoryV1 {
    pub(crate) fn value_flow(&self) -> Option<&Arc<VerifiedSourceValueFlowV1>> {
        self.value_flow.as_ref()
    }
    #[cfg(test)]
    pub(crate) fn from_parts_for_test(
        binaries: impl IntoIterator<Item = ResolvedBinaryExpressionSourceV1>,
        unaries: impl IntoIterator<Item = ResolvedUnaryExpressionSourceV1>,
        literals: impl IntoIterator<Item = (SourceExprSiteV1, ResolvedLiteralSourceV1)>,
    ) -> Self {
        Self {
            value_flow: None,
            binaries: binaries
                .into_iter()
                .map(|row| (row.site.clone(), row))
                .collect(),
            unaries: unaries
                .into_iter()
                .map(|row| (row.site.clone(), row))
                .collect(),
            literals: literals.into_iter().collect(),
            conditionals: BTreeMap::new(),
            initializers: Default::default(),
            constructions: BTreeMap::new(),
            array_literals: BTreeMap::new(),
        }
    }

    pub(crate) fn construction(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&ResolvedNewExpressionSourceV1> {
        self.constructions.get(site)
    }

    pub(crate) fn constructions(
        &self,
    ) -> impl Iterator<Item = &ResolvedNewExpressionSourceV1> {
        self.constructions.values()
    }

    /// The ordered element expressions of the Array literal at `site`.
    pub(crate) fn array_literal(&self, site: &SourceExprSiteV1) -> Option<&[SourceExprSiteV1]> {
        self.array_literals.get(site).map(|elements| &**elements)
    }

    pub(crate) fn binaries(&self) -> impl Iterator<Item = &ResolvedBinaryExpressionSourceV1> {
        self.binaries.values()
    }

    pub(crate) fn binary(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&ResolvedBinaryExpressionSourceV1> {
        self.binaries.get(site)
    }

    pub(crate) fn literal(&self, site: &SourceExprSiteV1) -> Option<&ResolvedLiteralSourceV1> {
        self.literals.get(site)
    }

    pub(crate) fn loop_condition_has_false_edge_v1(&self, site: &SourceExprSiteV1) -> bool {
        !matches!(self.literal(site), Some(ResolvedLiteralSourceV1::Bool(true)))
    }

    /// Exact signed immediate already admitted by borrowed actual observation.
    /// This performs no folding or conversion; overflow has no integer result.
    pub(crate) fn negative_integer_immediate(&self, site: &SourceExprSiteV1) -> Option<i64> {
        self.unary(site)
            .filter(|row| row.operator() == ResolvedUnaryOperatorV1::Minus)
            .and_then(|row| match self.literal(row.operand()) {
                Some(ResolvedLiteralSourceV1::Integer(value)) => value.checked_neg(),
                _ => None,
            })
    }

    /// The same sealed signed immediate for a Float literal: the sign bit flips.
    pub(crate) fn negative_float_immediate(&self, site: &SourceExprSiteV1) -> Option<u64> {
        self.unary(site)
            .filter(|row| row.operator() == ResolvedUnaryOperatorV1::Minus)
            .and_then(|row| match self.literal(row.operand()) {
                Some(ResolvedLiteralSourceV1::Float(bits)) => Some((-f64::from_bits(*bits)).to_bits()),
                _ => None,
            })
    }

    /// The site that names a stored value: the site itself, or the whole-name
    /// operand of an explicit `move <name>`. Every store classifier uses this
    /// one rule so a moved formal is never classified differently per consumer.
    pub(crate) fn stored_value_operand<'a>(&'a self, site: &'a SourceExprSiteV1) -> &'a SourceExprSiteV1 {
        self.moved(site).map_or(site, |row| row.operand())
    }

    /// The explicit `move <operand>` row at `site`, if the site is one. The operand
    /// is returned as written (a name or any other place); this decides nothing else.
    pub(crate) fn moved(&self, site: &SourceExprSiteV1) -> Option<&ResolvedUnaryExpressionSourceV1> {
        self.unary(site).filter(|row| row.is_move())
    }

    pub(crate) fn unaries(&self) -> impl Iterator<Item = &ResolvedUnaryExpressionSourceV1> { self.unaries.values() }

    pub(crate) fn unary(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&ResolvedUnaryExpressionSourceV1> {
        self.unaries.get(site)
    }

    pub(crate) fn conditionals(
        &self,
    ) -> impl Iterator<Item = &ResolvedConditionalExpressionSourceV1> {
        self.conditionals.values()
    }

    pub(crate) fn conditional(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&ResolvedConditionalExpressionSourceV1> {
        self.conditionals.get(site)
    }

    pub(crate) fn initializer(
        &self,
        declaration: &SourceBindingSiteV1,
    ) -> Option<&ResolvedInitializerRelationV1> {
        self.initializers.get(declaration)
    }

    pub(crate) fn initializers(&self) -> impl Iterator<Item = &ResolvedInitializerRelationV1> {
        self.initializers.values()
    }

    pub(crate) fn initializer_rows(
        &self,
    ) -> &std::rc::Rc<BTreeMap<SourceBindingSiteV1, ResolvedInitializerRelationV1>> {
        &self.initializers
    }

    /// The unique source relation for a binding, independent of rebindings.
    pub(crate) fn sole_initializer(&self, binding: BindingRefV1) -> Option<&ResolvedInitializerRelationV1> {
        let mut rows = self.initializers().filter(|row| row.binding() == binding);
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }
}

#[derive(Debug, Default, Clone)]
pub(in crate::mir::resolved_semantics) struct ShadowExpressionSourceDraftV1 {
    pub(super) value_flow: SourceValueFlowDraftV1,
    binaries: BTreeMap<SourceExprSiteV1, ResolvedBinaryExpressionSourceV1>,
    unaries: Vec<ResolvedUnaryExpressionSourceV1>,
    literals: BTreeMap<SourceExprSiteV1, ResolvedLiteralSourceV1>,
    conditionals: Vec<ResolvedConditionalExpressionSourceV1>,
    initializers: Vec<ShadowInitializerRelationV1>,
    constructions: Vec<ResolvedNewExpressionSourceV1>,
    array_literals: BTreeMap<SourceExprSiteV1, Box<[SourceExprSiteV1]>>,
}

#[derive(Debug, Clone)]
struct ShadowInitializerRelationV1 {
    declaration_site: SourceBindingSiteV1,
    binding: ShadowBindingOrdinalV0,
    declared_type_name: Option<Box<str>>,
    initializer_site: Option<SourceExprSiteV1>,
}

impl<'ast, 'schema> super::shadow::resolver::ShadowResolverV0<'ast, 'schema> {
    pub(super) fn record_expression_source(
        &mut self,
        expression: &ASTNode,
        site: SourceExprSiteV1,
    ) {
        match expression {
            ASTNode::New {
                class,
                arguments,
                field_initializers,
                ..
            } => {
                let path = SourcePathV1::from_node(site.node());
                self.expression_source
                    .constructions
                    .push(ResolvedNewExpressionSourceV1 {
                        site: site.clone(),
                        class: class.clone().into(),
                        arguments: (0..arguments.len())
                            .map(|index| {
                                path.child(SourcePathSegmentV1::Argument(index as u32))
                                    .expr()
                            })
                            .collect(),
                        field_initializers: field_initializers
                            .iter()
                            .enumerate()
                            .map(|(index, (name, _))| {
                                (
                                    name.clone().into(),
                                    path.child(SourcePathSegmentV1::Initializer(index as u32))
                                        .expr(),
                                )
                            })
                            .collect(),
                    });
            }
            ASTNode::ArrayLiteral { elements, .. } => {
                let path = SourcePathV1::from_node(site.node());
                let elements = (0..elements.len())
                    .map(|index| path.child(SourcePathSegmentV1::Element(index as u32)).expr())
                    .collect();
                self.expression_source.array_literals.insert(site, elements);
            }
            ASTNode::BinaryOp { operator, .. } => {
                let path = SourcePathV1::from_node(site.node());
                self.expression_source.binaries.insert(
                    site.clone(),
                    ResolvedBinaryExpressionSourceV1 {
                        site,
                        operator: operator.into(),
                        lhs: path.child(SourcePathSegmentV1::Lhs).expr(),
                        rhs: path.child(SourcePathSegmentV1::Rhs).expr(),
                    },
                );
            }
            ASTNode::Literal { value, .. } => {
                self.expression_source
                    .literals
                    .insert(site, map_literal(value));
            }
            ASTNode::UnaryOp { operator, .. } => {
                let operand = SourcePathV1::from_node(site.node())
                    .child(SourcePathSegmentV1::Operand)
                    .expr();
                self.expression_source
                    .unaries
                    .push(ResolvedUnaryExpressionSourceV1 {
                        site,
                        operator: map_unary_operator(operator),
                        operand,
                    });
            }
            _ => {}
        }
    }

    pub(super) fn record_local_initializer_source(
        &mut self,
        declaration_site: SourceBindingSiteV1,
        binding: ShadowBindingOrdinalV0,
        declared_type_name: Option<&str>,
        initializer_site: Option<SourceExprSiteV1>,
    ) {
        self.expression_source
            .initializers
            .push(ShadowInitializerRelationV1 {
                declaration_site,
                binding,
                declared_type_name: declared_type_name.map(Into::into),
                initializer_site,
            });
    }

    pub(super) fn record_conditional_expression_source(
        &mut self,
        site: SourceExprSiteV1,
        condition: SourceExprSiteV1,
        then_block: SourceExprSiteV1,
        then_tail: SourceExprSiteV1,
        else_block: SourceExprSiteV1,
        else_tail: SourceExprSiteV1,
    ) -> Result<(), &'static str> {
        let consumer = conditional_consumer(&site).ok_or("unsupported expression-if consumer")?;
        self.expression_source
            .conditionals
            .push(ResolvedConditionalExpressionSourceV1 {
                site,
                condition,
                then_block,
                then_tail,
                else_block,
                else_tail,
                consumer,
            });
        Ok(())
    }
}

pub(super) fn seal_shadow_expression_source_v1(
    draft: ShadowExpressionSourceDraftV1,
    binding_ref: impl Fn(ShadowBindingOrdinalV0) -> BindingRefV1,
) -> Result<ResolvedExpressionSourceInventoryV1, &'static str> {
    let mut constructions = BTreeMap::new();
    for row in draft.constructions {
        if constructions.insert(row.site.clone(), row).is_some() {
            return Err("duplicate construction expression source relation");
        }
    }
    let mut unaries = BTreeMap::new();
    for row in draft.unaries {
        let site = row.site.clone();
        if unaries.insert(site, row).is_some() {
            return Err("duplicate unary expression source relation");
        }
    }
    let mut initializers = BTreeMap::new();
    for row in draft.initializers {
        let declaration_site = row.declaration_site.clone();
        let canonical = ResolvedInitializerRelationV1 {
            declaration_site: row.declaration_site,
            binding: binding_ref(row.binding),
            declared_type_name: row.declared_type_name,
            initializer_site: row.initializer_site,
        };
        if initializers.insert(declaration_site, canonical).is_some() {
            return Err("duplicate local initializer source relation");
        }
    }
    let mut conditionals = BTreeMap::new();
    for row in draft.conditionals {
        if !valid_conditional_row(&row) {
            return Err("conditional expression source path drift");
        }
        let site = row.site.clone();
        if conditionals.insert(site, row).is_some() {
            return Err("duplicate conditional expression source relation");
        }
    }
    Ok(ResolvedExpressionSourceInventoryV1 {
        value_flow: None,
        binaries: draft.binaries,
        unaries,
        literals: draft.literals,
        conditionals,
        initializers: initializers.into(),
        constructions,
        array_literals: draft.array_literals,
    })
}

fn conditional_consumer(site: &SourceExprSiteV1) -> Option<ResolvedExpressionIfConsumerV1> {
    let (role, parent) = site.node().segments().split_last()?;
    if !matches!(
        role,
        SourcePathSegmentV1::Value | SourcePathSegmentV1::Rhs | SourcePathSegmentV1::Initializer(_)
    ) {
        return None;
    }
    Some(ResolvedExpressionIfConsumerV1 {
        parent: SourceNodeSiteV1::from_segments(parent.to_vec()),
        role: role.clone(),
    })
}

fn valid_conditional_row(row: &ResolvedConditionalExpressionSourceV1) -> bool {
    let source = SourcePathV1::from_node(row.site.node());
    row.condition == source.child(SourcePathSegmentV1::IfCondition).expr()
        && row.then_block
            == source
                .child(SourcePathSegmentV1::IfThenBody)
                .child(SourcePathSegmentV1::IfThen(0))
                .expr()
        && row.then_tail
            == source
                .child(SourcePathSegmentV1::IfThenBody)
                .child(SourcePathSegmentV1::IfThen(0))
                .child(SourcePathSegmentV1::BlockExprTail)
                .expr()
        && row.else_block
            == source
                .child(SourcePathSegmentV1::IfElseBody)
                .child(SourcePathSegmentV1::IfElse(0))
                .expr()
        && row.else_tail
            == source
                .child(SourcePathSegmentV1::IfElseBody)
                .child(SourcePathSegmentV1::IfElse(0))
                .child(SourcePathSegmentV1::BlockExprTail)
                .expr()
        && SourcePathV1::from_node(row.consumer.parent())
            .child(row.consumer.role().clone())
            .expr()
            == row.site
}

fn map_unary_operator(operator: &UnaryOperator) -> ResolvedUnaryOperatorV1 {
    match operator {
        UnaryOperator::Minus => ResolvedUnaryOperatorV1::Minus,
        UnaryOperator::Not => ResolvedUnaryOperatorV1::Not,
        UnaryOperator::BitNot => ResolvedUnaryOperatorV1::BitNot,
        UnaryOperator::Weak => ResolvedUnaryOperatorV1::Weak,
        UnaryOperator::Copy => ResolvedUnaryOperatorV1::Copy,
        UnaryOperator::Move => ResolvedUnaryOperatorV1::Move,
        UnaryOperator::Shared => ResolvedUnaryOperatorV1::Shared,
    }
}

impl From<&BinaryOperator> for ResolvedBinaryOperatorV1 {
    fn from(operator: &BinaryOperator) -> Self {
        match operator {
            BinaryOperator::Add => ResolvedBinaryOperatorV1::Add,
            BinaryOperator::Subtract => ResolvedBinaryOperatorV1::Subtract,
            BinaryOperator::Multiply => ResolvedBinaryOperatorV1::Multiply,
            BinaryOperator::Divide => ResolvedBinaryOperatorV1::Divide,
            BinaryOperator::Modulo => ResolvedBinaryOperatorV1::Modulo,
            BinaryOperator::BitAnd => ResolvedBinaryOperatorV1::BitAnd,
            BinaryOperator::BitOr => ResolvedBinaryOperatorV1::BitOr,
            BinaryOperator::BitXor => ResolvedBinaryOperatorV1::BitXor,
            BinaryOperator::Shl => ResolvedBinaryOperatorV1::Shl,
            BinaryOperator::Shr => ResolvedBinaryOperatorV1::Shr,
            BinaryOperator::Equal => ResolvedBinaryOperatorV1::Equal,
            BinaryOperator::NotEqual => ResolvedBinaryOperatorV1::NotEqual,
            BinaryOperator::Less => ResolvedBinaryOperatorV1::Less,
            BinaryOperator::Greater => ResolvedBinaryOperatorV1::Greater,
            BinaryOperator::LessEqual => ResolvedBinaryOperatorV1::LessEqual,
            BinaryOperator::GreaterEqual => ResolvedBinaryOperatorV1::GreaterEqual,
            BinaryOperator::And => ResolvedBinaryOperatorV1::And,
            BinaryOperator::Or => ResolvedBinaryOperatorV1::Or,
        }
    }
}

fn map_literal(value: &LiteralValue) -> ResolvedLiteralSourceV1 {
    match value {
        LiteralValue::Integer(value) => ResolvedLiteralSourceV1::Integer(*value),
        LiteralValue::TypedInteger {
            value,
            declared_type_name,
        } => ResolvedLiteralSourceV1::TypedInteger {
            value: *value,
            declared_type_name: declared_type_name.clone().into(),
        },
        LiteralValue::String(text) => ResolvedLiteralSourceV1::String(text.clone().into()),
        LiteralValue::Float(value) => ResolvedLiteralSourceV1::Float(value.to_bits()),
        LiteralValue::Bool(value) => ResolvedLiteralSourceV1::Bool(*value),
        LiteralValue::Null => ResolvedLiteralSourceV1::Null,
        LiteralValue::Void => ResolvedLiteralSourceV1::Void,
    }
}

#[cfg(test)]
mod integer_immediate_tests {
    use super::*;

    #[test]
    fn negative_immediate_preserves_exact_operator_operand_and_overflow_boundary() {
        let site = SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
        ]));
        let operand = SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
            SourcePathSegmentV1::Operand,
        ]));
        for (operator, literal, expected) in [
            (
                ResolvedUnaryOperatorV1::Minus,
                ResolvedLiteralSourceV1::Integer(7),
                Some(-7),
            ),
            (
                ResolvedUnaryOperatorV1::Minus,
                ResolvedLiteralSourceV1::Integer(0),
                Some(0),
            ),
            (
                ResolvedUnaryOperatorV1::Minus,
                ResolvedLiteralSourceV1::Integer(i64::MIN),
                None,
            ),
            (
                ResolvedUnaryOperatorV1::Not,
                ResolvedLiteralSourceV1::Integer(7),
                None,
            ),
            (
                ResolvedUnaryOperatorV1::Minus,
                ResolvedLiteralSourceV1::Bool(true),
                None,
            ),
        ] {
            let source = ResolvedExpressionSourceInventoryV1::from_parts_for_test(
                [],
                [ResolvedUnaryExpressionSourceV1 {
                    site: site.clone(),
                    operator,
                    operand: operand.clone(),
                }],
                [(operand.clone(), literal)],
            );
            assert_eq!(source.negative_integer_immediate(&site), expected);
            assert_eq!(source.negative_integer_immediate(&operand), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::resolved_semantics::{SourceNodeSiteV1, SourcePathSegmentV1};

    #[test]
    fn duplicate_unary_site_rejects_at_seal() {
        let site = SourcePathV1::from_node(&SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
        ]))
        .expr();
        let row = ResolvedUnaryExpressionSourceV1 {
            site: site.clone(),
            operator: ResolvedUnaryOperatorV1::Minus,
            operand: SourcePathV1::from_node(site.node())
                .child(SourcePathSegmentV1::Operand)
                .expr(),
        };
        let mut draft = ShadowExpressionSourceDraftV1::default();
        draft.unaries.extend([row.clone(), row]);

        assert_eq!(
            seal_shadow_expression_source_v1(draft, |_| unreachable!()).unwrap_err(),
            "duplicate unary expression source relation"
        );
    }
}

#[cfg(test)]
#[path = "construction_source_tests.rs"]
mod construction_tests;
