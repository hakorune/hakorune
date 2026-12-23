//! Checked expression String ABI. The compiler owns source permissions and the
//! Normal/Fault acquisition order; the existing lease owner owns exact End.
use hakorune_runtime::abi::fault_abi_v1::{
    NYRT_DYNAMIC_TAG_NULL_V1, NYRT_DYNAMIC_TAG_F64_V1,
    NYRT_DYNAMIC_TAG_I64_V1,
    NYRT_DYNAMIC_TAG_BOOL_V1,
    NYRT_DYNAMIC_TAG_HANDLE_V1,
};
use super::{Diagnostic, FaultFrame, Status};
use hakorune_runtime::runtime::dynamic_invocation::{
    self as invocation, DynamicCarrierBorrowV1, DynamicCarrierTextBorrowV1, DynamicCarrierTokenV1,
};
use hakorune_runtime::runtime::dynamic_v2_lease as lease;
use hakorune_runtime::boxes::string_ops;
use std::{ffi::c_void, io::Write, num::NonZeroU64};

use hakorune_runtime::abi::fault_abi_v1::NYRT_STRING_STATIC_TEXT_V1 as STATIC_TEXT;
use hakorune_runtime::abi::fault_abi_v1::NYRT_STRING_OWNED_TEXT_V1 as OWNED_TEXT;
use hakorune_runtime::abi::fault_abi_v1::NYRT_STRING_NORMAL_INTEGER_V1 as NORMAL_INTEGER;
use hakorune_runtime::abi::fault_abi_v1::NYRT_STRING_TAGGED_DYNAMIC_V1 as TAGGED_DYNAMIC;
use hakorune_runtime::abi::fault_abi_v1::NYRT_STRING_DYNAMIC_CARRIER_V1 as DYNAMIC_CARRIER;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_STRING_WRITE_FAILED_V1 as WRITE_FAILED;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_STRING_ALLOCATION_FAILED_V1 as ALLOCATION_FAILED;
use hakorune_runtime::abi::fault_abi_v1::NYRT_FAULT_REASON_STRING_TYPE_ERROR_V1 as TYPE_ERROR;

/// Borrow-only operand descriptor. Inactive fields must be zero. Static bytes
/// are valid UTF-8 and remain live throughout the synchronous call.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Operand {
    pub kind: u32,
    pub reserved: u32,
    pub bytes: *const u8,
    pub len: usize,
    pub handle: u64,
    pub token: u64,
    pub integer: i64,
}

impl Operand {
    pub(super) fn borrow_carrier(token: u64) -> Self {
        Self { kind: DYNAMIC_CARRIER, reserved: 0, bytes: std::ptr::null(),
            len: 0, handle: 0, token, integer: 0 }
    }
}

/// Two scalar wire words, never an ordinary reusable Object handle.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OwnedText {
    pub handle: u64,
    pub token: u64,
}

fn fault(frame: &mut FaultFrame, site: u64, reason: u32) -> u32 {
    frame.record_status(Diagnostic::new(reason, site, [0; 2]))
}

pub(super) fn comparison_type_error(frame: &mut FaultFrame, site: u64) -> u32 {
    fault(frame, site, TYPE_ERROR)
}

unsafe fn operand<'a>(value: *const Operand) -> Result<&'a Operand, Status> {
    unsafe { operand_with_max_tag(value, NYRT_DYNAMIC_TAG_HANDLE_V1) }
}

unsafe fn operand_with_max_tag<'a>(value: *const Operand, max_tag: u32) -> Result<&'a Operand, Status> {
    if value.is_null() || !value.is_aligned() {
        return Err(Status::InvalidContract);
    }
    let value = unsafe { &*value };
    // F64 sits above the typed-store borrow, which `max_tag` keeps out.
    if (value.kind == TAGGED_DYNAMIC && value.reserved > max_tag
            && value.reserved != NYRT_DYNAMIC_TAG_F64_V1)
        || (value.kind != TAGGED_DYNAMIC && value.reserved != 0) {
        return Err(Status::InvalidContract);
    }
    Ok(value)
}

enum IntegerOperandFailure { TypeError, InvalidContract }

/// Decode only the exact signed Integer carrier. The Dynamic tag remains
/// authoritative: payload shape never upgrades another source type to I64.
unsafe fn integer_operand(value: *const Operand) -> Result<i64, IntegerOperandFailure> {
    let value = unsafe { operand(value) }.map_err(|_| IntegerOperandFailure::InvalidContract)?;
    let no_bytes = value.bytes.is_null() && value.len == 0;
    if value.kind == NORMAL_INTEGER {
        return if no_bytes && value.handle == 0 && value.token == 0 {
            Ok(value.integer)
        } else {
            Err(IntegerOperandFailure::InvalidContract)
        };
    }
    if value.kind != TAGGED_DYNAMIC || !no_bytes || value.handle != 0 || value.token != 0 {
        return Err(IntegerOperandFailure::TypeError);
    }
    tagged_integer(value.reserved, value.integer as u64)
}

