use super::*;
use crate::nyrt_handle_release_h;

// Exercise linked C ABI symbols rather than invoking private Rust functions.
mod wire {
    use std::ffi::c_void;
    extern "C" {
        #[link_name = "nyash.array.checked_owned_claim_v1"]
        pub fn owned_claim(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const super::super::owned::Descriptor,
        ) -> u32;
        #[link_name = "nyash.array.checked_owned_append_v1"]
        pub fn owned_append(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const super::super::owned::Descriptor,
            candidate: i64,
        ) -> u32;
        #[link_name = "nyash.array.checked_owned_get_v1"]
        pub fn owned_get(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const super::super::owned::Descriptor,
            index: i64,
            out: *mut i64,
        ) -> u32;
        #[link_name = "nyash.array.checked_owned_end_v1"]
        pub fn owned_end(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const super::super::owned::Descriptor,
        ) -> u32;
        #[link_name = "nyash.array.checked_carrier_claim_v1"]
        pub fn carrier_claim(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const c_void,
        ) -> u32;
        #[link_name = "nyash.array.checked_carrier_end_v1"]
        pub fn carrier_end(
            frame: *mut c_void,
            site: u64,
            handle: i64,
            descriptor: *const c_void,
        ) -> u32;
        #[link_name = "nyash.array.checked_empty_end_v1"]
        pub fn empty_end(frame: *mut c_void, site: u64, handle: i64) -> u32;
        #[link_name = "nyash.array.checked_new_v1"]
        pub fn new(frame: *mut c_void, site: u64, out: *mut i64) -> u32;
        #[link_name = "nyash.array.checked_script_arguments_new_v1"]
        pub fn script_arguments(frame: *mut c_void, site: u64,
            values: *const super::super::ScriptArgumentUtf8, count: usize, out: *mut i64) -> u32;
        #[link_name = "nyash.array.checked_claim_v1"]
        pub fn claim(frame: *mut c_void, site: u64, handle: i64, tag: u32) -> u32;
        #[link_name = "nyash.array.checked_append_i64_v1"]
        pub fn i64(frame: *mut c_void, site: u64, handle: i64, value: i64) -> u32;
        #[link_name = "nyash.array.checked_insert_i64_v1"]
        pub fn insert(frame: *mut c_void, site: u64, handle: i64, index: i64, value: i64) -> u32;
        #[link_name = "nyash.array.checked_append_bool_v1"]
        pub fn bool(frame: *mut c_void, site: u64, handle: i64, value: u32) -> u32;
        #[link_name = "nyash.array.checked_append_text_v1"]
        pub fn text(frame: *mut c_void, site: u64, handle: i64,
            value: *const super::super::super::checked_string::Operand) -> u32;
        #[link_name = "nyash.array.checked_append_dynamic_v1"]
        pub fn dynamic(frame: *mut c_void, site: u64, handle: i64, carrier: u64) -> u32;
        #[link_name = "nyash.array.checked_text_end_v1"]
        pub fn text_end(frame: *mut c_void, site: u64, handle: i64) -> u32;
        #[link_name = "nyash.array.checked_append_f64_v1"]
        pub fn f64(frame: *mut c_void, site: u64, handle: i64, value: f64) -> u32;
    }
}

