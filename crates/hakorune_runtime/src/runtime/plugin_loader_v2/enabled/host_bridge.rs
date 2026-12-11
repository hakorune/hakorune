// Host bridge helpers for TypeBox invoke (v2)

// Numeric plugin ABI adapter signature used by the kernel
pub type InvokeFn = unsafe extern "C" fn(
    u32, /* type_id (for dispatch) */
    u32, /* method_id */
    u32, /* instance_id */
    *const u8,
    usize,
    *mut u8,
    *mut usize,
) -> i32;

// Native v2 per-Box signature
pub type BoxInvokeFn = extern "C" fn(
    u32, /* instance_id */
    u32, /* method_id */
    *const u8,
    usize,
    *mut u8,
    *mut usize,
) -> i32;

// Call per-Box invoke directly with a temporary output buffer
pub fn invoke_alloc_box(
    invoke: BoxInvokeFn,
    method_id: u32,
    instance_id: u32,
    tlv_args: &[u8],
) -> (i32, usize, Vec<u8>) {
    let mut out = vec![0u8; 1024];
    let mut out_len: usize = out.len();
    let code = invoke(
        instance_id,
        method_id,
        tlv_args.as_ptr(),
        tlv_args.len(),
        out.as_mut_ptr(),
        &mut out_len,
    );
    (code, out_len, out)
}

pub fn invoke_alloc_with_route(
    invoke_box: Option<BoxInvokeFn>,
    method_id: u32,
    instance_id: u32,
    tlv_args: &[u8],
) -> (i32, usize, Vec<u8>) {
    let Some(invoke) = invoke_box else {
        // Keep E_PLUGIN parity with the numeric ABI when no route exists.
        return (-5, 0, Vec::new());
    };
    invoke_alloc_box(invoke, method_id, instance_id, tlv_args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoke_alloc_with_route_rejects_missing_per_box_invoke() {
        let got = invoke_alloc_with_route(None, 7, 1, &[]);
        assert_eq!(got, (-5, 0, Vec::new()));
    }
}
