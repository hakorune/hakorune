//! Physical append-only ownership state. Source/final owners authorize its use;
//! neither a numeric handle nor this descriptor establishes source ownership.
use super::{ArrayBox, ArrayStorage};
use crate::abi::fault_abi_v1::{
    NYRT_ARRAY_OWNED_PROFILE_COUNTED_ARRAY_V1, NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1,
    NYRT_ARRAY_OWNED_PROFILE_INDEXED_SAFE_MUTEX_V1,
    NYRT_ARRAY_OWNED_PROFILE_INDEXED_SINGLE_THREAD_V1,
};
use std::thread::{self, ThreadId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayOwnedSlotDescriptor {
    pub identity: usize,
    pub profile: u32,
    pub type_id: i64,
    pub end_address: usize,
    pub nullable: bool,
}

/// Independent profile for opaque Dynamic carriers. Its identity is the
/// immutable physical descriptor address; it cannot be confused with an
/// object End thunk or a Text-copy residence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayCarrierSlotDescriptor {
    pub identity: usize,
}

impl ArrayCarrierSlotDescriptor {
    pub fn new(identity: usize) -> Self {
        Self { identity }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayOwnedSlotError {
    InvalidContract,
    ReservationFailed,
}

#[derive(Debug, PartialEq, Eq)]
enum Phase {
    Live,
    Ending,
    Ended,
}

/// A counted slot consumes one share of a box, so equal addresses may repeat
/// and the residence stays on the thread which claimed it.
fn counted_profile(profile: u32) -> bool {
    matches!(profile, NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1 | NYRT_ARRAY_OWNED_PROFILE_COUNTED_ARRAY_V1)
}

pub(super) struct ArrayOwnedObjectStorage {
    // Live/Ending always have a real child contract. None is terminal-only.
    descriptor: Option<ArrayOwnedSlotDescriptor>,
    owner_thread: Option<ThreadId>,
    slots: Vec<i64>,
    phase: Phase,
}

pub(super) struct ArrayDynamicCarrierStorage {
    descriptor: Option<ArrayCarrierSlotDescriptor>,
    owner_identity: usize,
    slots: Vec<u64>,
    phase: Phase,
}

/// One exclusive storage representation with disjoint, typed profiles.
/// Generic Array operations reject the outer variant; each profile's claim,
/// append and End methods still validate its own descriptor type.
pub(super) enum ArrayOwnedSlots {
    Object(ArrayOwnedObjectStorage),
    DynamicCarrier(ArrayDynamicCarrierStorage),
}

impl ArrayOwnedSlots {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Object(slots) => slots.len(),
            Self::DynamicCarrier(slots) => slots.slots.len(),
        }
    }

    pub(super) fn capacity(&self) -> usize {
        match self {
            Self::Object(slots) => slots.capacity(),
            Self::DynamicCarrier(slots) => slots.slots.capacity(),
        }
    }
}

impl ArrayOwnedObjectStorage {
    pub(super) fn len(&self) -> usize {
        self.slots.len()
    }
    pub(super) fn capacity(&self) -> usize {
        self.slots.capacity()
    }
    fn admit(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
        phase: Phase,
    ) -> Result<(), ArrayOwnedSlotError> {
        if self.phase != phase
            || self.descriptor != Some(descriptor)
            || self.owner_thread.is_some_and(|owner| owner != thread::current().id())
        {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        Ok(())
    }
}

impl ArrayBox {
    /// Consume a source-proved unclaimed empty residence under the SAME gate.
    /// This physical check grants no source ownership or content/End contract.
    pub fn retire_empty_residence(&self) -> Result<(), ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        if state.element_contract.is_some()
            || !matches!(&state.storage, ArrayStorage::Boxed(items) if items.is_empty())
        {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        // Reuse the existing terminal representation, never a fabricated live
        // child descriptor. All claimed and compatibility mutations stay closed.
        state.storage = ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(ArrayOwnedObjectStorage {
            descriptor: None,
            owner_thread: None,
            slots: Vec::new(),
            phase: Phase::Ended,
        }));
        Ok(())
    }

