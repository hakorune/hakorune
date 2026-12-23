//! Physical Array ABI only. Source/Recipe selects operations and owns cleanup.
//! ArrayStateCell alone validates and commits; FaultFrame alone records failures.
use super::{Diagnostic, FaultFrame, Status};
use crate::plugin::with_array_box_direct;
use hakorune_runtime::boxes::array::{
    ArrayBox, ArrayPrimitiveWriteError, TypedArrayRuntimeContractError,
};
use hakorune_runtime::runtime::host_handles as handles;
use hakorune_runtime::typed_array_contract_spec::{ArrayElementContractSpec, ExactArrayElementType};
use std::{ffi::c_void, sync::Arc};

#[path = "fault_checked_array_owned.rs"]
pub(super) mod owned;

#[path = "fault_checked_array_carrier.rs"]
mod carrier;

const ELEMENT_I8: u32 = 1;
const ELEMENT_I16: u32 = 2;
const ELEMENT_I32: u32 = 3;
const ELEMENT_I64: u32 = 4;
const ELEMENT_U8: u32 = 5;
const ELEMENT_U16: u32 = 6;
const ELEMENT_U32: u32 = 7;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_CLAIM_CONFLICT_V1 as ARRAY_CLAIM_CONFLICT;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_EXISTING_ELEMENT_MISMATCH_V1 as ARRAY_EXISTING_ELEMENT_MISMATCH;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_APPEND_ELEMENT_MISMATCH_V1 as ARRAY_APPEND_ELEMENT_MISMATCH;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_SET_ELEMENT_MISMATCH_V1 as ARRAY_SET_ELEMENT_MISMATCH;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_SET_BOUNDS_V1 as ARRAY_SET_BOUNDS;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_INSERT_BOUNDS_V1 as ARRAY_INSERT_BOUNDS;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_ARRAY_INSERT_ELEMENT_MISMATCH_V1 as ARRAY_INSERT_ELEMENT_MISMATCH;
const TYPE_MISMATCH: i64 = 1;
const NEGATIVE_TO_UNSIGNED: i64 = 2;
const OUT_OF_RANGE: i64 = 3;

/// End for an independently source-proved unclaimed empty Array residence.
/// Validate/retire under its state gate, then release outside BOTH registries
/// and state guards. Runtime emptiness is not source ownership authority.
#[export_name = "nyash.array.checked_empty_end_v1"]
pub unsafe extern "C" fn end_empty(storage: *mut c_void, _site: u64, handle: i64) -> u32 {
    unsafe { end_residence(storage, handle, ArrayBox::retire_empty_residence) }
}

/// Separate source-selected Text-array End; never promotes arbitrary dynamic
/// payloads or primitive/owned slot contracts into releasable Text storage.
#[export_name = "nyash.array.checked_text_end_v1"]
pub unsafe extern "C" fn end_text(storage: *mut c_void, _site: u64, handle: i64) -> u32 {
    unsafe { end_residence(storage, handle, ArrayBox::retire_text_residence) }
}

unsafe fn end_residence(storage: *mut c_void, handle: i64,
    retire: fn(&ArrayBox) -> Result<(), hakorune_runtime::boxes::array::ArrayOwnedSlotError>) -> u32 {
    if let Err(status) = unsafe { admit(storage) } {
        return status as u32;
    }
    let Some(object) = u64::try_from(handle)
        .ok()
        .filter(|handle| *handle != 0)
        .and_then(handles::get)
    else {
        return Status::InvalidContract as u32;
    };
    let Some(array) = object.as_any().downcast_ref::<ArrayBox>() else {
        return Status::InvalidContract as u32;
    };
    if retire(array).is_err() {
        return Status::InvalidContract as u32;
    }
    // `get` lent an Arc after dropping the host-registry lock. The retirement
    // guard is gone too, so removal cannot re-enter either held guard.
    crate::nyrt_handle_release_h(handle);
    Status::Normal as u32
}