#[test]
fn checked_owned_array_wire_commits_borrows_and_ends_outside_registry_lock() {
    use crate::exports::typed_object::TypedSlotStorage;
    use crate::exports::typed_object_store_backend::{
        get_checked_indexed, new_checked_indexed, reclaim_checked_indexed, set_checked_indexed,
        TypedObjectStoreBackend,
    };
    use std::sync::{Mutex, OnceLock};
    static EVENTS: OnceLock<Mutex<Vec<i64>>> = OnceLock::new();
    const TYPE: i64 = 934;
    unsafe extern "C" fn child_end(raw: *mut c_void, child: i64, site: u64) -> u32 {
        let profile = TypedObjectStoreBackend::SafeMutex;
        let nested = get_checked_indexed(profile, child, TYPE, 0).unwrap();
        // Requires the registry WRITE lock. Deadlocks if the Array callback is
        // still inside with_array_box_direct's registry READ lock.
        nyrt_handle_release_h(nested);
        reclaim_checked_indexed(profile, child, TYPE).unwrap();
        EVENTS
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap()
            .push(child);
        let frame = unsafe { admit(raw) }.unwrap();
        record(frame, Ok(Diagnostic::new(909, site, [child, 0])))
    }
    let _guard = crate::test_support::handle_registry_test_lock();
    EVENTS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap()
        .clear();
    let profile = TypedObjectStoreBackend::SafeMutex;
    let descriptor = super::owned::Descriptor {
        profile: 1,
        nullable: 1,
        type_id: TYPE,
        end: Some(child_end),
    };
    let foreign = super::owned::Descriptor {
        profile: 1,
        nullable: 1,
        type_id: TYPE,
        end: Some(child_end),
    };
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let mut children = Vec::new();
    let mut nested_handles = Vec::new();
    for _ in 0..3 {
        let nested = OwnedArray::new(&mut frame);
        nested_handles.push(nested.0);
        let child = new_checked_indexed(profile, TYPE, &[TypedSlotStorage::I64]).unwrap();
        set_checked_indexed(profile, child, TYPE, 0, nested.0).unwrap();
        std::mem::forget(nested); // original child End owns this residence
        children.push(child);
    }
    let ptr = pointer(&mut frame);
    let mut out = 717;
    unsafe {
        assert_eq!(wire::owned_claim(ptr, 1, array.0, &descriptor), 0);
        assert_eq!(
            wire::owned_append(ptr, 2, array.0, &foreign, children[0]),
            2
        );
        assert!(get_checked_indexed(profile, children[0], TYPE, 0).is_ok());
        for child in &children {
            assert_eq!(wire::owned_append(ptr, 3, array.0, &descriptor, *child), 0);
        }
        assert_eq!(
            wire::owned_append(ptr, 4, array.0, &descriptor, children[0]),
            2
        );
        assert_eq!(wire::owned_append(ptr, 5, array.0, &descriptor, 0), 0);
        assert_eq!(wire::owned_get(ptr, 6, array.0, &foreign, 0, &mut out), 2);
        assert_eq!(out, 717);
        assert_eq!(
            wire::owned_get(ptr, 7, array.0, &descriptor, 1, &mut out),
            0
        );
        assert_eq!(out, children[1]);
        assert_eq!(
            wire::owned_get(ptr, 8, array.0, &descriptor, 3, &mut out),
            0
        );
        assert_eq!(out, 0);
        assert_eq!(
            wire::owned_get(ptr, 9, array.0, &descriptor, 99, &mut out),
            0
        );
        assert_eq!(out, 0);
        assert_eq!(wire::owned_end(ptr, 10, array.0, &descriptor), 1);
        out = 717;
        assert_eq!(
            wire::owned_get(ptr, 11, array.0, &descriptor, 0, &mut out),
            2
        );
        assert_eq!(out, 717);
        assert_eq!(wire::owned_end(ptr, 12, array.0, &descriptor), 2);
    }
    assert_eq!(
        *EVENTS.get().unwrap().lock().unwrap(),
        children.iter().rev().copied().collect::<Vec<_>>()
    );
    assert_eq!(primary(&frame), (909, 10, [children[2], 0]));
    assert_eq!(frame.diagnostics().unwrap().1.len(), 2);
    for child in children {
        assert!(get_checked_indexed(profile, child, TYPE, 0).is_err());
    }
    for nested in nested_handles {
        assert!(handles::get(nested as u64).is_none());
    }
    assert!(handles::get(array.0 as u64).is_none());
}

/// Counted Array slots: each Append moves one share of a child box, the same
/// box may fill several slots, and End returns every share exactly once.
#[test]
fn checked_counted_array_slots_end_each_moved_share_exactly_once() {
    use std::sync::Mutex;
    static ENDED: Mutex<Vec<i64>> = Mutex::new(Vec::new());
    unsafe extern "C" fn child_end(_: *mut c_void, child: i64, _: u64) -> u32 {
        ENDED.lock().unwrap().push(child);
        0
    }
    let _guard = crate::test_support::handle_registry_test_lock();
    let descriptor = super::owned::Descriptor {
        profile: hakorune_runtime::abi::fault_abi_v1::NYRT_ARRAY_OWNED_PROFILE_COUNTED_ARRAY_V1,
        nullable: 0,
        type_id: super::owned::counted_array_type_id(),
        end: Some(child_end),
    };
    let foreign = super::owned::Descriptor { type_id: 7, ..descriptor };
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let ptr = pointer(&mut frame);
    unsafe {
        assert_eq!(wire::owned_claim(ptr, 1, array.0, &foreign), 2);
        assert_eq!(wire::owned_claim(ptr, 2, array.0, &descriptor), 0);
        assert_eq!(wire::owned_append(ptr, 3, array.0, &descriptor, 0), 2);
        for child in [11, 22, 11] {
            assert_eq!(wire::owned_append(ptr, 4, array.0, &descriptor, child), 0);
        }
        assert!(ENDED.lock().unwrap().is_empty());
        assert_eq!(wire::owned_end(ptr, 5, array.0, &descriptor), 0);
        assert_eq!(wire::owned_end(ptr, 6, array.0, &descriptor), 2);
    }
    assert_eq!(*ENDED.lock().unwrap(), [11, 22, 11]);
    assert!(handles::get(array.0 as u64).is_none());
}

