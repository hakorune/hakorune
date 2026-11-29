use crate::mir::BasicBlockId;

use super::site_plan::{CheckedCallOutLeaseSlotIdV1, CheckedCallOutSiteIdV1};

/// A physical End position observed in the completed function.  The selected
/// cohort expects three of these facts; their placement remains lifecycle
/// evidence, not a new cleanup authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CheckedCallOutEndCensusV1 {
    site_id: CheckedCallOutSiteIdV1,
    lease_slot: CheckedCallOutLeaseSlotIdV1,
    block: BasicBlockId,
    instruction_index: usize,
}

impl CheckedCallOutEndCensusV1 {
    #[cfg(test)]
    pub(crate) const fn from_test(
        site_id: CheckedCallOutSiteIdV1,
        lease_slot: CheckedCallOutLeaseSlotIdV1,
        block: BasicBlockId,
        instruction_index: usize,
    ) -> Self {
        Self {
            site_id,
            lease_slot,
            block,
            instruction_index,
        }
    }

    pub(crate) const fn site_id(self) -> CheckedCallOutSiteIdV1 {
        self.site_id
    }
    pub(crate) const fn lease_slot(self) -> CheckedCallOutLeaseSlotIdV1 {
        self.lease_slot
    }
    pub(crate) const fn block(self) -> BasicBlockId {
        self.block
    }
    pub(crate) const fn instruction_index(self) -> usize {
        self.instruction_index
    }
}
