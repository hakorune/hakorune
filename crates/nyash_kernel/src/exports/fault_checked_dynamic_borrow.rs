//! Synchronous caller-owned carrier borrow for the original tagged formal ABI.
use hakorune_runtime::abi::fault_abi_v1::{
    NYRT_DYNAMIC_TAG_NULL_V1, NYRT_DYNAMIC_TAG_F64_V1,
    NYRT_DYNAMIC_TAG_I64_V1,
    NYRT_DYNAMIC_TAG_BOOL_V1,
};
use super::{BORROWED_TEXT_TAG, DynamicCarrierTokenV1, FaultFrame, Status};
use crate::fault::checked_string::Operand as TextOperand;
use hakorune_runtime::runtime::dynamic_invocation::DynamicCarrierBorrowV1 as Borrow;
use std::ffi::c_void;

/// On Normal only, prepare one original tag/payload. For Text the payload
/// points at the caller's descriptor and borrows the same live token.
#[export_name = "nyash.dynamic.checked_borrow_tagged_v1"]
pub unsafe extern "C" fn borrow_tagged(
    storage: *mut c_void,
    _site: u64,
    raw: u64,
    text: *mut TextOperand,
    tag: *mut u32,
    payload: *mut u64,
) -> u32 {
    let invalid = Status::InvalidContract as u32;
    if text.is_null()
        || !text.is_aligned()
        || tag.is_null()
        || !tag.is_aligned()
        || payload.is_null()
        || !payload.is_aligned()
        || unsafe { FaultFrame::borrow_mut(storage) }.is_err()
    {
        return invalid;
    }
    let Ok(token) = DynamicCarrierTokenV1::from_raw_v1(raw) else {
        return invalid;
    };
    let (tag_value, payload_value) = match token.borrow_sync_v1() {
        Ok(Borrow::Null) => (NYRT_DYNAMIC_TAG_NULL_V1, 0),
        Ok(Borrow::Integer(value)) => (NYRT_DYNAMIC_TAG_I64_V1, value as u64),
        Ok(Borrow::Bool(value)) => (NYRT_DYNAMIC_TAG_BOOL_V1, u64::from(value)),
        Ok(Borrow::Float(value)) => (NYRT_DYNAMIC_TAG_F64_V1, value.to_bits()),
        Ok(Borrow::Text(_)) => {
            unsafe { text.write(TextOperand::borrow_carrier(raw)) };
            (BORROWED_TEXT_TAG, text.addr() as u64)
        }
        Ok(Borrow::Unsupported) | Err(_) => return invalid,
    };
    unsafe {
        tag.write(tag_value);
        payload.write(payload_value);
    }
    Status::Normal as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{FaultFrame, checked_string};
    use hakorune_runtime::runtime::dynamic_invocation as invocation;

    #[test]
    fn synchronous_borrow_returns_original_tags_and_keeps_the_token_live() {
        let mut frame = FaultFrame::new();
        let storage = (&mut frame as *mut FaultFrame).cast();
        let mut text = TextOperand::borrow_carrier(0);
        let (mut tag, mut payload) = (17, 19);
        use hakorune_runtime::box_trait::{BoolBox, IntegerBox, NyashBox};
        use hakorune_runtime::boxes::NullBox;
        let values: [(Box<dyn NyashBox>, (u32, u64)); 3] = [
            (Box::new(NullBox::new()), (0, 0)),
            (Box::new(IntegerBox::new(-3)), (1, (-3i64) as u64)),
            (Box::new(BoolBox::new(true)), (2, 1)),
        ];
        for (value, expected) in values {
            let token = invocation::publish_array_get_v1(value).unwrap();
            assert_eq!(
                unsafe {
                    borrow_tagged(
                        storage,
                        1,
                        token.raw_v1(),
                        &mut text,
                        &mut tag,
                        &mut payload,
                    )
                },
                0
            );
            assert_eq!((tag, payload), expected);
            assert_eq!(text.token, 0);
            token.end_v1().unwrap();
        }

        let token = invocation::publish_string_v1("猫é".into()).unwrap();
        let raw = token.raw_v1();
        assert_eq!(
            unsafe { borrow_tagged(storage, 1, raw, &mut text, &mut tag, &mut payload) },
            0
        );
        assert_eq!((tag, payload), (4, (&raw const text).addr() as u64));
        assert_eq!(text.token, raw);
        let mut count = -1;
        assert_eq!(
            unsafe { checked_string::code_point_count(&text, &mut count) },
            0
        );
        assert_eq!(count, 2);
        let operand = super::super::Operand {
            kind: super::super::TAGGED,
            tag,
            payload,
        };
        let mut length_result = 0;
        assert_eq!(
            unsafe {
                super::super::invoke(
                    storage,
                    2,
                    &operand,
                    b"length".as_ptr(),
                    6,
                    std::ptr::null(),
                    0,
                    &mut length_result,
                )
            },
            0
        );
        let length_result = DynamicCarrierTokenV1::from_raw_v1(length_result).unwrap();
        assert_eq!(length_result.integer_payload_v1().unwrap(), 2);
        length_result.end_v1().unwrap();
        token.end_v1().unwrap();
        assert_eq!(
            unsafe { checked_string::code_point_count(&text, &mut count) },
            2
        );
        let previous = (tag, payload, text.token);
        let object =
            invocation::publish_array_get_v1(Box::new(hakorune_runtime::boxes::array::ArrayBox::new()))
                .unwrap();
        for invalid in [raw, 17, object.raw_v1()] {
            assert_eq!(
                unsafe { borrow_tagged(storage, 1, invalid, &mut text, &mut tag, &mut payload) },
                2
            );
            assert_eq!((tag, payload, text.token), previous);
        }
        object.end_v1().unwrap();
    }
}