fn element_spec(tag: u32) -> Result<ArrayElementContractSpec, Status> {
    let element = match tag {
        ELEMENT_I8 => ExactArrayElementType::I8,
        ELEMENT_I16 => ExactArrayElementType::I16,
        ELEMENT_I32 => ExactArrayElementType::I32,
        ELEMENT_I64 => ExactArrayElementType::I64,
        ELEMENT_U8 => ExactArrayElementType::U8,
        ELEMENT_U16 => ExactArrayElementType::U16,
        ELEMENT_U32 => ExactArrayElementType::U32,
        _ => return Err(Status::InvalidContract),
    };
    Ok(ArrayElementContractSpec { element })
}

fn subtype(reason: &str) -> Result<i64, Status> {
    match reason {
        "runtime-type-mismatch" => Ok(TYPE_MISMATCH),
        "negative-to-unsigned" => Ok(NEGATIVE_TO_UNSIGNED),
        "out-of-range" => Ok(OUT_OF_RANGE),
        _ => Err(Status::InvalidContract),
    }
}

unsafe fn admit<'a>(storage: *mut c_void) -> Result<&'a mut FaultFrame, Status> {
    // SAFETY: caller supplies live storage, exclusively borrowed here.
    unsafe { FaultFrame::borrow_mut(storage) }
}

fn record(frame: &mut FaultFrame, diagnostic: Result<Diagnostic, Status>) -> u32 {
    match diagnostic {
        Ok(diagnostic) => frame.record_status(diagnostic),
        Err(status) => status as u32,
    }
}

fn claim_diagnostic(
    error: TypedArrayRuntimeContractError,
    site: u64,
    requested: u32,
) -> Result<Diagnostic, Status> {
    let (reason, details) = match error {
        TypedArrayRuntimeContractError::StateConflict => {
            (ARRAY_CLAIM_CONFLICT, [i64::from(requested), 0])
        }
        TypedArrayRuntimeContractError::ExistingElementMismatch { index, reason } => (
            ARRAY_EXISTING_ELEMENT_MISMATCH,
            [
                i64::try_from(index).map_err(|_| Status::InvalidContract)?,
                subtype(reason)?,
            ],
        ),
    };
    Ok(Diagnostic::new(reason, site, details))
}

/// Trusted synchronous pointers: live aligned frame, exclusive borrow and a
/// writable nonoverlapping out-slot. Null/header rejection is not pointer proof.
/// Only Normal publishes out. Fatal allocator termination is not returned Fault.
#[export_name = "nyash.array.checked_new_v1"]
pub unsafe extern "C" fn allocate(storage: *mut c_void, _site: u64, out: *mut i64) -> u32 {
    if out.is_null() {
        return Status::InvalidContract as u32;
    }
    if let Err(status) = unsafe { admit(storage) } {
        return status as u32;
    }
    let raw = handles::to_handle_arc(Arc::new(ArrayBox::new()));
    let handle = match i64::try_from(raw) {
        Ok(handle) if handle > 0 => handle,
        _ => {
            handles::drop_handle(raw);
            return Status::InvalidContract as u32;
        }
    };
    // SAFETY: validated nonnull out; remaining pointer validity is caller-owned.
    unsafe { out.write(handle) };
    Status::Normal as u32
}

/// A trusted UTF-8 slice in the immutable compiler ingress snapshot.
#[repr(C)]
pub struct ScriptArgumentUtf8 {
    pub data: *const u8,
    pub length: usize,
}

