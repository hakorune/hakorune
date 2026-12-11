//! Trusted opaque Map ABI. No host publication and no semantic ownership issuance.
//! Pointers name initialized, aligned, nonoverlapping storage with synchronous
//! access. Init additionally requires fresh storage; foreign pointers are UB.
use hakorune_runtime::abi::fault_abi_v1::{NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1, NYRT_FAULT_REASON_IDENTITY_MISMATCH_V1};
use super::{Diagnostic, FaultFrame, Status};
use crate::exports::{
    checked_map_residence,
    typed_object_store_backend::{self as store, CheckedStorageError, TypedObjectStoreBackend},
};
use hakorune_runtime::boxes::{
    map_box::checked::{
        BorrowedMapArrayResidence, CheckedMap, CheckedMapArrayLengthRead, CheckedMapArrayReadError,
        CheckedMapError, CheckedMapI64Read, CheckedMapPayload, CheckedMapTextViewRead,
        MapEndContext, MapEndError,
    },
    map_key_domain::MapKeyDomain,
};
use std::{ffi::c_void, mem::size_of, sync::Mutex};
#[path = "fault_checked_map_counted.rs"]
mod counted;
#[path = "fault_checked_map_reads.rs"]
mod reads;
pub(super) use reads::{has, borrow_indexed, keys};
#[path = "fault_checked_map_storage.rs"]
pub(in crate::exports::fault) mod storage;
use storage::*;
pub(super) use storage::{
    KeyStorage, MapStorage, MapView, MapViewStorage, OutcomeStorage, TextView, TextViewStorage,
};

const _: () = {
    assert!(size_of::<MapStorage>() >= size_of::<MapViewStorage>());
    assert!(size_of::<MapStorage>() >= size_of::<TextViewStorage>());
};

unsafe fn failed(ptr: *mut c_void, site: u64, reason: u32) -> u32 {
    // Called only after callbacks/borrowed operation state have ended.
    unsafe { super::record_static(ptr, reason, site, 0, 0) }
}
fn root_reason(error: CheckedMapError) -> Option<u32> {
    match error {
        CheckedMapError::StorageUnavailable
        | CheckedMapError::CapacityUnavailable
        | CheckedMapError::OrderExhausted => Some(NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1),
        _ => None,
    }
}
// The caller has validated the frame and lends it until all synchronous Ends
// return. Record synthetic failures immediately; callbacks already recorded theirs.
unsafe fn record_end_error(ptr: *mut c_void, site: u64, error: MapEndError) -> bool {
    let frame = unsafe { &mut *ptr.cast::<FaultFrame>() };
    if !frame.valid() {
        return false;
    }
    match error {
        MapEndError::RecordedFault => frame.primary_present == 1,
        MapEndError::InvalidContract => false,
        _ => frame
            .record(Diagnostic::new(
                if error == MapEndError::StorageUnavailable {
                    NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1
                } else {
                    NYRT_FAULT_REASON_IDENTITY_MISMATCH_V1
                },
                site,
                [0; 2],
            ))
            .is_ok(),
    }
}
unsafe fn end_context<'frame>(ptr: *mut c_void, site: u64) -> MapEndContext<'frame> {
    unsafe {
        MapEndContext::from_runtime(
            std::ptr::NonNull::new_unchecked(ptr),
            site,
            record_end_error,
        )
    }
}
fn end_status(context: &MapEndContext<'_>) -> u32 {
    if context.invalid_contract() {
        Status::InvalidContract as u32
    } else if context.report().first.is_some() {
        Status::Fault as u32
    } else {
        Status::Normal as u32
    }
}