fn pointer(frame: &mut FaultFrame) -> *mut c_void {
    (frame as *mut FaultFrame).cast()
}

struct OwnedArray(i64);
impl OwnedArray {
    fn new(frame: &mut FaultFrame) -> Self {
        let mut handle = -91;
        assert_eq!(unsafe { wire::new(pointer(frame), 10, &mut handle) }, 0);
        assert!(handle > 0);
        Self(handle)
    }

    fn values(&self) -> Vec<String> {
        with_array_box_direct(self.0, |array| {
            (0..array.len())
                .map(|index| array.get_index_i64(index as i64).to_string_box().value)
                .collect()
        })
        .unwrap()
    }
}
impl Drop for OwnedArray {
    fn drop(&mut self) {
        nyrt_handle_release_h(self.0);
    }
}

fn primary(frame: &FaultFrame) -> (u32, u64, [i64; 2]) {
    let diagnostic = frame.diagnostics().unwrap().0.unwrap();
    (diagnostic.reason, diagnostic.site, diagnostic.details)
}

fn check_array_insert_positions_and_fault_details() {
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let ptr = pointer(&mut frame);
    let payload = array.0;
    assert_eq!(unsafe { wire::insert(ptr, 1, array.0, 0, payload) }, Status::Normal as u32);
    assert_eq!(
        with_array_box_direct(array.0, |array| array.slot_load_i64_raw(0)).flatten(),
        Some(payload)
    );
    for (index, value) in [(0, 17), (1, 19), (3, 23)] {
        assert_eq!(unsafe { wire::insert(ptr, 2, array.0, index, value) }, Status::Normal as u32);
    }
    let before = array.values();
    assert_eq!(before, ["17".to_owned(), "19".to_owned(), payload.to_string(), "23".to_owned()]);
    for index in [-1, 5] {
        let mut bounds = FaultFrame::new();
        assert_eq!(
            unsafe { wire::insert(pointer(&mut bounds), 30, array.0, index, 31) },
            Status::Fault as u32
        );
        assert_eq!(primary(&bounds), (ARRAY_INSERT_BOUNDS, 30, [index, 0]));
        assert_eq!(array.values(), before);
    }
    assert!(frame.diagnostics().unwrap().0.is_none());

    let typed = OwnedArray::new(&mut frame);
    assert_eq!(unsafe { wire::claim(ptr, 40, typed.0, ELEMENT_U8) }, Status::Normal as u32);
    assert_eq!(unsafe { wire::insert(ptr, 41, typed.0, 0, 9) }, Status::Normal as u32);
    assert_eq!(unsafe { wire::insert(ptr, 42, typed.0, 0, 256) }, Status::Fault as u32);
    assert_eq!(primary(&frame), (ARRAY_INSERT_ELEMENT_MISMATCH, 42, [OUT_OF_RANGE, 0]));
    assert_eq!(typed.values(), ["9"]);
    assert_eq!(unsafe { wire::insert(ptr, 43, typed.0, 1, 10) }, Status::Normal as u32);
    assert_eq!(typed.values(), ["9", "10"]);
    assert_eq!(primary(&frame), (ARRAY_INSERT_ELEMENT_MISMATCH, 42, [OUT_OF_RANGE, 0]));
}

#[test]
fn checked_array_seven_wire_tags_adopt_and_preserve_exact_rejections() {
    let _guard = crate::test_support::handle_registry_test_lock();
    for (tag, element, low, high) in [
        (1, ExactArrayElementType::I8, -128, 127),
        (2, ExactArrayElementType::I16, -32768, 32767),
        (
            3,
            ExactArrayElementType::I32,
            i32::MIN as i64,
            i32::MAX as i64,
        ),
        (4, ExactArrayElementType::I64, i64::MIN, i64::MAX),
        (5, ExactArrayElementType::U8, 0, 255),
        (6, ExactArrayElementType::U16, 0, 65535),
        (7, ExactArrayElementType::U32, 0, u32::MAX as i64),
    ] {
        assert_eq!(element_spec(tag).unwrap().element, element);
        let mut frame = FaultFrame::new();
        let array = OwnedArray::new(&mut frame);
        let ptr = pointer(&mut frame);
        unsafe {
            assert_eq!(wire::i64(ptr, 20, array.0, low), 0);
            assert_eq!(wire::i64(ptr, 21, array.0, high), 0);
            assert_eq!(wire::claim(ptr, 22, array.0, tag), 0);
            assert_eq!(wire::claim(ptr, 23, array.0, tag), 0);
        }
        let before = array.values();
        for invalid in [low.checked_sub(1), high.checked_add(1)]
            .into_iter()
            .flatten()
        {
            let mut rejected = FaultFrame::new();
            assert_eq!(
                unsafe { wire::i64(pointer(&mut rejected), 30, array.0, invalid) },
                1
            );
            assert_eq!(
                primary(&rejected),
                (202, 30, [if low == 0 && invalid < 0 { 2 } else { 3 }, 0,])
            );
            assert_eq!(array.values(), before);
        }
        assert_eq!(unsafe { wire::bool(ptr, 31, array.0, 1) }, 1);
        assert_eq!(primary(&frame), (202, 31, [1, 0]));
        assert_eq!(unsafe { wire::f64(ptr, 32, array.0, 1.0) }, 1);
        assert_eq!(array.values(), before);
        let conflict_tag = if tag == 1 { 2 } else { 1 };
        let mut conflict = FaultFrame::new();
        assert_eq!(
            unsafe { wire::claim(pointer(&mut conflict), 40, array.0, conflict_tag) },
            1
        );
        assert_eq!(primary(&conflict), (200, 40, [i64::from(conflict_tag), 0]));
        assert_eq!(unsafe { wire::claim(ptr, 41, array.0, tag) }, 0);
        assert_eq!(unsafe { wire::i64(ptr, 42, array.0, low) }, 0);
        assert_eq!(
            primary(&frame),
            (202, 31, [1, 0]),
            "success retains first Fault"
        );
    }
}

