//! Resolve's one record of the operand-domain law for a function: every
//! comparison site with the law's answer (permitted, refused, undetermined),
//! and every `+` whose fixed operand pair is a type error.
//! The record is built from the function's own resolved source, so it exists
//! for every function whether or not a lifecycle walk kept a root flow; a
//! Local the source leaves open takes the class that walk observed, if any.
use super::{ResolvedLiteralSourceV1, SourceExprSiteV1};
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::dynamic_operator_contract::{
    comparison_domain_verdict_v1, ComparisonDomainVerdictV1, DynamicOperatorFamilyV1,
    DynamicOperatorValueClassV1,
};
use std::collections::BTreeMap;

/// The ordering family and the two fixed operand classes the law refuses.
pub(crate) type RefusedComparisonV1 =
    (DynamicOperatorFamilyV1, DynamicOperatorValueClassV1, DynamicOperatorValueClassV1);

#[derive(Debug, Clone, Default)]
pub(crate) struct ComparisonDomainRecordV1 {
    verdicts: BTreeMap<SourceExprSiteV1, ComparisonDomainVerdictV1>,
    additions: BTreeMap<SourceExprSiteV1, RefusedAdditionV1>,
    refused_negation: Option<crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1>,
}

/// A `+` of two source-fixed classes the law does not join.
pub(crate) type RefusedAdditionV1 = (DynamicOperatorValueClassV1, DynamicOperatorValueClassV1);

impl ComparisonDomainRecordV1 {
    pub(crate) fn of(
        input: ResolvedOwnerLoweringInputV1<'_>,
        observed: impl Fn(&SourceExprSiteV1) -> Option<DynamicOperatorValueClassV1>,
    ) -> Self {
        let class = |site: &SourceExprSiteV1| operand_class_v1(input, site).or_else(|| observed(site));
        let source = input.core().expression_source();
        let verdicts = source
            .binaries()
            .filter_map(|binary| {
                let family = crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(
                    binary.operator(),
                )?;
                let verdict = comparison_domain_verdict_v1(
                    family,
                    class(binary.lhs()),
                    class(binary.rhs()),
                );
                Some((binary.site().clone(), verdict))
            })
            .collect();
        let additions = source
            .binaries()
            .filter(|binary| binary.operator() == super::ResolvedBinaryOperatorV1::Add)
            .filter_map(|binary| {
                use DynamicOperatorValueClassV1 as Class;
                // The null literal, or a Local it reaches, is a source-fixed Null.
                let is_null = |site: &SourceExprSiteV1| {
                    matches!(source.literal(site), Some(ResolvedLiteralSourceV1::Null))
                };
                let operand = |site: &SourceExprSiteV1| {
                    if is_null(site) || reaching_definition_v1(input, site).is_some_and(|definition| is_null(&definition)) {
                        Some(Class::Null)
                    } else {
                        class(site)
                    }
                };
                let (left, right) = (operand(binary.lhs())?, operand(binary.rhs())?);
                // types.md 4.1: with no Dynamic side, only Integer + Integer
                // and String + non-null join.
                let integer = |class| matches!(class, Class::I64 | Class::NormalInteger);
                let permitted = (integer(left) && integer(right))
                    || (left == Class::String && right != Class::Null);
                (left != Class::Dynamic && right != Class::Dynamic && !permitted)
                    .then(|| (binary.site().clone(), (left, right)))
            })
            .collect();
        use crate::mir::resolved_value_profile::expression_class::{unary_expression_class_v1, ExpressionValueClassV1 as Value};
        use DynamicOperatorValueClassV1 as Class;
        let refused_negation = source.unaries().filter(|unary| unary.operator() == super::ResolvedUnaryOperatorV1::Minus
            && source.negative_float_immediate(unary.site()).is_none()).find_map(|unary| {
            let operand = unary.operand();
            let fixed = class(operand).or_else(|| {
                let literal = source.literal(operand).or_else(|| source.literal(&reaching_definition_v1(input, operand)?));
                match literal? {
                    ResolvedLiteralSourceV1::Float(_) => Some(Class::Float),
                    ResolvedLiteralSourceV1::Null => Some(Class::Null),
                    _ => None,
                }
            })?;
            let value = match fixed {
                Class::I64 | Class::NormalInteger => Value::I64,
                Class::Bool => Value::Bool,
                Class::String => Value::String,
                Class::Null => Value::Null,
                Class::Float => Value::F64,
                Class::Dynamic => return None,
            };
            unary_expression_class_v1(crate::mir::UnaryOp::Neg, value).is_err().then_some(value)
        });
        Self { verdicts, additions, refused_negation }
    }

