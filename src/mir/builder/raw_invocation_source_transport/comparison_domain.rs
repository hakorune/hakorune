//! The comparison-domain law refuses a function once, at its source scope.
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::comparison_domain_record::ComparisonDomainRecordV1;

/// Resolve's one record of the law for this function, built once from the
/// function's own source and the classes the lifecycle walk observed. An
/// ordering it refuses anywhere in the function is a type error, whether the
/// comparison is used or not, so the function is refused before any of its
/// statements is lowered. Several refusals report the first by source site.
pub(in crate::mir::builder) fn refuse_comparison_domain_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    ledger: &OrdinaryNewClaimLedgerV1,
) -> Result<(), String> {
    let owner = input.owner();
    let observed = |site: &crate::mir::resolved_semantics::SourceExprSiteV1| {
        ledger.observed_comparison_operand_class_v1(owner, site)
    };
    let record = ComparisonDomainRecordV1::of(input, observed);
    refuse_addition_v1(&record)?;
    match record.first_refused() {
        Some((family, left, right)) => Err(format!(
            "[freeze:contract][comparison/operand-domain-unsupported] operator={family:?} lhs={left:?} rhs={right:?}"
        )),
        None => Ok(()),
    }
}

pub(super) fn refuse_addition_v1(record: &ComparisonDomainRecordV1) -> Result<(), String> {
    match record.first_refused_addition() {
        Some((left, right)) => Err(format!(
            "[freeze:contract][addition/operand-domain-unsupported] lhs={left:?} rhs={right:?}"
        )),
        None => Ok(()),
    }
}