#[export_name = "nyash.map.checked_new_v1"]
pub unsafe extern "C" fn allocate(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    ptr: *mut c_void,
) -> u32 {
    if !separate(&[
        (frame as usize, size_of::<FaultFrame>()),
        (ptr as usize, size_of::<MapStorage>()),
    ]) || unsafe { FaultFrame::borrow(frame) }.is_err()
        || profile != 1
        || store::check_indexed_profile(TypedObjectStoreBackend::SafeMutex).is_err()
    {
        return Status::InvalidContract as u32;
    }
    let map = match unsafe { admit::<CheckedMap>(ptr, MAP_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    match map.acquire() {
        Ok(()) => Status::Normal as u32,
        Err(error) => match root_reason(error) {
            Some(r) => unsafe { failed(frame, site, r) },
            None => Status::InvalidContract as u32,
        },
    }
}
#[export_name = "nyash.map.key_prepare_utf8_v1"]
pub unsafe extern "C" fn key_prepare(
    frame: *mut c_void,
    site: u64,
    ptr: *mut c_void,
    bytes: *const u8,
    len: usize,
) -> u32 {
    if len > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (ptr as usize, size_of::<KeyStorage>()),
            (bytes as usize, len),
        ])
        || unsafe { FaultFrame::borrow(frame) }.is_err()
    {
        return Status::InvalidContract as u32;
    }
    let key = match unsafe { admit::<Mutex<KeyState>>(ptr, KEY_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let mut key = match key.lock() {
        Ok(v) => v,
        Err(_) => return Status::InvalidContract as u32,
    };
    if !matches!(*key, KeyState::Empty) {
        return Status::InvalidContract as u32;
    }
    let bytes = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let text = match std::str::from_utf8(bytes) {
        Ok(v) => v,
        Err(_) => return Status::InvalidContract as u32,
    };
    match MapKeyDomain::try_from_text(text) {
        Ok(value) => {
            *key = KeyState::Ready(value);
            Status::Normal as u32
        }
        Err(_) => {
            drop(key);
            unsafe { failed(frame, site, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1) }
        }
    }
}
#[export_name = "nyash.map.checked_install_indexed_v1"]
pub unsafe extern "C" fn install(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    handle: i64,
    type_id: i64,
    out_ptr: *mut c_void,
) -> u32 {
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            checked_map_residence::prepare(
                TypedObjectStoreBackend::SafeMutex,
                handle,
                type_id,
                None,
            )
        })
    }
}

/// Same commit protocol, with the source-selected complete End retained intact.
/// The immutable descriptor remains valid for every installed lifetime.
#[export_name = "nyash.map.checked_install_indexed_end_v1"]
pub unsafe extern "C" fn install_with_end(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    handle: i64,
    type_id: i64,
    descriptor: *const crate::exports::typed_object::DynamicFieldEndDescriptorV1,
    out_ptr: *mut c_void,
) -> u32 {
    if descriptor.is_null()
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (map_ptr as usize, size_of::<MapStorage>()),
            (key_ptr as usize, size_of::<KeyStorage>()),
            (out_ptr as usize, size_of::<OutcomeStorage>()),
            (
                descriptor as usize,
                size_of::<crate::exports::typed_object::DynamicFieldEndDescriptorV1>(),
            ),
        ])
        || (descriptor as usize)
            % std::mem::align_of::<crate::exports::typed_object::DynamicFieldEndDescriptorV1>()
            != 0
    {
        return Status::InvalidContract as u32;
    }
    let descriptor = unsafe { &*descriptor };
    if descriptor.profile != profile
        || descriptor.kind != 5
        || descriptor.type_id != type_id
        || descriptor.end.is_none()
    {
        return Status::InvalidContract as u32;
    }
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            checked_map_residence::prepare(
                TypedObjectStoreBackend::SafeMutex,
                handle,
                type_id,
                Some(descriptor),
            )
        })
    }
}

// Checked Map value ABI kinds, not object storage tags or source capabilities.
const MAP_VALUE_I64: u32 = 1;
const MAP_VALUE_BOOL: u32 = 2;
const MAP_VALUE_BORROWED_HANDLE: u32 = 3;
// Scalar-read outcome reasons (mirrored in include/nyrt_fault_v1.h).
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_NON_SCALAR_READ_V1 as MAP_GET_NON_SCALAR_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_ARRAY_MISSING_V1 as MAP_ARRAY_MISSING_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_ARRAY_BOUNDS_V1 as MAP_ARRAY_BOUNDS_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_ARRAY_NON_ARRAY_V1 as MAP_ARRAY_NON_ARRAY_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_ARRAY_NON_MAP_V1 as MAP_ARRAY_NON_MAP_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_TEXT_MISSING_V1 as MAP_TEXT_MISSING_REASON;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_MAP_TEXT_NON_TEXT_V1 as MAP_TEXT_NON_TEXT_REASON;
#[export_name = "nyash.map.checked_install_value_v1"]
pub unsafe extern "C" fn install_value(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    kind: u32,
    payload: i64,
    out_ptr: *mut c_void,
) -> u32 {
    let value = match (kind, payload) {
        (MAP_VALUE_I64, value) => CheckedMapPayload::I64(value),
        (MAP_VALUE_BOOL, 0 | 1) => CheckedMapPayload::Bool(payload == 1),
        (MAP_VALUE_BORROWED_HANDLE, value) => CheckedMapPayload::BorrowedHandle(value),
        _ => return Status::InvalidContract as u32,
    };
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            Ok(value)
        })
    }
}