#[test]
fn checked_array_payloads_keep_bool_f64_and_integer_distinct() {
    let _guard = crate::test_support::handle_registry_test_lock();
    check_array_insert_positions_and_fault_details();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let ptr = pointer(&mut frame);
    // Positive integers remain values even when identical to an allocated handle.
    assert_eq!(unsafe { wire::i64(ptr, 1, array.0, array.0) }, 0);
    for value in [0, 1] {
        assert_eq!(unsafe { wire::bool(ptr, 2, array.0, value) }, 0);
    }
    let floats = [
        0.0,
        -0.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(0x7ff8_0000_0000_0042),
    ];
    for value in floats {
        assert_eq!(unsafe { wire::f64(ptr, 3, array.0, value) }, 0);
    }
    let expected_integer = array.0;
    with_array_box_direct(array.0, |array| {
        assert_eq!(array.get_index_i64(0).as_i64_fast(), Some(expected_integer));
        assert_eq!(array.get_index_i64(1).as_bool_fast(), Some(false));
        assert_eq!(array.get_index_i64(2).as_bool_fast(), Some(true));
        for (index, expected) in floats.into_iter().enumerate() {
            assert_eq!(
                array
                    .get_index_i64(index as i64 + 3)
                    .as_f64_fast()
                    .unwrap()
                    .to_bits(),
                expected.to_bits()
            );
        }
    })
    .unwrap();
    assert!(frame.diagnostics().unwrap().0.is_none());
    for texts in [Vec::<&str>::new(), vec!["alpha", "猫", "x\0y", ""]] {
        let arguments = texts.iter().map(|text| ScriptArgumentUtf8 {
            data: text.as_ptr(), length: text.len(),
        }).collect::<Vec<_>>();
        let mut out = -7;
        assert_eq!(unsafe { wire::script_arguments(ptr, 9, arguments.as_ptr(), arguments.len(), &mut out) }, 0);
        let argv = OwnedArray(out);
        assert_eq!(argv.values(), texts);
        with_array_box_direct(argv.0, |array| {
            for index in 0..texts.len() {
                assert!(array.get_index_i64(index as i64).as_any()
                    .is::<hakorune_runtime::box_trait::StringBox>());
            }
        }).unwrap();
    }
    // Text append copies content, never adopts or consumes the caller's lease.
    use crate::exports::fault::checked_string::Operand;
    let text_array = OwnedArray::new(&mut frame);
    let mut text = Operand { kind: 1, reserved: 0, bytes: std::ptr::null(), len: 0,
        handle: 0, token: 0, integer: 0 };
    for value in ["", "猫", "x\0y"] {
        text.bytes = value.as_ptr(); text.len = value.len();
        assert_eq!(unsafe { wire::text(ptr, 10, text_array.0, &text) }, 0);
    }
    let owned = hakorune_runtime::runtime::dynamic_v2_lease::publish_end_authorized_text("independent").unwrap();
    text = Operand { kind: 2, reserved: 0, bytes: std::ptr::null(), len: 0,
        handle: owned.handle(), token: owned.token().get(), integer: 0 };
    assert_eq!(unsafe { wire::text(ptr, 11, text_array.0, &text) }, 0);
    assert_eq!(hakorune_runtime::runtime::dynamic_v2_lease::with_end_authorized_text_pair(
        owned.handle(), owned.token(), str::to_owned).unwrap(), "independent");
    hakorune_runtime::runtime::dynamic_v2_lease::end_authorized_text_pair(owned.handle(), owned.token()).unwrap();
    let before = text_array.values();
    assert_eq!(before, ["", "猫", "x\0y", "independent"]);
    assert_eq!(unsafe { wire::text(ptr, 12, text_array.0, &text) }, 2);
    text = Operand { kind: 3, reserved: 0, bytes: std::ptr::null(), len: 0,
        handle: 0, token: 0, integer: 7 };
    assert_eq!(unsafe { wire::text(ptr, 13, text_array.0, &text) }, 2);
    assert_eq!(text_array.values(), before);
    assert!(frame.diagnostics().unwrap().0.is_none());
    let mut rejection = FaultFrame::new();
    let typed = OwnedArray::new(&mut rejection);
    assert_eq!(unsafe { wire::claim(pointer(&mut rejection), 14, typed.0, 4) }, 0);
    text.kind = 1; text.integer = 0;
    assert_eq!(unsafe { wire::text(pointer(&mut rejection), 15, typed.0, &text) }, 1);
    assert_eq!(primary(&rejection), (ARRAY_APPEND_ELEMENT_MISMATCH, 15, [TYPE_MISMATCH, 0]));
    assert!(typed.values().is_empty());
    // Reject a malformed later element before publishing any handle. Local
    // Array/String RAII drops the successfully constructed prefix too.
    let invalid = [0xffu8];
    let arguments = [ScriptArgumentUtf8 { data: b"first".as_ptr(), length: 5 },
        ScriptArgumentUtf8 { data: invalid.as_ptr(), length: 1 }];
    let mut out = 777;
    assert_eq!(unsafe { wire::script_arguments(ptr, 9, arguments.as_ptr(), arguments.len(), &mut out) }, 2);
    assert_eq!(out, 777);
    assert!(frame.diagnostics().unwrap().0.is_none());

}

