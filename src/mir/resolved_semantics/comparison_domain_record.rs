//! Resolve's one record of the comparison-domain law for a function: every
//! comparison site with the law's answer (permitted, refused, undetermined).
//! The record is built from the function's own resolved source, so it exists
//! for every function whether or not a lifecycle walk kept a root flow; a
//! Local takes the class that walk observed, if any.
use super::{ResolvedLiteralSourceV1, SourceExprSiteV1, SourceStmtSiteV1};
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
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
}

impl ComparisonDomainRecordV1 {
    pub(crate) fn of(
        input: ResolvedFunctionLoweringInputV1<'_>,
        observed: impl Fn(&SourceExprSiteV1) -> Option<DynamicOperatorValueClassV1>,
    ) -> Self {
        let class = |site: &SourceExprSiteV1| operand_class_v1(input, site).or_else(|| observed(site));
        let source = input.function().expression_source();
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
        Self { verdicts }
    }

    /// The first refused ordering, by source site, inside `statement`.
    pub(crate) fn first_refused_within(&self, statement: &SourceStmtSiteV1) -> Option<RefusedComparisonV1> {
        self.verdicts.iter().find_map(|(site, verdict)| match verdict {
            ComparisonDomainVerdictV1::Refused { family, left, right }
                if site.node().segments().starts_with(statement.node().segments()) =>
            {
                Some((*family, *left, *right))
            }
            _ => None,
        })
    }
}

/// A fixed operand class from the source alone: a literal's own class.
fn operand_class_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<DynamicOperatorValueClassV1> {
    match input.function().expression_source().literal(site)? {
        ResolvedLiteralSourceV1::Integer(_) => Some(DynamicOperatorValueClassV1::I64),
        ResolvedLiteralSourceV1::String(_) => Some(DynamicOperatorValueClassV1::String),
        ResolvedLiteralSourceV1::Bool(_) => Some(DynamicOperatorValueClassV1::Bool),
        _ => None,
    }
}