    /// Retire a source-selected Text-value residence. Canonical String values
    /// own copies, not caller leases or callback-bearing object Homes.
    pub fn retire_text_residence(&self) -> Result<(), ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        if state.element_contract.is_some() || !match &state.storage {
            ArrayStorage::Boxed(items) => items.iter().all(|value|
                value.as_any().is::<crate::box_trait::StringBox>()),
            ArrayStorage::Text(_) => true,
            _ => false,
        } {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        let contents = std::mem::replace(&mut state.storage,
            ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(ArrayOwnedObjectStorage {
                descriptor: None, owner_thread: None, slots: Vec::new(), phase: Phase::Ended,
            })));
        drop(state);
        // Release detached Text storage outside the state gate.
        drop(contents);
        Ok(())
    }

    /// Only an empty, uncontracted builtin Array may receive this representation.
    pub fn claim_owned_slots(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
    ) -> Result<(), ArrayOwnedSlotError> {
        if descriptor.identity == 0
            || descriptor.end_address == 0
            || !(counted_profile(descriptor.profile)
                || matches!(descriptor.profile,
                    NYRT_ARRAY_OWNED_PROFILE_INDEXED_SAFE_MUTEX_V1
                        | NYRT_ARRAY_OWNED_PROFILE_INDEXED_SINGLE_THREAD_V1))
            || descriptor.type_id <= 0
        {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        let mut state = self.items.state.write();
        if state.element_contract.is_some() {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        match &state.storage {
            ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(slots)) => return slots.admit(descriptor, Phase::Live),
            ArrayStorage::Boxed(items) if items.is_empty() => {}
            _ => return Err(ArrayOwnedSlotError::InvalidContract),
        }
        state.storage = ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(ArrayOwnedObjectStorage {
            descriptor: Some(descriptor),
            owner_thread: counted_profile(descriptor.profile)
                .then(|| thread::current().id()),
            slots: Vec::new(),
            phase: Phase::Live,
        }));
        Ok(())
    }

    /// Normal is the single transfer point. Returned failure changes no slot.
    /// The ABI caller validates the candidate's physical identity beforehand.
    pub fn append_owned_slot(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
        candidate: i64,
    ) -> Result<usize, ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(slots)) = &mut state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        slots.admit(descriptor, Phase::Live)?;
        // Indexed ownership is affine. A counted slot instead consumes a
        // separately verified share, so equal addresses may occur in multiple slots.
        let valid = if candidate == 0 {
            descriptor.nullable
        } else if counted_profile(descriptor.profile) {
            candidate > 0
        } else {
            candidate < 0 && !slots.slots.contains(&candidate)
        };
        if !valid {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        slots
            .slots
            .try_reserve(1)
            .map_err(|_| ArrayOwnedSlotError::ReservationFailed)?;
        slots.slots.push(candidate);
        Ok(slots.slots.len())
    }

    /// A borrowed numeric identity, never a boxed clone, retain or new Home.
    pub fn borrow_owned_slot(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
        index: i64,
    ) -> Result<i64, ArrayOwnedSlotError> {
        let state = self.items.state.read();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(slots)) = &state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        slots.admit(descriptor, Phase::Live)?;
        Ok(usize::try_from(index)
            .ok()
            .and_then(|index| slots.slots.get(index))
            .copied()
            .unwrap_or(0))
    }

    /// Return the detached obligations to the ABI caller. It must leave the
    /// host registry closure before invoking any child End callback.
    pub fn detach_owned_slots_for_end(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
    ) -> Result<Vec<i64>, ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(slots)) = &mut state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        slots.admit(descriptor, Phase::Live)?;
        slots.phase = Phase::Ending;
        Ok(std::mem::take(&mut slots.slots))
    }

    pub fn finish_owned_slots_end(
        &self,
        descriptor: ArrayOwnedSlotDescriptor,
    ) -> Result<(), ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::Object(slots)) = &mut state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        slots.admit(descriptor, Phase::Ending)?;
        if !slots.slots.is_empty() {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        slots.phase = Phase::Ended;
        Ok(())
    }

    /// Claim a source-selected carrier profile on the same empty residence.
    /// No child Home is created.
    pub fn claim_dynamic_carrier_slots(
        &self,
        descriptor: ArrayCarrierSlotDescriptor,
    ) -> Result<(), ArrayOwnedSlotError> {
        if descriptor.identity == 0 {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        let mut state = self.items.state.write();
        if state.element_contract.is_some() {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        match &state.storage {
            ArrayStorage::OwnedSlots(ArrayOwnedSlots::DynamicCarrier(slots)) => {
                if slots.descriptor == Some(descriptor) && slots.phase == Phase::Live {
                    return Ok(());
                }
                return Err(ArrayOwnedSlotError::InvalidContract);
            }
            ArrayStorage::Boxed(items) if items.is_empty() => {}
            _ => return Err(ArrayOwnedSlotError::InvalidContract),
        }
        state.storage = ArrayStorage::OwnedSlots(ArrayOwnedSlots::DynamicCarrier(
            ArrayDynamicCarrierStorage {
                descriptor: Some(descriptor),
                owner_identity: std::sync::Arc::as_ptr(&self.items) as usize,
                slots: Vec::new(),
                phase: Phase::Live,
            },
        ));
        Ok(())
    }

    /// Detach carrier obligations under the Array gate. The caller runs
    /// Dynamic End outside both Array storage and host-registry locks.
    pub fn detach_dynamic_carriers_for_end(
        &self,
        descriptor: ArrayCarrierSlotDescriptor,
    ) -> Result<(usize, Vec<u64>), ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::DynamicCarrier(slots)) = &mut state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        if slots.phase != Phase::Live || slots.descriptor != Some(descriptor) {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        slots.phase = Phase::Ending;
        Ok((slots.owner_identity, std::mem::take(&mut slots.slots)))
    }

    /// Complete End after every detached carrier has been attempted.
    pub fn finish_dynamic_carriers_end(
        &self,
        descriptor: ArrayCarrierSlotDescriptor,
    ) -> Result<(), ArrayOwnedSlotError> {
        let mut state = self.items.state.write();
        let ArrayStorage::OwnedSlots(ArrayOwnedSlots::DynamicCarrier(slots)) = &mut state.storage else {
            return Err(ArrayOwnedSlotError::InvalidContract);
        };
        if slots.descriptor != Some(descriptor) || slots.phase != Phase::Ending || !slots.slots.is_empty() {
            return Err(ArrayOwnedSlotError::InvalidContract);
        }
        slots.phase = Phase::Ended;
        Ok(())
    }
}