/// Whole Main argv materialization. Unpublished storage and String elements
/// remain local RAII values until the entire snapshot is built. Fatal allocation
/// termination is unchanged. Only Normal publishes out; no environment is read.
#[export_name = "nyash.array.checked_script_arguments_new_v1"]
pub unsafe extern "C" fn script_arguments(
    storage: *mut c_void,
    _site: u64,
    values: *const ScriptArgumentUtf8,
    count: usize,
    out: *mut i64,
) -> u32 {
    if out.is_null() || (count != 0 && values.is_null())
        || count > isize::MAX as usize / std::mem::size_of::<ScriptArgumentUtf8>()
    {
        return Status::InvalidContract as u32;
    }
    if let Err(status) = unsafe { admit(storage) } {
        return status as u32;
    }
    let values = if count == 0 { &[] } else {
        // SAFETY: trusted synchronous caller lends count aligned live slices.
        unsafe { std::slice::from_raw_parts(values, count) }
    };
    let array = ArrayBox::new();
    for value in values {
        if (value.length != 0 && value.data.is_null()) || value.length > isize::MAX as usize {
            return Status::InvalidContract as u32;
        }
        let bytes = if value.length == 0 { &[] } else {
            // SAFETY: each trusted slice remains live for this call.
            unsafe { std::slice::from_raw_parts(value.data, value.length) }
        };
        let Ok(text) = std::str::from_utf8(bytes) else {
            return Status::InvalidContract as u32;
        };
        if array.slot_append_box_raw(Box::new(hakorune_runtime::box_trait::StringBox::new(text))) < 0 {
            return Status::InvalidContract as u32;
        }
    }
    let raw = handles::to_handle_arc(Arc::new(array));
    let handle = match i64::try_from(raw) {
        Ok(handle) if handle > 0 => handle,
        _ => {
            handles::drop_handle(raw);
            return Status::InvalidContract as u32;
        }
    };
    // SAFETY: caller lends an exclusive writable nonoverlapping output slot.
    unsafe { out.write(handle) };
    Status::Normal as u32
}

/// Same trusted frame contract as allocate. The issued spec is a physical tag;
/// no source spelling lookup, storage inference or alternate backend selection.
#[export_name = "nyash.array.checked_claim_v1"]
pub unsafe extern "C" fn claim(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    element_tag: u32,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    let spec = match element_spec(element_tag) {
        Ok(spec) => spec,
        Err(status) => return status as u32,
    };
    match with_array_box_direct(handle, |array| array.claim_element_contract(spec)) {
        Some(Ok(())) => Status::Normal as u32,
        Some(Err(error)) => record(frame, claim_diagnostic(error, site, element_tag)),
        None => Status::InvalidContract as u32,
    }
}

fn append_result(
    frame: &mut FaultFrame,
    site: u64,
    result: Option<Result<usize, ArrayPrimitiveWriteError>>,
) -> u32 {
    match result {
        Some(Ok(_)) => Status::Normal as u32,
        Some(Err(ArrayPrimitiveWriteError::ElementContract { reason })) => record(
            frame,
            subtype(reason)
                .map(|kind| Diagnostic::new(ARRAY_APPEND_ELEMENT_MISMATCH, site, [kind, 0])),
        ),
        None
        | Some(Err(
            ArrayPrimitiveWriteError::InvalidIndex | ArrayPrimitiveWriteError::UnsupportedStorage,
        )) => Status::InvalidContract as u32,
    }
}

/// Explicit integer payload, never a handle-or-integer carrier. Same frame contract.
#[export_name = "nyash.array.checked_append_i64_v1"]
pub unsafe extern "C" fn append_i64(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    value: i64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    append_result(
        frame,
        site,
        with_array_box_direct(handle, |array| array.slot_append_i64_result(value)),
    )
}

/// Borrow a strict Text descriptor and retain an independent String value.
/// The source pair is never consumed. Receiver validation precedes Text decode;
/// the copied Text/lease read guard is gone before the Array mutation gate.
#[export_name = "nyash.array.checked_append_text_v1"]
pub unsafe extern "C" fn append_text(
    storage: *mut c_void, site: u64, handle: i64,
    value: *const super::checked_string::Operand,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    if with_array_box_direct(handle, |_| ()).is_none() { return Status::InvalidContract as u32; }
    let text = match unsafe { super::checked_string::text_operand(value) } {
        Ok(text) => text, Err(status) => return status as u32,
    };
    append_result(frame, site, with_array_box_direct(handle, |array|
        array.slot_append_box_result(Box::new(hakorune_runtime::box_trait::StringBox::new(text)))))
}

