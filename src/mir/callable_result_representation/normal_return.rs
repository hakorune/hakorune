//! Value and acquisition at a Normal return, independent of the original
//! prospective i64-argument obligations used by static preflight.
use crate::mir::resolved_semantics::{SourceExprSiteV1, SourceStmtSiteV1};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum NormalReturnValueV1 {
    I64,
    Bool,
    Null,
    /// A Text literal written at the `return` itself.
    TextLiteral,
    Borrowed,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NormalCarrierResultPlanV1(BTreeMap<SourceStmtSiteV1, NormalReturnValueV1>);

impl NormalCarrierResultPlanV1 {
    pub(crate) fn at(&self, site: &SourceStmtSiteV1) -> Option<NormalReturnValueV1> {
        self.0.get(site).copied()
    }

    pub(crate) fn borrows_every_exit_v1(&self) -> bool {
        self.0.values().all(|value| *value == NormalReturnValueV1::Borrowed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum NormalResultV1 {
    I64,
    Carrier(NormalCarrierResultPlanV1),
}

pub(super) fn combine_exits_v1(
    exits: &[(SourceStmtSiteV1, NormalReturnValueV1)],
) -> Option<NormalResultV1> {
    use NormalReturnValueV1::*;
    if !exits.is_empty() && exits.iter().all(|(_, value)| *value == I64) {
        return Some(NormalResultV1::I64);
    }
    // A carrier holds an original borrow, alone or with proven scalar values.
    if !exits.iter().any(|(_, value)| *value == Borrowed)
        || exits.iter().any(|(_, value)| *value == Unknown)
    {
        return None;
    }
    Some(NormalResultV1::Carrier(NormalCarrierResultPlanV1(
        exits.iter().cloned().collect(),
    )))
}

/// The original comparison which must have completed on the given Normal edge.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NormalIntegerComparisonV1 {
    pub(crate) formal: u32,
    pub(crate) site: SourceExprSiteV1,
}

pub(crate) type NormalIntegerBranchesV1 =
    BTreeMap<SourceStmtSiteV1, Vec<NormalIntegerComparisonV1>>;
