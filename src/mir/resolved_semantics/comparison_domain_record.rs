//! Resolve's one record of the operand-domain law for a function: the first
//! binary or unary site whose known operand kinds the law calls a type error.
//! The record is built from the function's own resolved source, so it exists
//! for every function whether or not a lifecycle walk kept a root flow; a
//! Local the source leaves open takes the class that walk observed, if any.
use super::{ResolvedBinaryOperatorV1, ResolvedLiteralSourceV1, ResolvedUnaryOperatorV1, SourceExprSiteV1};
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::dynamic_operator_contract::{
    operator_law_v1, BinaryRuleV1, DynamicOperatorValueClassV1, OperandKindV1, OperatorLawV1,
    OperatorUseV1,
};
use crate::mir::UnaryOp;

/// A refused site, in the order the diagnostics are reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefusedOperationV1 {
    Negation(OperandKindV1),
    Addition(OperandKindV1, OperandKindV1),
    Ordering(ResolvedBinaryOperatorV1, OperandKindV1, OperandKindV1),
    Binary(ResolvedBinaryOperatorV1, OperandKindV1, OperandKindV1),
    Unary(UnaryOp, OperandKindV1),
}

impl RefusedOperationV1 {
    fn rank(&self) -> u8 {
        match self {
            Self::Negation(..) => 0,
            Self::Addition(..) => 1,
            Self::Ordering(..) => 2,
            Self::Binary(..) | Self::Unary(..) => 3,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ComparisonDomainRecordV1 {
    refused: Option<RefusedOperationV1>,
}

impl ComparisonDomainRecordV1 {
    pub(crate) fn of(
        input: ResolvedOwnerLoweringInputV1<'_>,
        observed: impl Fn(&SourceExprSiteV1) -> Option<DynamicOperatorValueClassV1>,
    ) -> Self {
        let kind = |site: &SourceExprSiteV1| {
            operand_kind_v1(input, site).or_else(|| observed(site).map(OperandKindV1::from))
        };
        let source = input.core().expression_source();
        let binaries = source.binaries().filter_map(|binary| {
            let operator = binary.operator();
            let (left, right) = (kind(binary.lhs())?, kind(binary.rhs())?);
            refuses_v1(OperatorUseV1::Binary(operator.rule_v1(), left, right)).then(|| {
                let refused = match operator.rule_v1() {
                    BinaryRuleV1::Add => RefusedOperationV1::Addition(left, right),
                    BinaryRuleV1::Ordering => RefusedOperationV1::Ordering(operator, left, right),
                    _ => RefusedOperationV1::Binary(operator, left, right),
                };
                (binary.site(), refused)
            })
        });
        let unaries = source.unaries().filter_map(|unary| {
            let op = match unary.operator() {
                ResolvedUnaryOperatorV1::Minus => UnaryOp::Neg,
                ResolvedUnaryOperatorV1::Not => UnaryOp::Not,
                ResolvedUnaryOperatorV1::BitNot => UnaryOp::BitNot,
                // Ownership operators have no operand kind rule.
                _ => return None,
            };
            // `-x` of a Float literal is allowed by the law; today's road has no
            // Float computation for one reached through a Local.
            let operand = unary.operand();
            let float_negation = op == UnaryOp::Neg
                && source.negative_float_immediate(unary.site()).is_none()
                && [Some(operand.clone()), reaching_definition_v1(input, operand)].iter().flatten()
                    .any(|site| matches!(source.literal(site), Some(ResolvedLiteralSourceV1::Float(_))));
            let operand = kind(operand)?;
            let refused = match op {
                _ if float_negation => RefusedOperationV1::Negation(OperandKindV1::Float),
                _ if !refuses_v1(OperatorUseV1::Unary(op, operand)) => return None,
                UnaryOp::Neg => RefusedOperationV1::Negation(operand),
                _ => RefusedOperationV1::Unary(op, operand),
            };
            Some((unary.site(), refused))
        });
        let first = binaries.chain(unaries).min_by_key(|(site, refused)| (refused.rank(), *site));
        Self { refused: first.map(|(_, refused)| refused) }
    }

    /// The first refusal of the function: by diagnostic order, then source site.
    pub(crate) fn first_refused(&self) -> Option<RefusedOperationV1> {
        self.refused
    }
}

/// Whether the record refuses this use. Every type error of `+`, unary `-` and
/// an ordering of two non-null operands is refused; any other one only with a
/// Float operand, so that no program without a Float becomes a new refusal.
/// The Float-only limit goes in the round that gives statements one entry.
fn refuses_v1(used: OperatorUseV1) -> bool {
    use OperandKindV1::{Float, Null};
    operator_law_v1(used) == OperatorLawV1::TypeError
        && match used {
            OperatorUseV1::Unary(UnaryOp::Neg, _) | OperatorUseV1::Binary(BinaryRuleV1::Add, ..) => true,
            OperatorUseV1::Unary(_, operand) => operand == Float,
            OperatorUseV1::Binary(rule, left, right) => {
                left == Float
                    || right == Float
                    || (rule == BinaryRuleV1::Ordering && left != Null && right != Null)
            }
        }
}

/// A known operand kind from the source alone: a literal's own kind, the
/// declared or reaching-definition scalar class of a Local or formal, or the
/// result kind of the operation that defines that Local.
fn operand_kind_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<OperandKindV1> {
    let source = input.core().expression_source();
    let literal = |site: &SourceExprSiteV1| match source.literal(site) {
        Some(ResolvedLiteralSourceV1::Float(_)) => Some(OperandKindV1::Float),
        Some(ResolvedLiteralSourceV1::Null) => Some(OperandKindV1::Null),
        _ => None,
    };
    if let Some(ResolvedLiteralSourceV1::String(_)) = source.literal(site) {
        return Some(OperandKindV1::String);
    }
    // A Float or `null` literal, or a Local one reaches.
    literal(site)
        .or_else(|| literal(&reaching_definition_v1(input, site)?))
        .or_else(|| super::borrowed_integer_comparison::scalar_comparison_class_v1(input, site).map(OperandKindV1::from))
        .or_else(|| {
            // An operation written in place has the kind its operands give it.
            if source.binary(site).is_some() || source.unary(site).is_some() {
                result_kind_v1(input, site)
            } else {
                result_kind_v1(input, &reaching_definition_v1(input, site)?)
            }
        })
}

/// The expression whose value reaches the Local read at `site`; a join or
/// an incomplete flow has none.
fn reaching_definition_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<SourceExprSiteV1> {
    let function = input.core();
    let super::ResolvedLexicalRefV1::Local(binding) = function.variable_ref(site)? else {
        return None;
    };
    let flow = function.expression_source().value_flow()?;
    let root = flow.alias_origin(flow.read(site, binding)?, |site| function.variable_ref(site))?;
    match flow.origin(root)? {
        super::source_value_flow::SourceValueOriginV1::Expression(source) => Some(source.clone()),
        _ => None,
    }
}

/// The kind an operation's value has whenever it has one: a comparison or
/// logical operation is Bool, `not` is Bool, and any other operation has the
/// kind the operator law gives its operand kinds.
fn result_kind_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<OperandKindV1> {
    let source = input.core().expression_source();
    if let Some(binary) = source.binary(site) {
        if crate::mir::resolved_value_profile::expression_class::binary_operator_yields_bool_v1(binary.operator()) {
            return Some(OperandKindV1::Bool);
        }
        let used = OperatorUseV1::Binary(
            binary.operator().rule_v1(),
            operand_kind_v1(input, binary.lhs())?,
            operand_kind_v1(input, binary.rhs())?,
        );
        return match operator_law_v1(used) {
            OperatorLawV1::Allowed(kind) => Some(kind),
            OperatorLawV1::TypeError | OperatorLawV1::RuntimeCheck(_) => None,
        };
    }
    match source.unary(site).map(|unary| (unary.operator(), unary.operand())) {
        Some((ResolvedUnaryOperatorV1::Not, _)) => Some(OperandKindV1::Bool),
        Some((ResolvedUnaryOperatorV1::Copy, operand)) => operand_kind_v1(input, operand),
        Some((ResolvedUnaryOperatorV1::Minus, operand)) => {
            operand_kind_v1(input, operand).filter(|kind| *kind == OperandKindV1::Float)
        }
        Some(_) => None,
        None => operand_kind_v1(input, site),
    }
}