#[test]
fn checked_array_failed_adoption_does_not_install_a_contract() {
    let _guard = crate::test_support::handle_registry_test_lock();
    for (payload, tag, subtype) in [(0, 1, 1), (1, 1, 3), (2, 5, 2), (3, 1, 1)] {
        let mut frame = FaultFrame::new();
        let array = OwnedArray::new(&mut frame);
        let ptr = pointer(&mut frame);
        assert_eq!(unsafe { wire::i64(ptr, 1, array.0, 7) }, 0);
        let result = unsafe {
            match payload {
                0 => wire::bool(ptr, 2, array.0, 1),
                1 => wire::i64(ptr, 2, array.0, 128),
                2 => wire::i64(ptr, 2, array.0, -1),
                _ => wire::f64(ptr, 2, array.0, 1.0),
            }
        };
        assert_eq!(result, 0);
        let before = array.values();
        assert_eq!(unsafe { wire::claim(ptr, 3, array.0, tag) }, 1);
        assert_eq!(primary(&frame), (201, 3, [1, subtype]));
        assert_eq!(array.values(), before);
        // A rejected claim cannot leave a hidden installed integer restriction.
        assert_eq!(unsafe { wire::bool(ptr, 4, array.0, 0) }, 0);
    }
}

#[test]
fn checked_array_malformed_inputs_preserve_out_frame_and_array() {
    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let ptr = pointer(&mut frame);
    let before = array.values();
    unsafe {
        let mut out = 777;
        assert_eq!(wire::new(std::ptr::null_mut(), 1, &mut out), 2);
        assert_eq!(out, 777);
        assert_eq!(wire::new(ptr, 1, std::ptr::null_mut()), 2);
        for tag in [0, 8, u32::MAX] {
            assert_eq!(wire::claim(ptr, 1, array.0, tag), 2);
        }
        for value in [2, u32::MAX] {
            assert_eq!(wire::bool(ptr, 1, array.0, value), 2);
        }
        let non_array = handles::to_handle_arc(Arc::new(hakorune_runtime::box_trait::IntegerBox::new(1)));
        for handle in [0, -1, i64::MAX, non_array as i64] {
            assert_eq!(wire::claim(ptr, 1, handle, 1), 2);
            assert_eq!(wire::i64(ptr, 1, handle, 1), 2);
            assert_eq!(wire::bool(ptr, 1, handle, 1), 2);
            assert_eq!(wire::f64(ptr, 1, handle, 1.0), 2);
            assert_eq!(wire::insert(ptr, 1, handle, -1, 1), Status::InvalidContract as u32);
        }
        nyrt_handle_release_h(non_array as i64);
        for malformed in 0..3 {
            let mut bad = FaultFrame::new();
            match malformed {
                0 => bad.abi_version = 0,
                1 => bad.primary_present = 2,
                _ => bad.suppressed_len = 9,
            }
            let bad_ptr = pointer(&mut bad);
            let misaligned = bad_ptr.cast::<u8>().add(1).cast::<c_void>();
            assert_eq!(wire::insert(misaligned, 1, array.0, 0, 1), Status::InvalidContract as u32);
            for invalid_ptr in [std::ptr::null_mut(), bad_ptr] {
                assert_eq!(wire::new(invalid_ptr, 1, &mut out), 2);
                assert_eq!(out, 777);
                assert_eq!(wire::claim(invalid_ptr, 1, array.0, 1), 2);
                assert_eq!(wire::i64(invalid_ptr, 1, array.0, 1), 2);
                assert_eq!(wire::bool(invalid_ptr, 1, array.0, 1), 2);
                assert_eq!(wire::f64(invalid_ptr, 1, array.0, 1.0), 2);
                assert_eq!(wire::insert(invalid_ptr, 1, array.0, 0, 1), Status::InvalidContract as u32);
            }
        }
    }
    assert_eq!(array.values(), before);
    assert!(frame.diagnostics().unwrap().0.is_none());

    let owned = hakorune_runtime::boxes::array::ArrayOwnedSlotDescriptor {
        identity: 1,
        profile: 1,
        type_id: 91,
        end_address: 2,
        nullable: true,
    };
    with_array_box_direct(array.0, |array| array.claim_owned_slots(owned)).unwrap().unwrap();
    for index in [-1, 0, 1] {
        assert_eq!(unsafe { wire::insert(ptr, 1, array.0, index, 1) }, Status::InvalidContract as u32);
    }
    with_array_box_direct(array.0, |array| {
        assert_eq!(array.len(), 0);
        assert_eq!(array.claim_owned_slots(owned), Ok(()));
    }).unwrap();
    assert!(frame.diagnostics().unwrap().0.is_none());
}

