//! LLVM provider / AOT emission environment flags (SSOT)

pub fn tlv_shim_disabled() -> bool {
    std::env::var("HAKO_TLV_SHIM").as_deref() != Ok("1")
}

pub fn call_trace_filter_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_CALL_TRACE_FILTER")
}

pub fn call_trace_enabled() -> bool {
    std::env::var("HAKO_CALL_TRACE").as_deref() == Ok("1")
}
