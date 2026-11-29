//! IDs carried by CheckedCallOut MIR transport and its backend projection.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckedCallOutSiteIdV1(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct CheckedCallOutOutcomeSlotIdV1(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckedCallOutLeaseSlotIdV1(u32);

macro_rules! checked_callout_id_api {
    ($id:ident) => {
        impl $id {
            /// Decode an ID carried by the neutral MIR transport.  This is
            /// parsing, not a new semantic/physical issuer.
            pub(crate) const fn from_wire(value: u32) -> Self {
                Self(value)
            }

            #[cfg(test)]
            pub(crate) const fn from_test(value: u32) -> Self {
                Self(value)
            }

            pub(crate) const fn as_u32(self) -> u32 {
                self.0
            }
        }
    };
}

checked_callout_id_api!(CheckedCallOutSiteIdV1);
checked_callout_id_api!(CheckedCallOutOutcomeSlotIdV1);
checked_callout_id_api!(CheckedCallOutLeaseSlotIdV1);

/// The only Normal result shapes admitted by the bounded TextScan cohort.
/// Fault never carries a result or lease slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckedCallOutNormalShapeV1 {
    EndAuthorizedHandle {
        lease_slot: CheckedCallOutLeaseSlotIdV1,
    },
    ImmediateI64,
}