#[test]
fn checked_array_first_suppressed_overflow_and_normal_are_independent() {
    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let ptr = pointer(&mut frame);
    assert_eq!(unsafe { wire::claim(ptr, 1, array.0, 4) }, 0);
    for site in 20..31 {
        assert_eq!(unsafe { wire::bool(ptr, site, array.0, 1) }, 1);
    }
    let (first, suppressed, omitted) = frame.diagnostics().unwrap();
    assert_eq!(first.unwrap().site, 20);
    assert_eq!(
        suppressed.iter().map(|d| d.site).collect::<Vec<_>>(),
        (21..29).collect::<Vec<_>>()
    );
    assert!(omitted);
    assert!(array.values().is_empty());
    assert_eq!(unsafe { wire::i64(ptr, 40, array.0, 9) }, 0);
    let other = OwnedArray::new(&mut frame);
    assert!(other.values().is_empty());
    assert_eq!(primary(&frame), (202, 20, [1, 0]));
    assert_eq!(unsafe { wire::bool(ptr, 41, array.0, 9) }, 2);
    assert_eq!(frame.suppressed_len, 8);
    assert_eq!(frame.dispose(), Status::Normal);
}

#[test]
fn checked_array_release_retires_the_published_host_residence() {
    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let handle = array.0;
    assert!(handles::get(handle as u64)
        .unwrap()
        .as_any()
        .is::<ArrayBox>());
    drop(array); // exactly one ordinary void release
    assert!(handles::get(handle as u64).is_none());
    assert_eq!(unsafe { wire::i64(pointer(&mut frame), 1, handle, 7) }, 2);
    let checked = OwnedArray::new(&mut frame);
    let retained = handles::get(checked.0 as u64).unwrap();
    assert_eq!(unsafe { wire::empty_end(pointer(&mut frame), 2, checked.0) }, 0);
    assert!(handles::get(checked.0 as u64).is_none());
    assert_eq!(unsafe { wire::empty_end(pointer(&mut frame), 3, checked.0) }, 2);
    let alias = retained.as_any().downcast_ref::<ArrayBox>().unwrap();
    assert!(
        alias.retire_empty_residence().is_err(),
        "terminal state survives a retained Arc"
    );
    assert!(
        alias.slot_append_i64_result(7).is_err(),
        "terminal storage cannot mutate"
    );
    std::mem::forget(checked); // checked End already consumed this residence
    let text_array = OwnedArray::new(&mut frame);
    let value = crate::exports::fault::checked_string::Operand { kind: 1, reserved: 0,
        bytes: "猫".as_ptr(), len: "猫".len(), handle: 0, token: 0, integer: 0 };
    assert_eq!(unsafe { wire::text(pointer(&mut frame), 3, text_array.0, &value) }, 0);
    let retained_text = handles::get(text_array.0 as u64).unwrap();
    assert_eq!(unsafe { wire::text_end(pointer(&mut frame), 4, text_array.0) }, 0);
    assert!(handles::get(text_array.0 as u64).is_none());
    let alias = retained_text.as_any().downcast_ref::<ArrayBox>().unwrap();
    assert!(alias.retire_text_residence().is_err());
    assert!(alias.slot_append_box_result(Box::new(hakorune_runtime::box_trait::StringBox::new("late"))).is_err());
    std::mem::forget(text_array);
    for claimed in [false, true] {
        let rejected = OwnedArray::new(&mut frame);
        if claimed {
            assert_eq!(unsafe { wire::claim(pointer(&mut frame), 4, rejected.0, 4) }, 0);
        } else {
            assert_eq!(unsafe { wire::i64(pointer(&mut frame), 4, rejected.0, 7) }, 0);
        }
        let before = rejected.values();
        assert_eq!(unsafe { wire::empty_end(pointer(&mut frame), 5, rejected.0) }, 2);
        assert!(handles::get(rejected.0 as u64).is_some(), "rejected End retains the owner");
        assert_eq!(rejected.values(), before);
        assert_eq!(unsafe { wire::text_end(pointer(&mut frame), 6, rejected.0) }, 2);
        assert!(handles::get(rejected.0 as u64).is_some());
        assert_eq!(rejected.values(), before);
    }
}