fn tagged_integer(tag: u32, payload: u64) -> Result<i64, IntegerOperandFailure> {
    match tag {
        NYRT_DYNAMIC_TAG_I64_V1 => Ok(payload as i64),
        NYRT_DYNAMIC_TAG_NULL_V1 if payload == 0 => Err(IntegerOperandFailure::TypeError),
        NYRT_DYNAMIC_TAG_BOOL_V1 if payload <= 1 => Err(IntegerOperandFailure::TypeError),
        NYRT_DYNAMIC_TAG_HANDLE_V1 if payload != 0 => Err(IntegerOperandFailure::TypeError),
        NYRT_DYNAMIC_TAG_F64_V1 => Err(IntegerOperandFailure::TypeError),
        _ => Err(IntegerOperandFailure::InvalidContract),
    }
}

unsafe fn borrowed_tagged_integer(tag: u32, payload: u64) -> Result<i64, IntegerOperandFailure> {
    match tag {
        super::checked_dynamic::BORROWED_TEXT_TAG => {
            unsafe { validate_text_operand(payload as *const Operand) }
                .map_err(|_| IntegerOperandFailure::InvalidContract)?;
            Err(IntegerOperandFailure::TypeError)
        }
        super::checked_program_dispatch::TYPED_STORE_BORROW if (payload as i64) < 0 => {
            Err(IntegerOperandFailure::TypeError)
        }
        _ => tagged_integer(tag, payload),
    }
}

/// Read the original V4 borrowed formal, without consuming it. The C caller
/// validates the descriptor lifetime and supplies the operation's diagnostic site.
#[export_name = "nyash.dynamic.checked_borrowed_integer_v1"]
pub unsafe extern "C" fn borrowed_integer_payload(
    storage: *mut c_void,
    site: u64,
    tag: u32,
    payload: u64,
    out: *mut i64,
) -> u32 {
    if out.is_null() || !out.is_aligned() {
        return Status::InvalidContract as u32;
    }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } {
        Ok(frame) => frame,
        Err(status) => return status as u32,
    };
    match unsafe { borrowed_tagged_integer(tag, payload) } {
        Ok(value) => {
            unsafe { out.write(value) };
            Status::Normal as u32
        }
        Err(IntegerOperandFailure::TypeError) => comparison_type_error(frame, site),
        Err(IntegerOperandFailure::InvalidContract) => Status::InvalidContract as u32,
    }
}

enum DynamicDisplayFailure { TypeError, InvalidContract }

/// Decode one borrowed original tag/payload pair. The wire tag is not inferred
/// from the payload's MIR type; only tag 3 consults the Box handle registry.
unsafe fn dynamic_text(value: &Operand) -> Result<String, DynamicDisplayFailure> {
    use hakorune_runtime::runtime::semantics::{display_string_add_value, StringAddDisplayValue as DisplayValue};
    let no_bytes = value.bytes.is_null() && value.len == 0;
    if value.kind != TAGGED_DYNAMIC || !no_bytes || value.handle != 0 || value.token != 0 {
        return Err(DynamicDisplayFailure::InvalidContract);
    }
    let displayed = match value.reserved {
        NYRT_DYNAMIC_TAG_NULL_V1 if value.integer == 0 => return Err(DynamicDisplayFailure::TypeError),
        NYRT_DYNAMIC_TAG_I64_V1 => display_string_add_value(DisplayValue::Integer(value.integer)),
        NYRT_DYNAMIC_TAG_BOOL_V1 if value.integer == 0 || value.integer == 1 =>
            display_string_add_value(DisplayValue::Bool(value.integer == 1)),
        NYRT_DYNAMIC_TAG_F64_V1 =>
            display_string_add_value(DisplayValue::Float(f64::from_bits(value.integer as u64))),
        NYRT_DYNAMIC_TAG_HANDLE_V1 => {
            if value.integer == 0 { return Err(DynamicDisplayFailure::InvalidContract); }
            if hakorune_runtime::runtime::weak_handles::is_weak_handle(value.integer) {
                let Some(weak) = hakorune_runtime::runtime::weak_handles::get_weak(value.integer) else {
                    return Err(DynamicDisplayFailure::InvalidContract);
                };
                display_string_add_value(DisplayValue::WeakBox { usable_target: weak.upgrade().is_some() })
            } else {
                let Some(object) = hakorune_runtime::runtime::host_handles::get(value.integer as u64) else {
                    return Err(DynamicDisplayFailure::InvalidContract);
                };
                display_string_add_value(DisplayValue::BoxRef(object.as_ref()))
            }
        }
        _ => return Err(DynamicDisplayFailure::InvalidContract),
    };
    displayed.map_err(|_| DynamicDisplayFailure::TypeError)
}

/// Copy each borrowed operand in its own scope: publishing or ending while a
/// registry text callback holds its read lock would deadlock. No Box stringify.
unsafe fn text(value: &Operand) -> Result<String, Status> {
    let no_bytes = value.bytes.is_null() && value.len == 0;
    if value.kind == NORMAL_INTEGER && no_bytes && value.handle == 0 && value.token == 0 {
        return Ok(value.integer.to_string());
    }
    unsafe { text_operand(value) }
}

