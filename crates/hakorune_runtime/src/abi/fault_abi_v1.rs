//! Generated from spec/runtime/fault_abi_v1.toml by tools/fault_abi_codegen.py.

pub const NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1: u32 = 100;
pub const NYRT_FAULT_REASON_IDENTITY_MISMATCH_V1: u32 = 101;
pub const NYRT_FAULT_REASON_EXIT_CODE_OUT_OF_RANGE_V1: u32 = 102;
pub const NYRT_FAULT_REASON_FIELD_TYPE_MISMATCH_V1: u32 = 103;
pub const NYRT_FAULT_REASON_MAP_NON_SCALAR_READ_V1: u32 = 104;
pub const NYRT_FAULT_REASON_MAP_ARRAY_MISSING_V1: u32 = 105;
pub const NYRT_FAULT_REASON_MAP_ARRAY_BOUNDS_V1: u32 = 106;
pub const NYRT_FAULT_REASON_MAP_ARRAY_NON_ARRAY_V1: u32 = 107;
pub const NYRT_FAULT_REASON_MAP_ARRAY_NON_MAP_V1: u32 = 108;
pub const NYRT_FAULT_REASON_MAP_TEXT_MISSING_V1: u32 = 109;
pub const NYRT_FAULT_REASON_MAP_TEXT_NON_TEXT_V1: u32 = 110;
pub const NYRT_FAULT_REASON_MAP_ARRAY_LENGTH_MISSING_V1: u32 = 111;
pub const NYRT_FAULT_REASON_MAP_ARRAY_LENGTH_NON_ARRAY_V1: u32 = 112;
pub const NYRT_FAULT_REASON_FIELD_RANGE_V1: u32 = 113;
pub const NYRT_FAULT_REASON_MAP_SCALAR_MISSING_V1: u32 = 114;
pub const NYRT_FAULT_REASON_RETURN_CONTRACT_VIOLATION_V1: u32 = 115;
pub const NYRT_FAULT_REASON_UNSUPPORTED_PROCESS_RESULT_V1: u32 = 116;
pub const NYRT_FAULT_REASON_ARRAY_CLAIM_CONFLICT_V1: u32 = 200;
pub const NYRT_FAULT_REASON_ARRAY_EXISTING_ELEMENT_MISMATCH_V1: u32 = 201;
pub const NYRT_FAULT_REASON_ARRAY_APPEND_ELEMENT_MISMATCH_V1: u32 = 202;
pub const NYRT_FAULT_REASON_ARRAY_SET_ELEMENT_MISMATCH_V1: u32 = 203;
pub const NYRT_FAULT_REASON_ARRAY_SET_BOUNDS_V1: u32 = 204;
pub const NYRT_FAULT_REASON_OWNED_STORAGE_ALLOCATION_FAILED_V1: u32 = 205;
pub const NYRT_FAULT_REASON_STRING_WRITE_FAILED_V1: u32 = 300;
pub const NYRT_FAULT_REASON_STRING_ALLOCATION_FAILED_V1: u32 = 301;
pub const NYRT_FAULT_REASON_STRING_TYPE_ERROR_V1: u32 = 302;
pub const NYRT_FAULT_REASON_DYNAMIC_INVOCATION_V1: u32 = 400;

pub const NYRT_DYNAMIC_TAG_NULL_V1: u32 = 0;
pub const NYRT_DYNAMIC_TAG_I64_V1: u32 = 1;
pub const NYRT_DYNAMIC_TAG_BOOL_V1: u32 = 2;
pub const NYRT_DYNAMIC_TAG_HANDLE_V1: u32 = 3;
pub const NYRT_DYNAMIC_TAG_TEXT_V1: u32 = 4;
pub const NYRT_DYNAMIC_TAG_TYPED_STORE_BORROW_V1: u32 = 5;

pub const NYRT_DYNAMIC_INVOCATION_TAGGED_V1: u32 = 1;
pub const NYRT_DYNAMIC_INVOCATION_I64_V1: u32 = 2;
pub const NYRT_DYNAMIC_INVOCATION_BOOL_V1: u32 = 3;
pub const NYRT_DYNAMIC_INVOCATION_CARRIER_V1: u32 = 4;

pub const NYRT_STRING_STATIC_TEXT_V1: u32 = 1;
pub const NYRT_STRING_OWNED_TEXT_V1: u32 = 2;
pub const NYRT_STRING_NORMAL_INTEGER_V1: u32 = 3;
pub const NYRT_STRING_TAGGED_DYNAMIC_V1: u32 = 4;
pub const NYRT_STRING_DYNAMIC_CARRIER_V1: u32 = 5;

pub const NYRT_ARRAY_OWNED_PROFILE_INDEXED_SAFE_MUTEX_V1: u32 = 1;
pub const NYRT_ARRAY_OWNED_PROFILE_INDEXED_SINGLE_THREAD_V1: u32 = 2;
pub const NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1: u32 = 3;

pub const NYRT_FAULT_NORMAL_V1: u32 = 0;
pub const NYRT_FAULT_FAULT_V1: u32 = 1;
pub const NYRT_FAULT_INVALID_CONTRACT_V1: u32 = 2;

pub const NYRT_PROCESS_FAULT_EXIT_V1: i32 = 70;

#[macro_export]
macro_rules! nyrt_map_counted_install_symbol_v1 {
    () => { "nyash.map.checked_install_residence_v2" };
}
pub const NYRT_MAP_COUNTED_INSTALL_SYMBOL_V1: &str = nyrt_map_counted_install_symbol_v1!();

#[macro_export]
macro_rules! nyrt_map_counted_read_symbol_v1 {
    () => { "nyash.map.checked_borrow_indexed_v1" };
}
pub const NYRT_MAP_COUNTED_READ_SYMBOL_V1: &str = nyrt_map_counted_read_symbol_v1!();

#[macro_export]
macro_rules! nyrt_map_counted_archive_section_v1 {
    () => { ".nyash.map_counted_residence.v1" };
}
pub const NYRT_MAP_COUNTED_ARCHIVE_SECTION_V1: &str = nyrt_map_counted_archive_section_v1!();
pub const NYRT_MAP_COUNTED_INSTALL_OPERATION_V1: &str = "map_install_residence";
pub const NYRT_MAP_COUNTED_READ_OPERATION_V1: &str = "map_borrow_residence";