/// The Array's own copy of the value a live Dynamic result holds.
fn carrier_box(raw: u64) -> Option<Box<dyn hakorune_runtime::box_trait::NyashBox>> {
    use hakorune_runtime::box_trait::{BoolBox, IntegerBox, StringBox};
    use hakorune_runtime::boxes::NullBox;
    use hakorune_runtime::runtime::dynamic_invocation::{
        DynamicCarrierBorrowV1 as Borrow, DynamicCarrierTokenV1,
    };
    let borrowed = DynamicCarrierTokenV1::from_raw_v1(raw).and_then(|token| token.borrow_sync_v1());
    Some(match borrowed {
        Ok(Borrow::Text(text)) => Box::new(StringBox::new(text.as_str())),
        Ok(Borrow::Integer(value)) => Box::new(IntegerBox::new(value)),
        Ok(Borrow::Bool(value)) => Box::new(BoolBox::new(value)),
        Ok(Borrow::Float(value)) => Box::new(hakorune_runtime::boxes::FloatBox::new(value)),
        Ok(Borrow::Null) => Box::new(NullBox::new()),
        Ok(Borrow::Unsupported) | Err(_) => return None,
    })
}

/// Synchronously borrow the caller's result; the array owns its own value.
#[export_name = "nyash.array.checked_append_dynamic_v1"]
pub unsafe extern "C" fn append_dynamic(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    raw: u64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    let Some(value) = carrier_box(raw) else {
        return Status::InvalidContract as u32;
    };
    append_result(
        frame,
        site,
        with_array_box_direct(handle, |array| array.slot_append_box_result(value)),
    )
}

/// Bool uses exactly 0/1 on the wire. Same trusted frame contract.
#[export_name = "nyash.array.checked_append_bool_v1"]
pub unsafe extern "C" fn append_bool(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    value: u32,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    let value = match value {
        0 => false,
        1 => true,
        _ => return Status::InvalidContract as u32,
    };
    append_result(
        frame,
        site,
        with_array_box_direct(handle, |array| array.slot_append_bool_result(value)),
    )
}

/// Append a missing value; it keeps its own kind. Same frame contract.
#[export_name = "nyash.array.checked_append_null_v1"]
pub unsafe extern "C" fn append_null(storage: *mut c_void, site: u64, handle: i64) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    append_result(frame, site, with_array_box_direct(handle, |array|
        array.slot_append_box_result(Box::new(hakorune_runtime::boxes::NullBox::new()))))
}

/// Set a Bool (0/1 on the wire) at a checked index; index==length appends.
#[export_name = "nyash.array.checked_set_bool_v1"]
pub unsafe extern "C" fn set_bool(
    storage: *mut c_void, site: u64, handle: i64, index: i64, value: u32,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    let value = match value {
        0 => false,
        1 => true,
        _ => return Status::InvalidContract as u32,
    };
    indexed_write_result(frame, site, index,
        with_array_box_direct(handle, |array| array.slot_store_bool_result(index, value)),
        ARRAY_SET_BOUNDS, ARRAY_SET_ELEMENT_MISMATCH)
}

/// Set a Float at a checked index; the payload is the double itself.
#[export_name = "nyash.array.checked_set_f64_v1"]
pub unsafe extern "C" fn set_f64(
    storage: *mut c_void, site: u64, handle: i64, index: i64, value: f64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    indexed_write_result(frame, site, index,
        with_array_box_direct(handle, |array| array.slot_store_f64_result(index, value)),
        ARRAY_SET_BOUNDS, ARRAY_SET_ELEMENT_MISMATCH)
}

/// Set a missing value at a checked index.
#[export_name = "nyash.array.checked_set_null_v1"]
pub unsafe extern "C" fn set_null(storage: *mut c_void, site: u64, handle: i64, index: i64) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    indexed_write_result(frame, site, index,
        with_array_box_direct(handle, |array|
            array.slot_store_box_result(index, Box::new(hakorune_runtime::boxes::NullBox::new()))),
        ARRAY_SET_BOUNDS, ARRAY_SET_ELEMENT_MISMATCH)
}