/// Print's text for one borrowed value. A carrier keeps its kind: it is read by
/// one borrow and shown by the runtime display table, missing as `null`. Any
/// other carrier payload is refused before output: `None` for a live value with
/// no display, such as an Array. `text()` stays Text-only.
unsafe fn display(value: &Operand) -> Result<Option<String>, Status> {
    // A Bool or Float scalar arrives as the tagged spelling the String Add already uses.
    if value.kind == TAGGED_DYNAMIC
        && matches!(value.reserved, NYRT_DYNAMIC_TAG_BOOL_V1 | NYRT_DYNAMIC_TAG_F64_V1) {
        return unsafe { dynamic_text(value) }.map(Some).map_err(|_| Status::InvalidContract);
    }
    if value.kind != DYNAMIC_CARRIER {
        return unsafe { text(value) }.map(Some);
    }
    use hakorune_runtime::runtime::semantics::{display_string_add_value, StringAddDisplayValue};
    use DynamicCarrierBorrowV1 as Borrow;
    let token = dynamic_carrier(value).map_err(|_| Status::InvalidContract)?;
    let shown = match token.borrow_sync_v1() {
        Ok(Borrow::Null) => return Ok(Some("null".to_owned())),
        Ok(Borrow::Text(text)) => return Ok(Some(text.as_str().to_owned())),
        Ok(Borrow::Integer(value)) => StringAddDisplayValue::Integer(value),
        Ok(Borrow::Bool(value)) => StringAddDisplayValue::Bool(value),
        Ok(Borrow::Float(value)) => StringAddDisplayValue::Float(value),
        Ok(Borrow::Unsupported) => return Ok(None),
        Err(_) => return Err(Status::InvalidContract),
    };
    display_string_add_value(shown).map(Some).map_err(|_| Status::InvalidContract)
}

pub(super) unsafe fn text_operand(value: *const Operand) -> Result<String, Status> {
    unsafe { with_text_operands([Some(value)], |[text]| text.unwrap_or_default().to_owned()) }
}

/// Every successful acquisition, including full/empty slices, is independent.
unsafe fn publish(frame: &mut FaultFrame, site: u64, result: String, out: *mut OwnedText) -> u32 {
    let owned = match lease::publish_end_authorized_text(result) {
        Ok(v) => v,
        Err(_) => return fault(frame, site, ALLOCATION_FAILED),
    };
    unsafe { out.write(OwnedText { handle: owned.handle(), token: owned.token().get() }) };
    Status::Normal as u32
}

/// Exact Text comparison. The wire opcode preserves the original comparison;
/// malformed descriptors/opcodes never publish a result or consume a lease.
#[export_name = "nyash.string.checked_compare_v1"]
pub unsafe extern "C" fn compare(storage: *mut c_void, site: u64, op: u32,
    left: *const Operand, right: *const Operand, out: *mut i64) -> u32 {
    if out.is_null() || !out.is_aligned() || op > 5 { return Status::InvalidContract as u32; }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } { Ok(v) => v, Err(s) => return s as u32 };
    let left = match unsafe { comparable(left) } { Ok(v) => v, Err(status) => return status };
    let right = match unsafe { comparable(right) } { Ok(v) => v, Err(status) => return status };
    if matches!(left, Comparable::Float) || matches!(right, Comparable::Float) {
        return fault(frame, site, TYPE_ERROR);
    }
    let both_null = matches!((&left, &right), (Comparable::Null, Comparable::Null));
    let descriptors = [left.text_descriptor(), right.text_descriptor()];
    // Two carriers outside the finite kinds contradict the source proof:
    // their equality is not decided here.
    if op < 2 && matches!((&left, &right), (Comparable::Unsupported, Comparable::Unsupported)) {
        return Status::InvalidContract as u32;
    }
    let same_scalar = matches!((&left, &right),
        (Comparable::Scalar(left), Comparable::Scalar(right)) if left == right);
    let result = unsafe { with_text_operands(descriptors.each_ref().map(|value|
        value.as_ref().map(std::ptr::from_ref)), |[left, right]| match (left, right) {
            (Some(left), Some(right)) => Some(compare_text_value(op, left, right)),
            _ if op < 2 => Some(i64::from((both_null || same_scalar) == (op == 0))),
            _ => None,
        }) };
    match result {
        Ok(Some(result)) => { unsafe { out.write(result) }; Status::Normal as u32 }
        Ok(None) => fault(frame, site, TYPE_ERROR),
        Err(status) => status as u32,
    }
}

/// Separate valid non-Text payloads from null without assigning them Text equality.
enum Comparable {
    Text(Operand),
    Null,
    /// An Integer or Bool carrier, equal only to the same kind and value.
    Scalar((bool, i64)),
    /// A carrier of any other kind.
    Unsupported,
    /// Float comparison is not implemented on this route yet (types.md 4).
    Float,
    Other,
}
impl Comparable {
    fn text_descriptor(&self) -> Option<Operand> {
        match self {
            Self::Text(value) => Some(*value),
            Self::Null | Self::Scalar(_) | Self::Float | Self::Unsupported | Self::Other => None,
        }
    }
}

/// One descriptor/token decoder for every opaque String carrier consumer.
fn dynamic_carrier(value: &Operand) -> Result<hakorune_runtime::runtime::dynamic_invocation::DynamicCarrierTokenV1, u32> {
    if value.kind != DYNAMIC_CARRIER || !value.bytes.is_null() || value.len != 0
        || value.handle != 0 || value.integer != 0 || value.token == 0 || value.reserved != 0 {
        return Err(Status::InvalidContract as u32);
    }
    hakorune_runtime::runtime::dynamic_invocation::DynamicCarrierTokenV1::from_raw_v1(value.token)
        .map_err(|_| Status::InvalidContract as u32)
}

