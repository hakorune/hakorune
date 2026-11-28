//! Canonical physical `main/0` identity, independent from Raw publication.

use crate::mir::builder::module_draft_collector::FunctionDraftKeyV1;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir) struct CanonicalNormalMainEntryTargetV1 {
    key: FunctionDraftKeyV1,
    symbol: Box<str>,
    arity: usize,
    _seal: CanonicalNormalMainEntryTargetSealV1,
}

#[derive(Debug, PartialEq, Eq)]
struct CanonicalNormalMainEntryTargetSealV1;

impl CanonicalNormalMainEntryTargetV1 {
    pub(in crate::mir) fn symbol(&self) -> &str {
        &self.symbol
    }

    pub(in crate::mir) const fn arity(&self) -> usize {
        self.arity
    }

    pub(in crate::mir) fn is_main(&self) -> bool {
        self.key == FunctionDraftKeyV1::Main
    }

}
