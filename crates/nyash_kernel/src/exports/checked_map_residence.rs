//! Private residences for source-authorized checked Map transfers.
//! Preparation observes identity only: rejecting an install drops this wrapper
//! without reclaiming the still-caller-owned payload. End consumes the attempt.
use super::typed_object::{DynamicFieldEndDescriptorV1, DynamicFieldStoredV1, DynamicFieldValueV1};
use super::typed_object_store_backend::{
    reclaim_checked_indexed, validate_checked_indexed_identity, CheckedStorageError,
    TypedObjectStoreBackend,
};
use hakorune_runtime::boxes::map_box::checked::{
    CanonicalMapResidence, CheckedMapPayload, MapEndContext, MapEndError, MapResidenceIdentity,
};

struct IndexedResidence {
    handle: i64,
    type_id: i64,
    end: Option<&'static DynamicFieldEndDescriptorV1>,
}

/// No public numeric-handle constructor. Callers must retain the same source
/// obligation until install Normal; physical identity checking is not ownership.
pub(super) fn prepare(
    profile: TypedObjectStoreBackend,
    handle: i64,
    type_id: i64,
    end: Option<&'static DynamicFieldEndDescriptorV1>,
) -> Result<CheckedMapPayload, CheckedStorageError> {
    if profile != TypedObjectStoreBackend::SafeMutex {
        return Err(CheckedStorageError::ProfileMismatch);
    }
    validate_checked_indexed_identity(profile, handle, type_id)?;
    Ok(CheckedMapPayload::Residence(Box::new(IndexedResidence {
        handle,
        type_id,
        end,
    })))
}

impl CanonicalMapResidence for IndexedResidence {
    fn identity(&self) -> Option<MapResidenceIdentity> {
        Some(MapResidenceIdentity::Indexed { handle: self.handle, type_id: self.type_id })
    }

    fn end(self: Box<Self>, context: &mut MapEndContext<'_>) {
        if let Some(descriptor) = self.end {
            let Some((frame, site)) = context.runtime() else {
                context.record(MapEndError::InvalidContract);
                return;
            };
            let stored = DynamicFieldStoredV1::Published {
                value: DynamicFieldValueV1 {
                    kind: 5,
                    reserved: 0,
                    value: self.handle,
                    token: 0,
                },
                end: Some(descriptor),
            };
            match unsafe { stored.end(frame, site) } {
                0 => {}
                1 => context.record(MapEndError::RecordedFault),
                _ => context.record(MapEndError::InvalidContract),
            }
            return;
        }
        if let Err(error) = reclaim_checked_indexed(
            TypedObjectStoreBackend::SafeMutex,
            self.handle,
            self.type_id,
        )
        .map_err(|error| match error {
            CheckedStorageError::ProfileMismatch => MapEndError::ProfileMismatch,
            CheckedStorageError::AllocationOrStorageUnavailable => MapEndError::StorageUnavailable,
            CheckedStorageError::InvalidLayout | CheckedStorageError::ObjectOrFieldMismatch => {
                MapEndError::InvalidIdentity
            }
        }) {
            context.record(error);
        }
    }
}

struct CountedMapResidence {
    value: i64,
    type_id: i64,
    end: unsafe extern "C" fn(*mut std::ffi::c_void, i64, u64) -> u32,
}

pub(super) fn prepare_counted_map(
    value: i64,
    type_id: i64,
    end: unsafe extern "C" fn(*mut std::ffi::c_void, i64, u64) -> u32,
) -> Result<CheckedMapPayload, CheckedStorageError> {
    if value <= 0 {
        return Err(CheckedStorageError::ObjectOrFieldMismatch);
    }
    // The published caller proves provenance and a live share. This wrapper's
    // Drop leaves that share with the caller if the checked install fails.
    let layout = std::alloc::Layout::new::<CountedMapResidence>();
    let allocation = unsafe { std::alloc::alloc(layout) }.cast::<CountedMapResidence>();
    if allocation.is_null() {
        return Err(CheckedStorageError::AllocationOrStorageUnavailable);
    }
    let residence = unsafe {
        allocation.write(CountedMapResidence { value, type_id, end });
        Box::from_raw(allocation)
    };
    Ok(CheckedMapPayload::Residence(residence))
}

impl CanonicalMapResidence for CountedMapResidence {
    fn identity(&self) -> Option<MapResidenceIdentity> {
        Some(MapResidenceIdentity::CountedMap { value: self.value, type_id: self.type_id })
    }

    fn end(self: Box<Self>, context: &mut MapEndContext<'_>) {
        let Some((frame, site)) = context.runtime() else {
            context.record(MapEndError::InvalidContract);
            return;
        };
        use hakorune_runtime::abi::fault_abi_v1::{NYRT_FAULT_FAULT_V1, NYRT_FAULT_NORMAL_V1};
        match unsafe { (self.end)(frame, self.value, site) } {
            NYRT_FAULT_NORMAL_V1 => {}
            NYRT_FAULT_FAULT_V1 => context.record(MapEndError::RecordedFault),
            _ => context.record(MapEndError::InvalidContract),
        }
    }
}

#[cfg(test)]
#[path = "checked_map_residence_tests.rs"]
mod tests;