/// Decode both operands before applying an operator. Invalid transport is never
/// a language TypeError, and a valid non-Text payload need not Fault for equality.
unsafe fn comparable(value: *const Operand) -> Result<Comparable, u32> {
    let descriptor = unsafe { operand_with_max_tag(value, super::checked_program_dispatch::TYPED_STORE_BORROW) }
        .map_err(|status| status as u32)?;
    if descriptor.kind == TAGGED_DYNAMIC {
        let invalid = Status::InvalidContract as u32;
        if !descriptor.bytes.is_null() || descriptor.len != 0 || descriptor.handle != 0 || descriptor.token != 0
            || descriptor.reserved == super::checked_dynamic::BORROWED_TEXT_TAG
        {
            // The C emitter unwraps tag 4 into an exact Text descriptor.
            return Err(invalid);
        }
        match unsafe { borrowed_tagged_integer(descriptor.reserved, descriptor.integer as u64) } {
            Err(IntegerOperandFailure::InvalidContract) => return Err(invalid),
            Err(IntegerOperandFailure::TypeError) if descriptor.reserved == NYRT_DYNAMIC_TAG_NULL_V1 => return Ok(Comparable::Null),
            _ => {}
        }
        if descriptor.reserved == NYRT_DYNAMIC_TAG_F64_V1 {
            return Ok(Comparable::Float);
        }
        if descriptor.reserved == NYRT_DYNAMIC_TAG_HANDLE_V1 {
            let handle = descriptor.integer as u64;
            let live = if hakorune_runtime::runtime::weak_handles::is_weak_handle(descriptor.integer) {
                hakorune_runtime::runtime::weak_handles::get_weak(descriptor.integer).is_some()
            } else {
                hakorune_runtime::runtime::host_handles::get(handle).is_some()
            };
            if !live { return Err(invalid); }
        }
        return Ok(Comparable::Other);
    }
    if descriptor.kind != DYNAMIC_CARRIER {
        if !matches!(descriptor.kind, STATIC_TEXT | OWNED_TEXT) { return Err(Status::InvalidContract as u32); }
        return Ok(Comparable::Text(*descriptor));
    }
    let carrier = dynamic_carrier(descriptor)?;
    match carrier.borrow_sync_v1() {
        Ok(DynamicCarrierBorrowV1::Null) => Ok(Comparable::Null),
        Ok(DynamicCarrierBorrowV1::Text(_)) => Ok(Comparable::Text(*descriptor)),
        Ok(DynamicCarrierBorrowV1::Integer(value)) => Ok(Comparable::Scalar((false, value))),
        Ok(DynamicCarrierBorrowV1::Bool(value)) => Ok(Comparable::Scalar((true, value.into()))),
        Ok(DynamicCarrierBorrowV1::Float(_)) => Ok(Comparable::Float),
        Ok(DynamicCarrierBorrowV1::Unsupported) => Ok(Comparable::Unsupported),
        Err(_) => Err(Status::InvalidContract as u32),
    }
}

/// Validate one or two Text descriptors, then borrow all leased texts at once.
/// Arrays avoid allocation; no registry/lease callback is nested or reentered.
unsafe fn with_text_operands<const N: usize, R>(
    values: [Option<*const Operand>; N],
    callback: impl FnOnce([Option<&str>; N]) -> R,
) -> Result<R, Status> {
    let mut literals = [None; N];
    let mut pairs = [None; N];
    let mut carriers: [Option<DynamicCarrierTextBorrowV1>; N] = [const { None }; N];
    for (i, value) in values.into_iter().enumerate() {
        let Some(value) = value else { continue; };
        let value = unsafe { operand(value) }?;
        match value.kind {
            STATIC_TEXT if value.handle == 0 && value.token == 0 && value.integer == 0 => {
                if value.len > isize::MAX as usize || (value.len != 0 && value.bytes.is_null()) {
                    return Err(Status::InvalidContract);
                }
                let bytes = if value.len == 0 { &[] } else {
                    unsafe { std::slice::from_raw_parts(value.bytes, value.len) }
                };
                literals[i] = Some(std::str::from_utf8(bytes).map_err(|_| Status::InvalidContract)?);
            }
            OWNED_TEXT if value.bytes.is_null() && value.len == 0 && value.integer == 0 => {
                pairs[i] = Some((value.handle, NonZeroU64::new(value.token).ok_or(Status::InvalidContract)?));
            }
            DYNAMIC_CARRIER => {
                let token = dynamic_carrier(value).map_err(|_| Status::InvalidContract)?;
                let Ok(DynamicCarrierBorrowV1::Text(text)) = token.borrow_sync_v1() else {
                    return Err(Status::InvalidContract);
                };
                carriers[i] = Some(text);
            }
            _ => return Err(Status::InvalidContract),
        }
    }
    let borrowed = std::array::from_fn(|i| carriers[i].as_ref().map(|v| v.as_str()).or(literals[i]));
    if pairs.iter().all(Option::is_none) {
        return Ok(callback(borrowed));
    }
    lease::with_end_authorized_texts(pairs, |texts| {
        callback(std::array::from_fn(|i| texts[i].or(borrowed[i])))
    }).map_err(|_| Status::InvalidContract)
}

/// Check the borrowed descriptor without a copy or a lease across the call.
pub(super) unsafe fn validate_text_operand(value: *const Operand) -> Result<(), Status> {
    unsafe { with_text_operands([Some(value)], |_| ()) }
}

