// Plugin-side runtime surface.
// Keep public host-service glue visible here and keep route helpers local to
// the modules that own them.

mod alias_export;
pub mod array;
mod array_compat;
mod array_direct_i64_buffer;
mod array_handle_cache;
pub(crate) use array_handle_cache::with_array_box_direct;
mod array_runtime_aliases;
mod array_slot_append;
pub(crate) mod array_slot_backend;
mod array_slot_capacity;
mod array_slot_insert;
mod array_slot_load;
mod array_slot_store;
mod array_string_slot;
mod array_text_write_txn;
pub mod birth;
pub mod console;
pub mod future;
mod handle_cache;
pub mod instance;
pub mod intarray;
pub mod invoke;
pub mod invoke_core;
pub mod map;
mod map_aliases;
pub(crate) mod map_compat;
mod map_key_codec;
mod map_key_domain;
mod map_literal;
mod map_probe;
mod map_runtime_data;
mod map_slot_load;
mod map_slot_mutate;
mod map_slot_store;
pub(crate) mod module_string_dispatch;
mod plugin_box_value;
pub mod runtime_data;
pub mod semantics;
pub mod string;
mod value_codec;
pub(crate) mod value_demand;
pub(crate) mod value_lane;

// Public plugin ABI re-export inventory.
// These glob exports preserve crate-root ABI symbols. Do not prune them until
// the target module has an explicit symbol inventory or wiring test.
pub use array::*;
pub use birth::*;
pub use console::*;
pub use future::*;
pub use instance::*;
pub use intarray::*;
pub use invoke::*;
pub use invoke_core::*;
pub use map::*;
pub(crate) use plugin_box_value::{
    encode_plugin_box_value, encode_tagged_value, MissingHandleEncoding,
};
pub use runtime_data::*;
pub use semantics::*;
pub use string::*;
pub use value_codec::KernelTextSlot;
pub(crate) use value_codec::KernelTextSlotState;
pub(crate) use value_codec::{
    freeze_owned_bytes_with_site, freeze_owned_string_into_slot, issue_fresh_handle,
    materialize_owned_string, owned_string_from_handle, publish_kernel_text_slot,
    publish_owned_bytes_with_reason_and_site, publish_owned_text_handle_with_reason_and_site,
    with_kernel_text_slot_text, PublishReason, StringPublishSite, TextRef,
};

#[cfg(test)]
mod wiring_tests {
    #[test]
    fn b3_public_wiring_contract_compiles() {
        // B3-closeout lock: keep future/invoke public entry wiring stable.
        // These bindings intentionally fail to compile if crate-root re-export changes.
        let _future_spawn_method_h: extern "C" fn(
            i64,
            i64,
            i64,
            i64,
            *const i64,
            *const i64,
        ) -> i64 = crate::nyash_future_spawn_method_h;
        let _future_spawn_instance3_i64: extern "C" fn(i64, i64, i64, i64) -> i64 =
            crate::nyash_future_spawn_instance3_i64;
        let _env_future_spawn_instance: extern "C" fn(i64, i64, i64, i64) -> i64 =
            crate::env_future_spawn_instance;
        let _env_future_new: extern "C" fn(i64) -> i64 = crate::env_future_new;
        let _env_future_set: extern "C" fn(i64, i64) -> i64 = crate::env_future_set;
        let _env_future_await: extern "C" fn(i64) -> i64 = crate::env_future_await;
        let _future_delay_i64: extern "C" fn(i64) -> i64 = crate::nyash_future_delay_i64;

        let _invoke3_i64: extern "C" fn(i64, i64, i64, i64, i64, i64) -> i64 =
            crate::nyash_plugin_invoke3_i64;
        let _invoke3_f64: extern "C" fn(i64, i64, i64, i64, i64, i64) -> f64 =
            crate::nyash_plugin_invoke3_f64;
        let _invoke_by_name_i64: extern "C" fn(i64, *const i8, i64, i64, i64) -> i64 =
            crate::nyash_plugin_invoke_by_name_i64;
        let _invoke3_tagged_i64: extern "C" fn(
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
        ) -> i64 = crate::nyash_plugin_invoke3_tagged_i64;
        let _invoke_tagged_v_i64: extern "C" fn(i64, i64, i64, i64, *const i64, *const i64) -> i64 =
            crate::nyash_plugin_invoke_tagged_v_i64;

        let _ = (
            _future_spawn_method_h,
            _future_spawn_instance3_i64,
            _env_future_spawn_instance,
            _env_future_new,
            _env_future_set,
            _env_future_await,
            _future_delay_i64,
            _invoke3_i64,
            _invoke3_f64,
            _invoke_by_name_i64,
            _invoke3_tagged_i64,
            _invoke_tagged_v_i64,
        );
    }
}