#[test]
fn checked_dynamic_array_append_preserves_value_kind_and_caller_end() {
    use hakorune_runtime::box_trait::{BoolBox, IntegerBox, StringBox};
    use hakorune_runtime::boxes::NullBox;
    use hakorune_runtime::runtime::dynamic_invocation::{
        publish_immediate_v1, publish_string_v1, DynamicCarrierTokenV1,
        DynamicInvocationValueV1 as Value,
    };

    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let tokens = [
        publish_string_v1("猫é".into()).unwrap(),
        publish_immediate_v1(Value::Integer(-3)).unwrap(),
        publish_immediate_v1(Value::Bool(true)).unwrap(),
        publish_immediate_v1(Value::Null).unwrap(),
    ];
    for token in tokens {
        let raw = token.raw_v1();
        assert_eq!(
            unsafe { wire::dynamic(pointer(&mut frame), 31, array.0, raw) },
            0
        );
        token.end_v1().unwrap();
        assert_eq!(
            unsafe { wire::dynamic(pointer(&mut frame), 32, array.0, raw) },
            2
        );
        assert!(DynamicCarrierTokenV1::from_raw_v1(raw)
            .unwrap()
            .end_v1()
            .is_err());
    }
    with_array_box_direct(array.0, |array| {
        assert_eq!(array.len(), 4);
        assert_eq!(
            array
                .get_index_i64(0)
                .as_any()
                .downcast_ref::<StringBox>()
                .unwrap()
                .value,
            "猫é"
        );
        assert_eq!(
            array
                .get_index_i64(1)
                .as_any()
                .downcast_ref::<IntegerBox>()
                .unwrap()
                .value,
            -3
        );
        assert!(
            array
                .get_index_i64(2)
                .as_any()
                .downcast_ref::<BoolBox>()
                .unwrap()
                .value
        );
        assert!(array.get_index_i64(3).as_any().is::<NullBox>());
    })
    .unwrap();
    assert!(frame.diagnostics().unwrap().0.is_none());

    let typed = OwnedArray::new(&mut frame);
    assert_eq!(
        unsafe { wire::claim(pointer(&mut frame), 33, typed.0, ELEMENT_I64) },
        0
    );
    assert_eq!(unsafe { wire::i64(pointer(&mut frame), 34, typed.0, 7) }, 0);
    let text = publish_string_v1("rejected".into()).unwrap();
    assert_eq!(
        unsafe { wire::dynamic(pointer(&mut frame), 35, typed.0, text.raw_v1()) },
        1
    );
    assert_eq!(
        primary(&frame),
        (ARRAY_APPEND_ELEMENT_MISMATCH, 35, [TYPE_MISMATCH, 0])
    );
    assert_eq!(typed.values(), ["7"]);
    assert_eq!(text.text_snapshot_v1().unwrap(), "rejected");
    text.end_v1().unwrap();
}

#[test]
fn dynamic_carrier_array_wire_transfers_exactly_once_and_ends_by_owner() {
    #[repr(C)]
    struct Descriptor { version: u32, reserved: u32 }
    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let other_array = OwnedArray::new(&mut frame);
    let descriptor = Descriptor { version: 1, reserved: 0 };
    let descriptor = (&descriptor as *const Descriptor).cast();
    let ptr = pointer(&mut frame);
    unsafe {
        assert_eq!(wire::carrier_claim(ptr, 43, array.0, descriptor), 0);
        assert_eq!(wire::carrier_claim(ptr, 44, other_array.0, descriptor), 0);
        assert_eq!(wire::carrier_end(ptr, 47, array.0, descriptor), 0);
        assert_eq!(wire::carrier_end(ptr, 48, other_array.0, descriptor), 0);
    }
    assert!(handles::get(array.0 as u64).is_none());
    assert!(handles::get(other_array.0 as u64).is_none());
}

