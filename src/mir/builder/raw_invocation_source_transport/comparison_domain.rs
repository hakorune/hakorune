//! The operand-domain law refuses a function once, at its source scope.
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::comparison_domain_record::{
    ComparisonDomainRecordV1, RefusedOperationV1,
};

/// Resolve's one record of the law for this function, built once from the
/// function's own source and the classes the lifecycle walk observed. A use it
/// refuses anywhere in the function is a type error, whether its value is used
/// or not, so the function is refused before any of its statements is lowered.
pub(in crate::mir::builder) fn refuse_comparison_domain_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    ledger: &OrdinaryNewClaimLedgerV1,
) -> Result<(), String> {
    use crate::mir::dynamic_operator_contract::OperandKindV1;
    let owner = input.owner();
    let observed = |site: &crate::mir::resolved_semantics::SourceExprSiteV1| {
        ledger.observed_comparison_operand_class_v1(owner, site)
    };
    let Some(refused) = ComparisonDomainRecordV1::of(input, observed).first_refused() else {
        return Ok(());
    };
    const OPERATOR: &str = "[freeze:contract][operator/operand-domain-unsupported]";
    Err(match refused {
        // The law allows a negated Float; today's road cannot compute it.
        RefusedOperationV1::Negation(OperandKindV1::Float) => format!(
            "{} operator=Neg operand=F64",
            crate::mir::backend_capability::FLOAT_EXECUTION_UNSUPPORTED_TAG
        ),
        RefusedOperationV1::Negation(operand) => format!("{OPERATOR} operator=Neg operand={operand:?}"),
        RefusedOperationV1::Addition(left, right) => format!(
            "[freeze:contract][addition/operand-domain-unsupported] lhs={left:?} rhs={right:?}"
        ),
        RefusedOperationV1::Ordering(operator, left, right) => format!(
            "[freeze:contract][comparison/operand-domain-unsupported] operator={operator:?} lhs={left:?} rhs={right:?}"
        ),
        RefusedOperationV1::Binary(operator, left, right) => {
            format!("{OPERATOR} operator={operator:?} lhs={left:?} rhs={right:?}")
        }
        RefusedOperationV1::Unary(operator, operand) => {
            format!("{OPERATOR} operator={operator:?} operand={operand:?}")
        }
    })
}
