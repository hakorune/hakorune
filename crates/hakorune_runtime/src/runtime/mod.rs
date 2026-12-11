//! Nyashランタイムモジュール
//!
//! プラグインシステムとBox管理の中核

pub mod allocator_hook_dry_run;
pub mod allocator_provider_activation;
pub mod allocator_provider_activation_decision;
pub mod allocator_provider_activation_safety;
pub(crate) mod allocator_provider_diagnostic_inactive;
pub mod allocator_provider_manifest;
pub mod allocator_provider_proof_bundle_consumption;
pub(crate) mod allocator_provider_proof_validation;
pub mod allocator_provider_registry;
pub(crate) mod allocator_provider_registry_common;
#[cfg(test)]
mod allocator_provider_registry_facade_tests;
pub mod allocator_provider_registry_snapshot;
pub mod allocator_provider_selection_decision;
pub(crate) mod allocator_provider_toml_helpers;
pub mod box_registry;
pub mod core_box_ids; // Phase 87: CoreBoxId/CoreMethodId 型安全enum
pub mod core_method_aliases; // Phase 29ab: Core method alias SSOT
pub mod core_services; // Phase 91: CoreServices trait 定義
pub mod deprecations;
pub mod dynamic_invocation;
pub mod dynamic_v2_lease;
pub(crate) mod exact_numeric_contract;
pub mod extern_registry; // ExternCall (env.*) 登録・診断用レジストリ
pub mod gc;
pub mod gc_controller;
pub mod gc_mode;
pub mod gc_trace;
mod gc_trigger_policy;
pub mod global_hooks;
pub mod host_handles; // C ABI(TLV) 向け HostHandle レジストリ（ユーザー/内蔵Box受け渡し）
mod host_handles_policy;
pub mod leak_tracker;
pub mod modules_registry;
pub mod nyash_runtime;
pub mod object_identity;
pub mod observe; // Lightweight observability flags (OOB etc.)
pub mod plugin_config;
pub mod plugin_ffi_common;
pub mod plugin_host; // Phase 91: PluginHost skeleton
pub mod plugin_loader_unified;
pub mod plugin_loader_v2;
pub mod provider_lock;
pub mod provider_verify;
pub mod ring0; // Phase 88: Ring0Context - OS API 抽象化レイヤー
pub mod rss_observe;
pub mod runtime_profile; // Phase 109: RuntimeProfile enum (Default/NoFs)
pub mod scheduler;
pub mod semantics;
// The source-bound producer is an intentional caller-zero canary until the
// common-V2 production edge is opened; keep its parked surface warning-free.
pub(crate) mod source_bound_v9_runtime;
// The source-bound scope is a caller-zero lifecycle canary until TextEq V10
// opens; keep its parked API warning-free without making it a production arm.
pub(crate) mod text_eq_residence_scope;
pub mod text_formal_abi;
pub(crate) mod text_formal_call_lease;
pub mod text_formal_residence;
pub mod thread_registry;
pub mod type_box_abi; // Phase 12: Nyash ABI (vtable) 雛形
pub mod type_registry; // Versioned generation-checked callable Text formal lane
                       // Deprecation warnings with warn-once guards.
pub mod unified_registry;
// Phase 285LLVM-1: WeakRef Handle レジストリ（bit 63 = 1）
// Phase 12: TypeId→TypeBox 解決（雛形） / env.modules minimal registry
pub mod weak_field;
pub mod weak_handles;
pub mod weak_ref_value;

#[cfg(test)]
mod tests;

pub use box_registry::{get_global_registry, BoxFactoryRegistry, BoxProvider};
pub use core_box_ids::{CoreBoxCategory, CoreBoxId, CoreMethodId}; // Phase 87: 型安全enum
pub use plugin_config::PluginConfig;
pub use plugin_host::CoreInitError; // Phase 92: CoreServices 初期化エラー
pub use plugin_loader_unified::{
    get_global_plugin_host, init_global_plugin_host, MethodHandle, PluginHost,
};
pub use plugin_loader_v2::{get_global_loader_v2, init_global_loader_v2, PluginLoaderV2};
pub use ring0::{get_global_ring0, init_global_ring0, Ring0Context}; // Phase 88: Ring0 公開 API
pub use runtime_profile::RuntimeProfile; // Phase 109: RuntimeProfile enum
pub mod cache_versions;
pub mod context_snapshot;
pub use context_snapshot::{ContextBindingSnapshot, ContextSnapshot};
pub use gc::{BarrierKind, GcHooks};
pub use nyash_runtime::{NyashRuntime, NyashRuntimeBuilder};
pub use object_identity::{
    BoxIdentity, FiniOwner,
    ObjectGeneration, ObjectHandle, ObjectIdentityDescriptor, ObjectIdentityKind,
    RootVisibility, WeakObjectHandle,
};
pub use scheduler::{Scheduler, SingleThreadScheduler, WorkerPoolScheduler};
pub use thread_registry::{
    global_thread_registry, ThreadRegistration, ThreadRegistry, ThreadRegistryRole,
    ThreadRegistrySnapshot, WorkerId,
};
pub use unified_registry::init_global_unified_registry;

// Phase 95: CoreServices 用 global accessor
use std::sync::{Arc, OnceLock};
static GLOBAL_CORE_PLUGIN_HOST: OnceLock<Arc<plugin_host::PluginHost>> = OnceLock::new();

pub fn init_core_plugin_host(host: plugin_host::PluginHost) {
    GLOBAL_CORE_PLUGIN_HOST
        .set(Arc::new(host))
        .expect("[Phase 95] CorePluginHost already initialized");
}

/// Phase 98: Safe accessor that returns None if not initialized
pub fn try_get_core_plugin_host() -> Option<Arc<plugin_host::PluginHost>> {
    GLOBAL_CORE_PLUGIN_HOST.get().cloned()
}

/// Phase 98: Helper macro to print using ConsoleService if available, otherwise eprintln
/// Phase 103: Updated to handle Option<Arc<dyn ConsoleService>>
#[macro_export]
macro_rules! console_println {
    ($($arg:tt)*) => {
        if let Some(host) = $crate::runtime::try_get_core_plugin_host() {
            if let Some(ref console) = host.core.console {
                console.println(&format!($($arg)*));
            } else {
                eprintln!($($arg)*);
            }
        } else {
            eprintln!($($arg)*);
        }
    };
}

pub mod provider_diagnostics;
pub mod provider_registry;
