use super::super::*;
use hakorune_runtime::{box_trait::StringBox, runtime::host_handles as handles};

#[test]
fn invoke_by_name_accepts_stage1_using_resolver_module_receiver() {
    let result_handle = dispatch_stage1_module(
        "lang.compiler.entry.using_resolver_box",
        "resolve_for_source",
    );
    assert!(result_handle > 0, "expected StringBox handle");

    let result_object = handles::get(result_handle as u64).expect("result handle");
    let result_string = result_object
        .as_any()
        .downcast_ref::<StringBox>()
        .expect("StringBox result");
    assert_eq!(result_string.value, "");
}

#[test]
fn invoke_by_name_stage1_using_resolver_route_is_stubbed_empty_in_kernel_dispatch() {
    ensure_test_ring0();
    let result_handle = dispatch_stage1_module(
        "lang.compiler.entry.using_resolver_box",
        "resolve_for_source",
    );
    assert!(result_handle > 0, "expected stub StringBox handle");

    let prefix = decode_string_like_handle(result_handle).expect("prefix text");
    assert_eq!(
        prefix, "",
        "kernel direct module dispatch intentionally stubs resolve_for_source"
    );
}