    pub(crate) fn refused_negation(&self) -> Option<crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1> {
        self.refused_negation
    }

    /// The first refused `+` of the function, by source site.
    pub(crate) fn first_refused_addition(&self) -> Option<RefusedAdditionV1> {
        self.additions.values().next().copied()
    }

    /// The first refused ordering of the function, by source site.
    pub(crate) fn first_refused(&self) -> Option<RefusedComparisonV1> {
        self.verdicts.iter().find_map(|(_, verdict)| match verdict {
            ComparisonDomainVerdictV1::Refused { family, left, right } => Some((*family, *left, *right)),
            _ => None,
        })
    }
}

/// Does the source alone fix the Program-body value at `index` as Integer,
/// with no operation to run? The walk drops an operator's value at its
/// statement end, so it issues no checked operation for one used as a result.
pub(crate) fn program_value_is_integer_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    index: usize,
) -> bool {
    u32::try_from(index).is_ok_and(|index| {
        let site = super::SourcePathV1::program_body()
            .child(super::SourcePathSegmentV1::ProgramBody(index))
            .expr();
        let source = input.core().expression_source();
        source.binary(&site).is_none() && source.unary(&site).is_none() && matches!(
            operand_class_v1(input, &site),
            Some(DynamicOperatorValueClassV1::I64 | DynamicOperatorValueClassV1::NormalInteger)
        )
    })
}

/// Does the source alone fix the Program-body value at `index` as String?
pub(crate) fn program_value_is_string_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    index: usize,
) -> bool {
    u32::try_from(index).is_ok_and(|index| {
        let site = super::SourcePathV1::program_body()
            .child(super::SourcePathSegmentV1::ProgramBody(index))
            .expr();
        operand_class_v1(input, &site) == Some(DynamicOperatorValueClassV1::String)
    })
}

/// A fixed operand class from the source alone: a literal's own class, the
/// declared or reaching-definition scalar class of a Local or formal, or the
/// result class of the operation that defines that Local.
fn operand_class_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<DynamicOperatorValueClassV1> {
    if let Some(ResolvedLiteralSourceV1::String(_)) = input.core().expression_source().literal(site) {
        return Some(DynamicOperatorValueClassV1::String);
    }
    super::borrowed_integer_comparison::scalar_comparison_class_v1(input, site)
        .or_else(|| {
            // An operation written in place has the class its operands give it.
            let source = input.core().expression_source();
            if source.binary(site).is_some() || source.unary(site).is_some() {
                result_class_v1(input, site)
            } else {
                result_class_v1(input, &reaching_definition_v1(input, site)?)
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

/// The class an operation's value has whenever it has one: a comparison or
/// logical operation is Bool, `not` is Bool, and an arithmetic operation has
/// the class the operation law gives its operand classes.
fn result_class_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<DynamicOperatorValueClassV1> {
    use crate::mir::resolved_value_profile::expression_class::{
        binary_expression_class_v1, binary_operator_yields_bool_v1, ExpressionValueClassV1 as Value,
    };
    use super::ResolvedUnaryOperatorV1 as Unary;
    use DynamicOperatorValueClassV1 as Class;
    let source = input.core().expression_source();
    if let Some(binary) = source.binary(site) {
        if binary_operator_yields_bool_v1(binary.operator()) {
            return Some(Class::Bool);
        }
        let value = |class| match class {
            Class::I64 => Some(Value::I64),
            Class::String => Some(Value::String),
            Class::Bool => Some(Value::Bool),
            _ => None,
        };
        let lhs = value(operand_class_v1(input, binary.lhs())?)?;
        let rhs = value(operand_class_v1(input, binary.rhs())?)?;
        return match binary_expression_class_v1(binary.operator(), lhs, rhs).ok()? {
            Value::I64 => Some(Class::I64),
            Value::String => Some(Class::String),
            Value::Bool => Some(Class::Bool),
            _ => None,
        };
    }
    match source.unary(site).map(|unary| (unary.operator(), unary.operand())) {
        Some((Unary::Not, _)) => Some(Class::Bool),
        Some((Unary::Copy, operand)) => operand_class_v1(input, operand),
        Some(_) => None,
        None => operand_class_v1(input, site),
    }
}