/// A Dynamic invocation can forward the original live carrier. The
/// provider's owned representation of a direct String descriptor is separate
/// from the zero-copy carrier loan.
pub(super) unsafe fn dynamic_borrowed_text(
    value: *const Operand,
) -> Result<hakorune_runtime::runtime::dynamic_invocation::DynamicInvocationValueV1, Status> {
    use hakorune_runtime::runtime::dynamic_invocation::DynamicInvocationValueV1 as Dynamic;
    let descriptor = unsafe { operand(value) }?;
    if descriptor.kind == DYNAMIC_CARRIER {
        let token = dynamic_carrier(descriptor).map_err(|_| Status::InvalidContract)?;
        unsafe { validate_text_operand(value) }?;
        return Ok(Dynamic::Carrier(token));
    }
    let text = unsafe { snapshot_borrowed_text(value) }?.ok_or(Status::InvalidContract)?;
    Ok(Dynamic::Object(std::sync::Arc::new(hakorune_runtime::box_trait::StringBox::new(text))))
}

/// Copy a live Text descriptor while its original lease still protects its bytes.
pub(super) unsafe fn snapshot_borrowed_text(
    value: *const Operand,
) -> Result<Option<String>, Status> {
    unsafe {
        with_text_operands([Some(value)], |[text]| {
            let text = text.ok_or(Status::InvalidContract)?;
            let mut owned = String::new();
            if owned.try_reserve(text.len()).is_err() {
                return Ok(None);
            }
            owned.push_str(text);
            Ok(Some(owned))
        })
    }?
}

/// Count a live Text borrow without allocation or a language Fault frame.
/// Invalid descriptors leave the caller's output unchanged.
#[export_name = "nyash.string.code_point_count_v1"]
pub unsafe extern "C" fn code_point_count(value: *const Operand, out: *mut i64) -> u32 {
    if out.is_null() || !out.is_aligned() { return Status::InvalidContract as u32; }
    let count = unsafe { with_text_operands([Some(value)], |[text]| text.map(string_ops::code_point_count)) };
    let Some(count) = count.ok().flatten().and_then(|count| i64::try_from(count).ok()) else {
        return Status::InvalidContract as u32;
    };
    unsafe { out.write(count) }; // Both identity guards have been released.
    Status::Normal as u32
}

/// Search two exact live Text borrows without copies, acquisition or a Fault.
#[export_name = "nyash.string.code_point_index_of_v1"]
pub unsafe extern "C" fn code_point_index_of(
    value: *const Operand, needle: *const Operand, out: *mut i64,
) -> u32 {
    unsafe { read_text_pair_i64(value, needle, out, |value, needle|
        string_ops::index_of(value, needle, None)) }
}

/// Borrow only; an empty needle returns the clamped code-point start.
#[export_name = "nyash.string.code_point_index_of_from_v1"]
pub unsafe extern "C" fn code_point_index_of_from(
    value: *const Operand, needle: *const Operand, from: i64, out: *mut i64,
) -> u32 {
    unsafe { read_text_pair_i64(value, needle, out, |value, needle|
        string_ops::index_of(value, needle, Some(from))) }
}

/// Borrow only; find the last match beginning at or before the clamped CP start.
#[export_name = "nyash.string.code_point_last_index_of_from_v1"]
pub unsafe extern "C" fn code_point_last_index_of_from(
    value: *const Operand, needle: *const Operand, from: i64, out: *mut i64,
) -> u32 {
    unsafe { read_text_pair_i64(value, needle, out, |value, needle|
        string_ops::last_index_of_from(value, needle, Some(from))) }
}

unsafe fn read_text_pair_i64(
    value: *const Operand, needle: *const Operand, out: *mut i64,
    read: impl FnOnce(&str, &str) -> i64,
) -> u32 {
    if out.is_null() || !out.is_aligned() { return Status::InvalidContract as u32; }
    let index = unsafe { with_text_operands([Some(value), Some(needle)], |[value, needle]|
        value.zip(needle).map(|(value, needle)| read(value, needle))) };
    let Ok(Some(index)) = index else { return Status::InvalidContract as u32; };
    unsafe { out.write(index) }; // No identity guard is held here.
    Status::Normal as u32
}

/// Shared exact scalar-sequence law. Every caller validates the wire predicate.
fn compare_text_value(op: u32, left: &str, right: &str) -> i64 {
    let order = left.chars().cmp(right.chars());
    i64::from(match op {
        0 => order.is_eq(), 1 => !order.is_eq(), 2 => order.is_lt(),
        3 => !order.is_gt(), 4 => order.is_gt(), 5 => !order.is_lt(),
        _ => unreachable!("validated comparison opcode"),
    })
}

/// Exact Text comparison is a read; release all identity guards before output.
#[export_name = "nyash.string.compare_text_v1"]
pub unsafe extern "C" fn compare_text(op: u32, left: *const Operand,
    right: *const Operand, out: *mut i64) -> u32 {
    if op > 5 { return Status::InvalidContract as u32; }
    unsafe { read_text_pair_i64(left, right, out, |left, right| compare_text_value(op, left, right)) }
}