/// F64 uses a double payload without integer conversion. Same frame contract.
#[export_name = "nyash.array.checked_append_f64_v1"]
pub unsafe extern "C" fn append_f64(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    value: f64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    append_result(
        frame,
        site,
        with_array_box_direct(handle, |array| array.slot_append_f64_result(value)),
    )
}

/// Checked i64 element store at a committed index. The index is payload,
/// never an out parameter; an out-of-range index is a recorded source Fault
/// and an element-contract mismatch keeps the subtype vocabulary of append.
#[export_name = "nyash.array.checked_set_i64_v1"]
pub unsafe extern "C" fn set_i64(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    index: i64,
    value: i64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    indexed_write_result(
        frame,
        site,
        index,
        with_array_box_direct(handle, |array| array.slot_store_i64_result(index, value)),
        ARRAY_SET_BOUNDS,
        ARRAY_SET_ELEMENT_MISMATCH,
    )
}

/// Set with a strict Text descriptor: borrowed, then stored as the Array's own
/// String. Same bounds and element-contract Faults as the integer Set.
#[export_name = "nyash.array.checked_set_text_v1"]
pub unsafe extern "C" fn set_text(
    storage: *mut c_void, site: u64, handle: i64, index: i64,
    value: *const super::checked_string::Operand,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    if with_array_box_direct(handle, |_| ()).is_none() { return Status::InvalidContract as u32; }
    let text = match unsafe { super::checked_string::text_operand(value) } {
        Ok(text) => text, Err(status) => return status as u32,
    };
    let value = Box::new(hakorune_runtime::box_trait::StringBox::new(text));
    indexed_write_result(frame, site, index,
        with_array_box_direct(handle, |array| array.slot_store_box_result(index, value)),
        ARRAY_SET_BOUNDS, ARRAY_SET_ELEMENT_MISMATCH)
}

/// Set from a live Dynamic result; the caller retains its End on all outcomes.
#[export_name = "nyash.array.checked_set_dynamic_v1"]
pub unsafe extern "C" fn set_dynamic(
    storage: *mut c_void, site: u64, handle: i64, index: i64, raw: u64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame, Err(status) => return status as u32,
    };
    let Some(value) = carrier_box(raw) else {
        return Status::InvalidContract as u32;
    };
    indexed_write_result(frame, site, index,
        with_array_box_direct(handle, |array| array.slot_store_box_result(index, value)),
        ARRAY_SET_BOUNDS, ARRAY_SET_ELEMENT_MISMATCH)
}

/// Insert a primitive integer at the supplied index. The same frame contract
/// applies as for Set. Success is Normal and the value is never decoded as a handle.
#[export_name = "nyash.array.checked_insert_i64_v1"]
pub unsafe extern "C" fn insert_i64(
    storage: *mut c_void,
    site: u64,
    handle: i64,
    index: i64,
    value: i64,
) -> u32 {
    let frame = match unsafe { admit(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    indexed_write_result(
        frame,
        site,
        index,
        with_array_box_direct(handle, |array| array.slot_insert_i64_result(index, value)),
        ARRAY_INSERT_BOUNDS,
        ARRAY_INSERT_ELEMENT_MISMATCH,
    )
}

fn indexed_write_result(
    frame: &mut FaultFrame,
    site: u64,
    index: i64,
    result: Option<Result<(), ArrayPrimitiveWriteError>>,
    bounds_reason: u32,
    mismatch_reason: u32,
) -> u32 {
    match result {
        Some(Ok(())) => Status::Normal as u32,
        Some(Err(ArrayPrimitiveWriteError::ElementContract { reason })) => record(
            frame,
            subtype(reason)
                .map(|kind| Diagnostic::new(mismatch_reason, site, [kind, 0])),
        ),
        Some(Err(ArrayPrimitiveWriteError::InvalidIndex)) => record(
            frame,
            Ok(Diagnostic::new(bounds_reason, site, [index, 0])),
        ),
        None | Some(Err(ArrayPrimitiveWriteError::UnsupportedStorage)) => {
            Status::InvalidContract as u32
        }
    }
}

#[cfg(test)]
#[path = "fault_checked_array_tests.rs"]
mod tests;