/// Owned UTF-8 entry payload. The bytes are caller-supplied read-only input
/// validated before the commit protocol — never a shared or interned handle.
#[export_name = "nyash.map.checked_install_text_v1"]
pub unsafe extern "C" fn install_text(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    bytes: *const u8,
    len: usize,
    out_ptr: *mut c_void,
) -> u32 {
    if len > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (map_ptr as usize, size_of::<MapStorage>()),
            (key_ptr as usize, size_of::<KeyStorage>()),
            (out_ptr as usize, size_of::<OutcomeStorage>()),
            (bytes as usize, len),
        ])
    {
        return Status::InvalidContract as u32;
    }
    let slice = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let text = match std::str::from_utf8(slice) {
        Ok(text) => text,
        Err(_) => return Status::InvalidContract as u32,
    };
    let value = CheckedMapPayload::Text(text.into());
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            Ok(value)
        })
    }
}

/// Owned empty-array entry payload. No caller operand and no allocation:
/// the installed marker carries the `[]` meaning, and entry end is
/// trivially complete.
#[export_name = "nyash.map.checked_install_empty_array_v1"]
pub unsafe extern "C" fn install_empty_array(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    out_ptr: *mut c_void,
) -> u32 {
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            Ok(CheckedMapPayload::EmptyArray)
        })
    }
}

/// Install a checked Array whose elements borrow caller-owned MapLocal roots.
/// The element pointer array is read only during this call; the resulting
/// residence never ends the child Maps, because the caller owns their cleanup.
#[export_name = "nyash.map.checked_install_borrowed_array_v1"]
pub unsafe extern "C" fn install_borrowed_array(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    elements_ptr: *const *mut c_void,
    len: usize,
    out_ptr: *mut c_void,
) -> u32 {
    let Some(bytes) = len.checked_mul(size_of::<*mut c_void>()) else {
        return Status::InvalidContract as u32;
    };
    if len == 0
        || len > isize::MAX as usize
        || bytes > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (map_ptr as usize, size_of::<MapStorage>()),
            (key_ptr as usize, size_of::<KeyStorage>()),
            (out_ptr as usize, size_of::<OutcomeStorage>()),
            (elements_ptr as usize, bytes),
        ])
        || unsafe { FaultFrame::borrow(frame) }.is_err()
        || profile != 1
        || store::check_indexed_profile(TypedObjectStoreBackend::SafeMutex).is_err()
    {
        return Status::InvalidContract as u32;
    }
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            let raw = std::slice::from_raw_parts(elements_ptr, len);
            let mut elements = Vec::new();
            elements
                .try_reserve(len)
                .map_err(|_| CheckedStorageError::AllocationOrStorageUnavailable)?;
            for child_ptr in raw {
                let child = admit::<CheckedMap>(*child_ptr, MAP_TAG)
                    .map_err(|_| CheckedStorageError::ObjectOrFieldMismatch)?;
                child
                    .require_live()
                    .map_err(|_| CheckedStorageError::ObjectOrFieldMismatch)?;
                elements.push(child as *const CheckedMap);
            }
            let residence = BorrowedMapArrayResidence::try_from_elements(elements)
                .map_err(|_| CheckedStorageError::AllocationOrStorageUnavailable)?;
            Ok(CheckedMapPayload::Array(Box::new(residence)))
        })
    }
}

