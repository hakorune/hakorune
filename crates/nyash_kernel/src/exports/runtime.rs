// Runtime/GC exports.

use hakorune_runtime::config::storage_modes::{
    array_slot_store_env, typed_object_store_env, ArraySlotStore, TypedObjectStore,
    ARRAY_SLOT_DIRECT_ARRAY_I64_EXACT, ARRAY_SLOT_ENV, TYPED_OBJECT_DIRECT_SLOT_EXACT,
    TYPED_OBJECT_ENV,
};

const REQUIRE_TYPED_OBJECT_DIRECT_SLOT_EXACT: i64 = 1;
const REQUIRE_ARRAY_DIRECT_I64_EXACT: i64 = 2;

fn backend_mode_env_error(
    context: &str,
    key: &str,
    expected: &str,
    value: Result<String, std::env::VarError>,
    admitted: impl FnOnce(&str) -> bool,
) -> Option<String> {
    match value {
        Ok(actual) if admitted(&actual) => None,
        Ok(actual) => Some(format!(
            "[freeze:contract][direct-exact/runtime-mode] {context} expected {key}={expected} got={actual}"
        )),
        Err(_) => Some(format!(
            "[freeze:contract][direct-exact/runtime-mode] {context} expected {key}={expected} got=<unset>"
        )),
    }
}

// Exported as: nyash.runtime.require_backend_modes_i
#[export_name = "nyash.runtime.require_backend_modes_i"]
pub extern "C" fn nyash_runtime_require_backend_modes_i(flags: i64) -> i64 {
    if let Some(message) = backend_modes_error(flags) {
        eprintln!("{message}");
        std::process::exit(hakorune_runtime::abi::fault_abi_v1::NYRT_PROCESS_FAULT_EXIT_V1);
    }
    1
}

#[cfg(test)]
fn require_backend_modes(flags: i64) -> i64 {
    if let Some(message) = backend_modes_error(flags) {
        panic!("{message}");
    }
    1
}

fn backend_modes_error(flags: i64) -> Option<String> {
    if flags & REQUIRE_TYPED_OBJECT_DIRECT_SLOT_EXACT != 0 {
        if let Some(message) = backend_mode_env_error(
            "typed_object_store",
            TYPED_OBJECT_ENV,
            TYPED_OBJECT_DIRECT_SLOT_EXACT,
            typed_object_store_env(),
            |value| TypedObjectStore::from_name(Some(value)) == Ok(TypedObjectStore::DirectSlotExact),
        ) {
            return Some(message);
        }
    }
    if flags & REQUIRE_ARRAY_DIRECT_I64_EXACT != 0 {
        if let Some(message) = backend_mode_env_error(
            "array_slot_store",
            ARRAY_SLOT_ENV,
            ARRAY_SLOT_DIRECT_ARRAY_I64_EXACT,
            array_slot_store_env(),
            |value| ArraySlotStore::from_name(Some(value)) == Some(ArraySlotStore::DirectArrayI64Exact),
        ) {
            return Some(message);
        }
    }
    None
}

// Exported as: nyash.rt.checkpoint
#[export_name = "nyash.rt.checkpoint"]
pub extern "C" fn nyash_rt_checkpoint_export() -> i64 {
    if crate::env_flags::flag_on("NYASH_RUNTIME_CHECKPOINT_TRACE") {
        eprintln!("[nyrt] nyash.rt.checkpoint reached");
    }
    0
}

// Exported as: nyash.gc.barrier_write
#[export_name = "nyash.gc.barrier_write"]
pub extern "C" fn nyash_gc_barrier_write_export(handle_or_ptr: i64) -> i64 {
    let _ = handle_or_ptr;
    if crate::env_flags::flag_on("NYASH_GC_BARRIER_TRACE") {
        eprintln!("[nyrt] nyash.gc.barrier_write h=0x{:x}", handle_or_ptr);
    }
    // Forward to runtime GC hooks when available (Write barrier)
    hakorune_runtime::runtime::global_hooks::gc_barrier(hakorune_runtime::runtime::BarrierKind::Write);
    0
}

// LLVM safepoint exports (llvmlite harness)
// export: ny_safepoint(live_count: i64, live_values: i64*) -> void
#[no_mangle]
pub extern "C" fn ny_safepoint(_live_count: i64, _live_values: *const i64) {
    // For now we ignore live-values; runtime uses cooperative safepoint + poll
    hakorune_runtime::runtime::global_hooks::safepoint_and_poll();
}

// export: ny_check_safepoint() -> void
#[no_mangle]
pub extern "C" fn ny_check_safepoint() {
    hakorune_runtime::runtime::global_hooks::safepoint_and_poll();
}

#[cfg(test)]
mod tests {
    use super::*;
    use hakorune_runtime::test_support::ScopedTestConfig;

    #[test]
    fn direct_exact_runtime_mode_accepts_matching_env() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_TYPED_OBJECT_STORE", Some("direct_slot_exact")),
            ("HAKO_ARRAY_SLOT_STORE", Some("direct_array_i64_exact")),
        ]);

        assert_eq!(
            require_backend_modes(
                REQUIRE_TYPED_OBJECT_DIRECT_SLOT_EXACT | REQUIRE_ARRAY_DIRECT_I64_EXACT,
            ),
            1
        );
    }

    #[test]
    #[should_panic(expected = "[freeze:contract][direct-exact/runtime-mode]")]
    fn direct_exact_runtime_mode_rejects_missing_typed_env() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_TYPED_OBJECT_STORE", None),
            ("HAKO_ARRAY_SLOT_STORE", Some("direct_array_i64_exact")),
        ]);

        let _ = require_backend_modes(REQUIRE_TYPED_OBJECT_DIRECT_SLOT_EXACT);
    }

    #[test]
    #[should_panic(expected = "[freeze:contract][direct-exact/runtime-mode]")]
    fn direct_exact_runtime_mode_rejects_missing_array_env() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_TYPED_OBJECT_STORE", Some("direct_slot_exact")),
            ("HAKO_ARRAY_SLOT_STORE", None),
        ]);

        let _ = require_backend_modes(REQUIRE_ARRAY_DIRECT_I64_EXACT);
    }
}
