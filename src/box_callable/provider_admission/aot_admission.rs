//! Owned symbolic AOT admission, before object generation and link.

use hakorune_runtime::abi::text_scan_aot_export_facts::{
    TextScanAotEntryIdV1, TextScanCallAbiFactV1, TextScanLeaseCapabilityV1, TextScanValueLaneV1,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextScanEntryContractV1 {
    entry: TextScanAotEntryIdV1,
    symbol: &'static str,
    arity: u32,
    receiver_lane: TextScanValueLaneV1,
    argument_lanes: &'static [TextScanValueLaneV1],
    result_lane: TextScanValueLaneV1,
    lease: TextScanLeaseCapabilityV1,
    call_abi: TextScanCallAbiFactV1,
}

impl TextScanEntryContractV1 {
    #[cfg(test)]
    pub(super) const fn from_fact(
        entry: TextScanAotEntryIdV1,
        symbol: &'static str,
        arity: u32,
        receiver_lane: TextScanValueLaneV1,
        argument_lanes: &'static [TextScanValueLaneV1],
        result_lane: TextScanValueLaneV1,
        lease: TextScanLeaseCapabilityV1,
        call_abi: TextScanCallAbiFactV1,
    ) -> Self {
        Self {
            entry,
            symbol,
            arity,
            receiver_lane,
            argument_lanes,
            result_lane,
            lease,
            call_abi,
        }
    }

    pub(crate) const fn entry(self) -> TextScanAotEntryIdV1 {
        self.entry
    }

    pub(crate) const fn symbol(self) -> &'static str {
        self.symbol
    }

    pub(crate) const fn arity(self) -> u32 {
        self.arity
    }

    pub(crate) const fn receiver_lane(self) -> TextScanValueLaneV1 {
        self.receiver_lane
    }

    pub(crate) const fn argument_lanes(self) -> &'static [TextScanValueLaneV1] {
        self.argument_lanes
    }

    pub(crate) const fn result_lane(self) -> TextScanValueLaneV1 {
        self.result_lane
    }

    pub(crate) const fn lease(self) -> TextScanLeaseCapabilityV1 {
        self.lease
    }

    pub(crate) const fn call_abi(self) -> TextScanCallAbiFactV1 {
        self.call_abi
    }
}