/// Copy a borrowed Text descriptor into one independent End-authorized pair.
/// Operand validation and publication use the same owners as the other reads.
#[export_name = "nyash.string.checked_materialize_v1"]
pub unsafe extern "C" fn materialize(storage: *mut c_void, site: u64, value: *const Operand,
    out: *mut OwnedText) -> u32 {
    if out.is_null() || !out.is_aligned() { return Status::InvalidContract as u32; }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } { Ok(v) => v, Err(s) => return s as u32 };
    let descriptor = match unsafe { operand_with_max_tag(value, super::checked_program_dispatch::TYPED_STORE_BORROW) } {
        Ok(value) => value,
        Err(status) => return status as u32,
    };
    if descriptor.kind == TAGGED_DYNAMIC {
        // The caller unwraps a Text borrow to its original descriptor.
        // Validate the remaining Dynamic tags before reporting a type fault.
        return match unsafe { comparable(value) } {
            Ok(Comparable::Null | Comparable::Scalar(_) | Comparable::Float | Comparable::Unsupported | Comparable::Other) =>
                fault(frame, site, TYPE_ERROR),
            Ok(Comparable::Text(_)) => Status::InvalidContract as u32,
            Err(status) => status,
        };
    }
    let value = if descriptor.kind == DYNAMIC_CARRIER {
        let carrier = match dynamic_carrier(descriptor) { Ok(value) => value, Err(status) => return status };
        match carrier.text_snapshot_v1() {
            Ok(value) => value,
            Err(hakorune_runtime::runtime::dynamic_invocation::DynamicInvocationFailureV1::ArgumentTypeMismatch) => {
                return fault(frame, site, TYPE_ERROR);
            }
            Err(_) => return Status::InvalidContract as u32,
        }
    } else {
        match unsafe { text_operand(value) } { Ok(v) => v, Err(s) => return s as u32 }
    };
    unsafe { publish(frame, site, value, out) }
}

#[export_name = "nyash.string.checked_substring_v1"]
pub unsafe extern "C" fn substring(storage: *mut c_void, site: u64, value: *const Operand,
    start: i64, end: i64, out: *mut OwnedText) -> u32 {
    if out.is_null() || !out.is_aligned() { return Status::InvalidContract as u32; }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } { Ok(v) => v, Err(s) => return s as u32 };
    unsafe { substring_text(frame, site, value, start, end, out) }
}

/// Checked form for source expressions whose indices may retain a Dynamic
/// carrier. Both indices are decoded before publishing; wrong tags Fault with
/// TypeError and leave the caller's result storage unchanged.
#[export_name = "nyash.string.checked_substring_operands_v1"]
pub unsafe extern "C" fn substring_operands(storage: *mut c_void, site: u64,
    value: *const Operand, start: *const Operand, end: *const Operand, out: *mut OwnedText) -> u32 {
    if out.is_null() || !out.is_aligned() { return Status::InvalidContract as u32; }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } { Ok(v) => v, Err(s) => return s as u32 };
    if let Err(status) = unsafe { validate_text_operand(value) } { return status as u32; }
    let start = match unsafe { integer_operand(start) } {
        Ok(v) => v,
        Err(IntegerOperandFailure::TypeError) => return fault(frame, site, TYPE_ERROR),
        Err(IntegerOperandFailure::InvalidContract) => return Status::InvalidContract as u32,
    };
    let end = match unsafe { integer_operand(end) } {
        Ok(v) => v,
        Err(IntegerOperandFailure::TypeError) => return fault(frame, site, TYPE_ERROR),
        Err(IntegerOperandFailure::InvalidContract) => return Status::InvalidContract as u32,
    };
    unsafe { substring_text(frame, site, value, start, end, out) }
}

unsafe fn substring_text(frame: &mut FaultFrame, site: u64, value: *const Operand,
    start: i64, end: i64, out: *mut OwnedText) -> u32 {
    let result = match unsafe { with_text_operands([Some(value)], |[text]|
        string_ops::substring(text.unwrap_or_default(), start, Some(end))) }
    {
        Ok(value) => value,
        Err(status) => return status as u32,
    };
    unsafe { publish(frame, site, result, out) }
}