// Preflight precedes key consumption; candidate preparation follows it. All
// installs use this commit/outcome protocol, preserving indexed fault order.
unsafe fn install_candidate(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    out_ptr: *mut c_void,
    prepare: impl FnOnce() -> Result<CheckedMapPayload, CheckedStorageError>,
) -> u32 {
    if !separate(&[
        (frame as usize, size_of::<FaultFrame>()),
        (map_ptr as usize, size_of::<MapStorage>()),
        (key_ptr as usize, size_of::<KeyStorage>()),
        (out_ptr as usize, size_of::<OutcomeStorage>()),
    ]) || unsafe { FaultFrame::borrow(frame) }.is_err()
        || profile != 1
        || store::check_indexed_profile(TypedObjectStoreBackend::SafeMutex).is_err()
    {
        return Status::InvalidContract as u32;
    }
    let map = match unsafe { admit::<CheckedMap>(map_ptr, MAP_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    if map.require_live().is_err() {
        return Status::InvalidContract as u32;
    }
    let outcome = match unsafe { admit::<Mutex<OutcomeState>>(out_ptr, OUT_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let mut outcome = match outcome.lock() {
        Ok(v) => v,
        Err(_) => return Status::InvalidContract as u32,
    };
    if !matches!(*outcome, OutcomeState::Unissued) {
        return Status::InvalidContract as u32;
    }
    let key = {
        let key = match unsafe { admit::<Mutex<KeyState>>(key_ptr, KEY_TAG) } {
            Ok(v) => v,
            Err(s) => return s as u32,
        };
        let mut key = match key.lock() {
            Ok(v) => v,
            Err(_) => return Status::InvalidContract as u32,
        };
        if !matches!(*key, KeyState::Ready(_)) {
            return Status::InvalidContract as u32;
        }
        match std::mem::replace(&mut *key, KeyState::Consumed) {
            KeyState::Ready(v) => v,
            _ => unreachable!(),
        }
    };
    let candidate = match prepare() {
        Ok(value) => value,
        Err(error) => {
            drop(outcome);
            let reason = match error {
                CheckedStorageError::AllocationOrStorageUnavailable => NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1,
                _ => NYRT_FAULT_REASON_IDENTITY_MISMATCH_V1,
            };
            return unsafe { failed(frame, site, reason) };
        }
    };
    match map.install(key, candidate) {
        Ok(old) => {
            *outcome = OutcomeState::Ready(old);
            Status::Normal as u32
        }
        Err(error) => {
            drop(outcome);
            match root_reason(error.error) {
                Some(reason) => unsafe { failed(frame, site, reason) },
                None => Status::InvalidContract as u32,
            }
        }
    }
}

/// Detach the entry at one decoded Text key into an initialized, unissued
/// outcome. A missing key still publishes an (empty) Ready outcome so the caller
/// owes exactly one `outcome_end`; ending it later never restores the entry.
/// Nothing is written on Fault or InvalidContract.
pub(super) unsafe fn delete(
    frame: *mut c_void, profile: u32, site: u64, map_ptr: *mut c_void,
    bytes: *const u8, len: usize, out_ptr: *mut c_void,
) -> u32 {
    if profile != 1 || len > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (map_ptr as usize, size_of::<MapStorage>()),
            (bytes as usize, len),
            (out_ptr as usize, size_of::<OutcomeStorage>()),
        ])
        || unsafe { FaultFrame::borrow(frame) }.is_err()
        || store::check_indexed_profile(TypedObjectStoreBackend::SafeMutex).is_err()
    {
        return Status::InvalidContract as u32;
    }
    let map = match unsafe { admit::<CheckedMap>(map_ptr, MAP_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    if map.require_live().is_err() {
        return Status::InvalidContract as u32;
    }
    let outcome = match unsafe { admit::<Mutex<OutcomeState>>(out_ptr, OUT_TAG) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let mut outcome = match outcome.lock() {
        Ok(v) => v,
        Err(_) => return Status::InvalidContract as u32,
    };
    if !matches!(*outcome, OutcomeState::Unissued) {
        return Status::InvalidContract as u32;
    }
    let slice = if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(bytes, len) } };
    let text = match std::str::from_utf8(slice) {
        Ok(text) => text,
        Err(_) => return Status::InvalidContract as u32,
    };
    let key = match MapKeyDomain::try_from_text(text) {
        Ok(key) => key,
        Err(_) => {
            drop(outcome);
            return unsafe { failed(frame, site, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1) };
        }
    };
    match map.detach(&key) {
        Ok(old) => {
            *outcome = OutcomeState::Ready(old);
            Status::Normal as u32
        }
        Err(error) => {
            drop(outcome);
            match root_reason(error) {
                Some(reason) => unsafe { failed(frame, site, reason) },
                None => Status::InvalidContract as u32,
            }
        }
    }
}

fn array_read_reason(error: CheckedMapArrayReadError) -> Option<u32> {
    match error {
        CheckedMapArrayReadError::Missing => Some(MAP_ARRAY_MISSING_REASON),
        CheckedMapArrayReadError::Bounds => Some(MAP_ARRAY_BOUNDS_REASON),
        CheckedMapArrayReadError::NonArray => Some(MAP_ARRAY_NON_ARRAY_REASON),
        CheckedMapArrayReadError::NonMap => Some(MAP_ARRAY_NON_MAP_REASON),
        CheckedMapArrayReadError::StorageUnavailable => Some(NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1),
        CheckedMapArrayReadError::InvalidState => None,
    }
}

/// Borrow one nested Map from a checked Array. The descriptor owns no Map or
/// Array root; it only records the parent and child pointers for the next
/// synchronous MapGetText call.
#[export_name = "nyash.map.checked_array_index_map_v1"]
pub unsafe extern "C" fn array_index_map(
    frame: *mut c_void,
    site: u64,
    map_ptr: *mut c_void,
    bytes: *const u8,
    len: usize,
    index: i64,
    view_ptr: *mut c_void,
) -> u32 {
    if len > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (map_ptr as usize, size_of::<MapStorage>()),
            (view_ptr as usize, size_of::<MapViewStorage>()),
            (bytes as usize, len),
        ])
        || unsafe { FaultFrame::borrow(frame) }.is_err()
    {
        return Status::InvalidContract as u32;
    }
    let map = match unsafe { admit::<CheckedMap>(map_ptr, MAP_TAG) } {
        Ok(value) => value,
        Err(status) => return status as u32,
    };
    if map.require_live().is_err() {
        return Status::InvalidContract as u32;
    }
    let slice = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let text = match std::str::from_utf8(slice) {
        Ok(text) => text,
        Err(_) => return Status::InvalidContract as u32,
    };
    let key = match MapKeyDomain::try_from_text(text) {
        Ok(key) => key,
        Err(_) => return unsafe { failed(frame, site, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1) },
    };
    let child = match map.read_array_map(&key, index) {
        Ok(view) => view.borrowed_map_ptr(),
        Err(error) => match array_read_reason(error) {
            Some(reason) => return unsafe { failed(frame, site, reason) },
            None => return Status::InvalidContract as u32,
        },
    };
    if child.is_null() {
        return Status::InvalidContract as u32;
    }
    unsafe {
        init(
            view_ptr,
            VIEW_TAG,
            MapView {
                state: VIEW_LIVE,
                reserved: 0,
                parent_map: map_ptr,
                child_map: child,
            },
        )
    }
}

/// Consume a borrowed MapView and expose a borrowed UTF-8 slice. Missing and
/// non-Text entries are source Faults; Normal writes only the fresh TextView
/// output slot, and no operation retains a mutable borrow after return.
#[export_name = "nyash.map.checked_get_text_v1"]
pub unsafe extern "C" fn get_text(
    frame: *mut c_void,
    site: u64,
    view_ptr: *mut c_void,
    bytes: *const u8,
    len: usize,
    out_ptr: *mut c_void,
) -> u32 {
    if len > isize::MAX as usize
        || !separate(&[
            (frame as usize, size_of::<FaultFrame>()),
            (view_ptr as usize, size_of::<MapViewStorage>()),
            (out_ptr as usize, size_of::<TextViewStorage>()),
            (bytes as usize, len),
        ])
        || unsafe { FaultFrame::borrow(frame) }.is_err()
    {
        return Status::InvalidContract as u32;
    }
    let view = match unsafe { admit_mut::<MapView>(view_ptr, VIEW_TAG) } {
        Ok(value) => value,
        Err(status) => return status as u32,
    };
    if view.state != VIEW_LIVE || view.parent_map.is_null() || view.child_map.is_null() {
        return Status::InvalidContract as u32;
    }
    let parent = match unsafe { admit::<CheckedMap>(view.parent_map, MAP_TAG) } {
        Ok(value) => value,
        Err(status) => return status as u32,
    };
    if parent.require_live().is_err() {
        return Status::InvalidContract as u32;
    }
    view.state = VIEW_CONSUMED;
    let slice = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let text = match std::str::from_utf8(slice) {
        Ok(text) => text,
        Err(_) => return Status::InvalidContract as u32,
    };
    let key = match MapKeyDomain::try_from_text(text) {
        Ok(key) => key,
        Err(_) => return unsafe { failed(frame, site, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1) },
    };
    let child = unsafe { &*view.child_map };
    if child.require_live().is_err() {
        return Status::InvalidContract as u32;
    }
    let (bytes, len) = match child.read_text_view(&key) {
        Ok(CheckedMapTextViewRead::Value { bytes, len }) => (bytes, len),
        Ok(CheckedMapTextViewRead::Missing) => {
            return unsafe { failed(frame, site, MAP_TEXT_MISSING_REASON) }
        }
        Ok(CheckedMapTextViewRead::NonText) => {
            return unsafe { failed(frame, site, MAP_TEXT_NON_TEXT_REASON) }
        }
        Err(CheckedMapError::StorageUnavailable) => return unsafe { failed(frame, site, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1) },
        Err(CheckedMapError::InvalidState) => return Status::InvalidContract as u32,
        Err(CheckedMapError::CapacityUnavailable)
        | Err(CheckedMapError::OrderExhausted)
        | Err(CheckedMapError::ProjectionUnavailable) => return Status::InvalidContract as u32,
    };
    unsafe {
        init(
            out_ptr,
            TEXT_VIEW_TAG,
            TextView {
                state: VIEW_LIVE,
                reserved: 0,
                bytes,
                len,
            },
        )
    }
}

#[export_name = "nyash.map.outcome_end_v1"]
pub unsafe extern "C" fn outcome_end(frame: *mut c_void, site: u64, ptr: *mut c_void) -> u32 {
    if !separate(&[
        (frame as usize, size_of::<FaultFrame>()),
        (ptr as usize, size_of::<OutcomeStorage>()),
    ]) || unsafe { FaultFrame::borrow(frame) }.is_err()
    {
        return Status::InvalidContract as u32;
    }
    let old = {
        let outcome = match unsafe { admit::<Mutex<OutcomeState>>(ptr, OUT_TAG) } {
            Ok(v) => v,
            Err(s) => return s as u32,
        };
        let mut outcome = match outcome.lock() {
            Ok(v) => v,
            Err(_) => return Status::InvalidContract as u32,
        };
        if !matches!(*outcome, OutcomeState::Ready(_)) {
            return Status::InvalidContract as u32;
        }
        match std::mem::replace(&mut *outcome, OutcomeState::Consumed) {
            OutcomeState::Ready(v) => v,
            _ => unreachable!(),
        }
    };
    let mut context = unsafe { end_context(frame, site) };
    let _ = old.end(&mut context);
    end_status(&context)
}

#[export_name = "nyash.map.checked_end_v1"]
pub unsafe extern "C" fn map_end(frame: *mut c_void, site: u64, ptr: *mut c_void) -> u32 {
    if !separate(&[
        (frame as usize, size_of::<FaultFrame>()),
        (ptr as usize, size_of::<MapStorage>()),
    ]) || unsafe { FaultFrame::borrow(frame) }.is_err()
    {
        return Status::InvalidContract as u32;
    }
    let mut context = unsafe { end_context(frame, site) };
    let result = {
        let map = match unsafe { admit::<CheckedMap>(ptr, MAP_TAG) } {
            Ok(v) => v,
            Err(s) => return s as u32,
        };
        map.end(&mut context)
    };
    match result {
        Ok(_) => end_status(&context),
        Err(_) => Status::InvalidContract as u32,
    }
}

#[cfg(test)]
#[path = "fault_checked_map_tests.rs"]
mod tests;