#[test]
fn checked_array_error_mapping_rejects_unknown_vocabulary_without_recording() {
    let mut frame = FaultFrame::new();
    assert_eq!(
        record(
            &mut frame,
            claim_diagnostic(
                TypedArrayRuntimeContractError::ExistingElementMismatch {
                    index: 0,
                    reason: "runtime-type-mismatch",
                },
                1,
                1
            )
        ),
        1
    );
    assert_eq!(primary(&frame), (201, 1, [0, 1]));
    let before = primary(&frame);
    for error in [
        ArrayPrimitiveWriteError::UnsupportedStorage,
        ArrayPrimitiveWriteError::InvalidIndex,
        ArrayPrimitiveWriteError::ElementContract { reason: "unknown" },
    ] {
        assert_eq!(append_result(&mut frame, 2, Some(Err(error))), 2);
    }
    assert_eq!(
        record(
            &mut frame,
            claim_diagnostic(
                TypedArrayRuntimeContractError::ExistingElementMismatch {
                    index: 0,
                    reason: "unknown",
                },
                3,
                1
            )
        ),
        2
    );
    if usize::BITS > 63 {
        assert_eq!(
            record(
                &mut frame,
                claim_diagnostic(
                    TypedArrayRuntimeContractError::ExistingElementMismatch {
                        index: usize::MAX,
                        reason: "runtime-type-mismatch",
                    },
                    4,
                    1
                )
            ),
            2
        );
    }
    assert_eq!(primary(&frame), before);
    assert_eq!(frame.suppressed_len, 0);
}

#[test]
fn checked_array_c_header_constants_and_signatures_compile() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = manifest.join("tests/checked_array_abi.c");
    let output = std::env::temp_dir().join(format!("nyrt-checked-array-{}.o", std::process::id()));
    let result = std::process::Command::new("cc")
        .args(["-std=c11", "-Wall", "-Werror", "-c"])
        .arg(source)
        .arg("-o")
        .arg(&output)
        .output()
        .expect("C ABI compiler");
    let _ = std::fs::remove_file(output);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn checked_text_array_copies_concat_and_substring_before_ending_their_leases() {
    use crate::exports::fault::checked_string::{self, Operand, OwnedText};

    let _guard = crate::test_support::handle_registry_test_lock();
    let mut frame = FaultFrame::new();
    let array = OwnedArray::new(&mut frame);
    let frame_ptr = pointer(&mut frame);
    let empty = Operand {
        kind: 1,
        reserved: 0,
        bytes: std::ptr::null(),
        len: 0,
        handle: 0,
        token: 0,
        integer: 0,
    };
    let prefix = Operand {
        bytes: b"k".as_ptr(),
        len: 1,
        ..empty
    };
    let source = Operand {
        bytes: b"kitten".as_ptr(),
        len: 6,
        ..empty
    };
    let mut output = OwnedText {
        handle: 0,
        token: 0,
    };
    for index in 0..2 {
        let rhs = Operand {
            kind: 3,
            integer: index,
            ..empty
        };
        assert_eq!(
            unsafe { checked_string::add(frame_ptr, 20, &prefix, &rhs, &mut output) },
            0
        );
        let lease = Operand {
            kind: 2,
            handle: output.handle,
            token: output.token,
            ..empty
        };
        assert_eq!(unsafe { wire::text(frame_ptr, 21, array.0, &lease) }, 0);
        assert_eq!(
            unsafe { checked_string::end(frame_ptr, 22, output.handle, output.token) },
            0
        );
        assert_eq!(unsafe { wire::text(frame_ptr, 23, array.0, &lease) }, 2);
    }
    assert_eq!(
        unsafe { checked_string::substring(frame_ptr, 24, &source, 0, 1, &mut output) },
        0
    );
    let lease = Operand {
        kind: 2,
        handle: output.handle,
        token: output.token,
        ..empty
    };
    assert_eq!(unsafe { wire::text(frame_ptr, 25, array.0, &lease) }, 0);
    assert_eq!(
        unsafe { checked_string::end(frame_ptr, 26, output.handle, output.token) },
        0
    );
    assert_eq!(array.values(), ["k0", "k1", "k"]);

    let mut fault = FaultFrame::new();
    let fault_array = OwnedArray::new(&mut fault);
    let fault_ptr = pointer(&mut fault);
    let tagged_null = Operand { kind: 4, ..empty };
    let old_output = output;
    assert_eq!(
        unsafe { checked_string::add(fault_ptr, 27, &prefix, &tagged_null, &mut output) },
        1
    );
    assert_eq!(primary(&fault), (302, 27, [0, 0]));
    assert_eq!(output, old_output);
    assert!(fault_array.values().is_empty());
    assert_eq!(unsafe { wire::text_end(fault_ptr, 28, fault_array.0) }, 0);
    assert_eq!(primary(&fault), (302, 27, [0, 0]));
    std::mem::forget(fault_array);
}