/// Caller guarantees live nonoverlapping frame/operands/out storage. The
/// tagged Dynamic operand preserves its original source tag and payload.
/// Normal alone writes both result words and creates one fresh End obligation.
#[export_name = "nyash.string.checked_add_v1"]
pub unsafe extern "C" fn add(
    storage: *mut c_void,
    site: u64,
    left: *const Operand,
    right: *const Operand,
    out: *mut OwnedText,
) -> u32 {
    if out.is_null() || !out.is_aligned() {
        return Status::InvalidContract as u32;
    }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let left = match unsafe { operand(left) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let right = match unsafe { operand(right) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    if !matches!(left.kind, STATIC_TEXT | OWNED_TEXT | DYNAMIC_CARRIER)
        || !matches!(right.kind, STATIC_TEXT | OWNED_TEXT | NORMAL_INTEGER | TAGGED_DYNAMIC | DYNAMIC_CARRIER)
    {
        return Status::InvalidContract as u32;
    }
    let result = match unsafe { text(left) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let suffix = match unsafe { add_suffix(frame, site, right) } {
        Ok(v) => v,
        Err(status) => return status,
    };
    unsafe { append_text(frame, site, result, &suffix, out) }
}

/// The text the right operand of a Text `+` contributes.
unsafe fn add_suffix(frame: &mut FaultFrame, site: u64, right: &Operand) -> Result<String, u32> {
    match right.kind {
        TAGGED_DYNAMIC => match unsafe { dynamic_text(right) } {
            Ok(value) => Ok(value),
            Err(DynamicDisplayFailure::TypeError) => Err(fault(frame, site, TYPE_ERROR)),
            Err(DynamicDisplayFailure::InvalidContract) => Err(Status::InvalidContract as u32),
        },
        DYNAMIC_CARRIER => {
            let carrier = dynamic_carrier(right)?;
            if let Ok(DynamicCarrierBorrowV1::Text(text)) = carrier.borrow_sync_v1() {
                return Ok(text.as_str().to_owned());
            }
            match carrier.string_add_suffix_v1() {
                Ok(value) => Ok(value),
                Err(hakorune_runtime::runtime::dynamic_invocation::DynamicInvocationFailureV1::ArgumentTypeMismatch) => {
                    Err(fault(frame, site, TYPE_ERROR))
                }
                Err(_) => Err(Status::InvalidContract as u32),
            }
        }
        _ => unsafe { text(right) }.map_err(|status| status as u32),
    }
}

enum Addend {
    Integer(i64),
    Text(Operand),
    /// A value `+` has no law for: missing, Bool or an object.
    Other,
}

unsafe fn addend(value: *const Operand) -> Result<Addend, u32> {
    let descriptor = unsafe { operand_with_max_tag(value, super::checked_program_dispatch::TYPED_STORE_BORROW) }
        .map_err(|status| status as u32)?;
    let integer = descriptor.kind == NORMAL_INTEGER
        || descriptor.kind == TAGGED_DYNAMIC && descriptor.reserved == NYRT_DYNAMIC_TAG_I64_V1;
    if integer {
        if !descriptor.bytes.is_null() || descriptor.len != 0 || descriptor.handle != 0 || descriptor.token != 0 {
            return Err(Status::InvalidContract as u32);
        }
        return Ok(Addend::Integer(descriptor.integer));
    }
    Ok(match unsafe { comparable(value) }? {
        Comparable::Text(text) => Addend::Text(text),
        Comparable::Scalar((false, value)) => Addend::Integer(value),
        _ => Addend::Other,
    })
}

/// `+` on operands whose kinds are known only at run time. Both are borrowed;
/// Normal publishes one fresh caller-owned carrier and Fault publishes none.
#[export_name = "nyash.dynamic.checked_add_v1"]
pub unsafe extern "C" fn dynamic_add(
    storage: *mut c_void,
    site: u64,
    left: *const Operand,
    right: *const Operand,
    out: *mut u64,
) -> u32 {
    if out.is_null() || !out.is_aligned() {
        return Status::InvalidContract as u32;
    }
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let lhs = match unsafe { addend(left) } {
        Ok(v) => v,
        Err(status) => return status,
    };
    let published = match lhs {
        Addend::Integer(lhs) => match unsafe { addend(right) } {
            Ok(Addend::Integer(rhs)) => DynamicCarrierTokenV1::add_i64_v1(lhs, rhs),
            Ok(_) => return fault(frame, site, TYPE_ERROR),
            Err(status) => return status,
        },
        Addend::Text(lhs) => {
            let prefix = match unsafe { text(&lhs) } {
                Ok(v) => v,
                Err(s) => return s as u32,
            };
            let right = match unsafe { operand(right) } {
                Ok(v) => v,
                Err(s) => return s as u32,
            };
            let suffix = match unsafe { add_suffix(frame, site, right) } {
                Ok(v) => v,
                Err(status) => return status,
            };
            let Some(joined) = concat(prefix, &suffix) else {
                return fault(frame, site, ALLOCATION_FAILED);
            };
            invocation::publish_string_v1(joined)
        }
        Addend::Other => return fault(frame, site, TYPE_ERROR),
    };
    match published {
        Ok(token) => {
            unsafe { out.write(token.raw_v1()) };
            Status::Normal as u32
        }
        Err(failure) => super::checked_dynamic::record_failure(frame, site, failure),
    }
}

fn concat(mut result: String, suffix: &str) -> Option<String> {
    result.try_reserve(suffix.len()).ok()?;
    result.push_str(suffix);
    Some(result)
}

unsafe fn append_text(frame: &mut FaultFrame, site: u64, result: String,
    suffix: &str, out: *mut OwnedText) -> u32 {
    let Some(result) = concat(result, suffix) else {
        return fault(frame, site, ALLOCATION_FAILED);
    };
    unsafe { publish(frame, site, result, out) }
}

pub(super) fn print_to(
    frame: &mut FaultFrame,
    site: u64,
    bytes: &[u8],
    sink: &mut impl Write,
) -> u32 {
    if sink
        .write_all(bytes)
        .and_then(|()| sink.write_all(b"\n"))
        .is_err()
    {
        fault(frame, site, WRITE_FAILED)
    } else {
        Status::Normal as u32
    }
}

/// Borrow the complete root value; Print never consumes a String lease.
#[export_name = "nyash.string.checked_print_v1"]
pub unsafe extern "C" fn print(storage: *mut c_void, site: u64, value: *const Operand) -> u32 {
    let frame = match unsafe { FaultFrame::borrow_mut(storage) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let value = match unsafe { operand(value) } {
        Ok(v) => v,
        Err(s) => return s as u32,
    };
    let value = match unsafe { display(value) } {
        Ok(Some(v)) => v,
        Ok(None) => return fault(frame, site, TYPE_ERROR),
        Err(s) => return s as u32,
    };
    print_to(frame, site, value.as_bytes(), &mut std::io::stdout().lock())
}

/// End runs after Print Normal or on a later Fault. Broken identity is a
/// physical InvalidContract, never a source Fault or permission to drop raw.
#[export_name = "nyash.string.checked_end_v1"]
pub unsafe extern "C" fn end(storage: *mut c_void, _site: u64, handle: u64, token: u64) -> u32 {
    if let Err(s) = unsafe { FaultFrame::borrow_mut(storage) } {
        return s as u32;
    }
    let Some(token) = NonZeroU64::new(token) else {
        return Status::InvalidContract as u32;
    };
    match lease::end_authorized_text_pair(handle, token) {
        Ok(()) => Status::Normal as u32,
        Err(_) => Status::InvalidContract as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_text_destination_faults_before_publishing_a_non_text_borrow() {
        let prior = OwnedText { handle: 12, token: 34 };
        for (tag, payload) in [
            (NYRT_DYNAMIC_TAG_NULL_V1, 0),
            (NYRT_DYNAMIC_TAG_I64_V1, -9),
            (NYRT_DYNAMIC_TAG_BOOL_V1, 0),
        ] {
            let mut frame = FaultFrame::new();
            let mut output = prior;
            let operand = Operand {
                kind: TAGGED_DYNAMIC,
                reserved: tag,
                bytes: std::ptr::null(),
                len: 0,
                handle: 0,
                token: 0,
                integer: payload,
            };
            let status = unsafe {
                materialize((&mut frame as *mut FaultFrame).cast(), 27, &operand, &mut output)
            };
            assert_eq!(status, Status::Fault as u32);
            let diagnostic = frame.diagnostics().unwrap().0.unwrap();
            assert_eq!((diagnostic.reason, diagnostic.site), (TYPE_ERROR, 27));
            assert_eq!(output, prior);
        }
    }

    #[test]
    fn print_shows_a_carrier_by_its_own_kind_and_refuses_the_rest() {
        use hakorune_runtime::boxes::array::ArrayBox;
        use hakorune_runtime::runtime::dynamic_invocation as invocation;
        use invocation::DynamicInvocationValueV1 as Value;
        let operand = |token| Operand {
            kind: DYNAMIC_CARRIER,
            reserved: 0,
            bytes: std::ptr::null(),
            len: 0,
            handle: 0,
            token,
            integer: 0,
        };
        for (value, shown) in [
            (Value::Integer(-9), "-9"),
            (Value::Bool(true), "true"),
            (Value::Null, "null"),
        ] {
            let token = invocation::publish_immediate_v1(value).unwrap();
            let raw = token.raw_v1();
            assert_eq!(unsafe { display(&operand(raw)) }.unwrap().unwrap(), shown);
            token.end_v1().unwrap();
            // An ended token is a broken physical contract, not a `null`.
            assert_eq!(unsafe { display(&operand(raw)) }, Err(Status::InvalidContract));
        }
        let text = invocation::publish_string_v1("p".to_owned()).unwrap();
        assert_eq!(unsafe { display(&operand(text.raw_v1())) }.unwrap().unwrap(), "p");
        text.end_v1().unwrap();
        let object = invocation::publish_array_get_v1(Box::new(ArrayBox::new())).unwrap();
        assert_eq!(unsafe { display(&operand(object.raw_v1())) }, Ok(None));
        object.end_v1().unwrap();
    }

    #[test]
    fn dynamic_add_adds_or_joins_and_publishes_nothing_on_a_type_error() {
        use hakorune_runtime::runtime::dynamic_invocation as invocation;
        let tagged = |tag, payload| Operand { kind: TAGGED_DYNAMIC, reserved: tag,
            bytes: std::ptr::null(), len: 0, handle: 0, token: 0, integer: payload };
        let text = invocation::publish_string_v1("p".to_owned()).unwrap();
        let carrier = Operand::borrow_carrier(text.raw_v1());
        let int = tagged(NYRT_DYNAMIC_TAG_I64_V1, i64::MAX);
        let one = tagged(NYRT_DYNAMIC_TAG_I64_V1, 1);
        let null = tagged(NYRT_DYNAMIC_TAG_NULL_V1, 0);
        let add = |left: &Operand, right: &Operand| {
            let mut frame = FaultFrame::new();
            let mut out = 0u64;
            let status = unsafe {
                dynamic_add((&mut frame as *mut FaultFrame).cast(), 31, left, right, &mut out)
            };
            (status, out, frame.diagnostics().ok().and_then(|rows| rows.0).map(|row| (row.reason, row.site)))
        };
        for (left, right, shown) in [
            (&int, &one, "-9223372036854775808"),
            (&carrier, &one, "p1"),
            (&carrier, &carrier, "pp"),
        ] {
            let (status, out, _) = add(left, right);
            assert_eq!(status, Status::Normal as u32);
            assert_eq!(unsafe { display(&Operand::borrow_carrier(out)) }.unwrap().unwrap(), shown);
            invocation::DynamicCarrierTokenV1::from_raw_v1(out).unwrap().end_v1().unwrap();
        }
        for (left, right) in [(&one, &carrier), (&null, &carrier), (&carrier, &null), (&one, &null)] {
            assert_eq!(add(left, right), (Status::Fault as u32, 0, Some((TYPE_ERROR, 31))));
        }
        text.end_v1().unwrap();
    }
}
