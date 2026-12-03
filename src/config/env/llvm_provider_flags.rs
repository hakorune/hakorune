//! LLVM provider / AOT emission environment flags (SSOT)

use super::{env_bool, warn_alias_once};

/// Path to ny-llvmc compiler (NYASH_NY_LLVM_COMPILER).
pub fn ny_llvm_compiler_path() -> Option<String> {
    std::env::var("NYASH_NY_LLVM_COMPILER")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Enable LLVM C-API provider (NYASH_LLVM_USE_CAPI=1).
pub fn llvm_use_capi() -> bool {
    llvm_use_capi_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

/// Enable external provider C-ABI (HAKO_V1_EXTERN_PROVIDER_C_ABI=1).
pub fn extern_provider_c_abi() -> bool {
    extern_provider_c_abi_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

/// Provider selector for MIR→obj compat keeps (HAKO_LLVM_EMIT_PROVIDER=llvmlite|ny-llvmc).
pub fn llvm_emit_provider() -> Option<String> {
    std::env::var("HAKO_LLVM_EMIT_PROVIDER")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// AOT FFI library path (HAKO_AOT_FFI_LIB).
pub fn aot_ffi_lib_path() -> Option<String> {
    std::env::var("HAKO_AOT_FFI_LIB")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// AOT FFI enable env snapshot (HAKO_AOT_USE_FFI).
pub fn aot_use_ffi_env() -> Option<String> {
    std::env::var("HAKO_AOT_USE_FFI").ok()
}

pub(crate) fn backend_compile_recipe_env() -> Result<String, std::env::VarError> {
    backend_compile_recipe_os_env()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

pub(crate) fn backend_compat_replay_env() -> Result<String, std::env::VarError> {
    backend_compat_replay_os_env()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

pub(crate) fn capi_pure_env() -> Result<String, std::env::VarError> {
    capi_pure_os_env()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

/// Backend compile recipe selector (HAKO_BACKEND_COMPILE_RECIPE).
pub fn backend_compile_recipe() -> Option<String> {
    backend_compile_recipe_env()
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Backend compat replay selector (HAKO_BACKEND_COMPAT_REPLAY).
pub fn backend_compat_replay() -> Option<String> {
    backend_compat_replay_env()
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Backend acceptance-case bridge selector (HAKO_BACKEND_ACCEPTANCE_CASE).
pub fn backend_acceptance_case() -> Option<String> {
    std::env::var("HAKO_BACKEND_ACCEPTANCE_CASE")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Backend transport-owner bridge selector (HAKO_BACKEND_TRANSPORT_OWNER).
pub fn backend_transport_owner() -> Option<String> {
    std::env::var("HAKO_BACKEND_TRANSPORT_OWNER")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Backend legacy-daily allowance bridge selector (HAKO_BACKEND_LEGACY_DAILY_ALLOWED).
pub fn backend_legacy_daily_allowed() -> Option<String> {
    std::env::var("HAKO_BACKEND_LEGACY_DAILY_ALLOWED")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Canonical caller-side backend codegen defaults.
///
/// Daily callers may pass explicit values. Compat callers may leave either
/// field empty, in which case the current env override is applied here.
pub fn backend_codegen_request_defaults(
    compile_recipe: Option<String>,
    compat_replay: Option<String>,
) -> (Option<String>, Option<String>) {
    (
        compile_recipe.or_else(backend_compile_recipe),
        compat_replay.or_else(backend_compat_replay),
    )
}

/// Pure-first compile request for the current backend recipe.
/// Recipe-aware callers may bind an explicit pure-first FFI export from this.
pub fn backend_recipe_requests_pure_first() -> bool {
    let legacy_capi_pure = capi_pure_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled);
    if legacy_capi_pure {
        warn_alias_once("HAKO_CAPI_PURE", "HAKO_BACKEND_COMPILE_RECIPE=pure-first");
    }
    matches!(backend_compile_recipe().as_deref(), Some("pure-first"))
}

/// AOT ldflags override (HAKO_AOT_LDFLAGS).
pub fn aot_ldflags() -> Option<String> {
    std::env::var("HAKO_AOT_LDFLAGS")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn backend_compile_recipe_os_env() -> Option<std::ffi::OsString> {
    std::env::var_os("HAKO_BACKEND_COMPILE_RECIPE")
}

fn backend_compat_replay_os_env() -> Option<std::ffi::OsString> {
    std::env::var_os("HAKO_BACKEND_COMPAT_REPLAY")
}

fn capi_pure_os_env() -> Option<std::ffi::OsString> {
    std::env::var_os("HAKO_CAPI_PURE")
}

fn llvm_link_whole_archive_env() -> Result<String, std::env::VarError> {
    llvm_link_whole_archive_os_env()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

fn llvm_link_whole_archive_os_env() -> Option<std::ffi::OsString> {
    std::env::var_os("NYASH_LLVM_LINK_WHOLE_ARCHIVE")
}

fn llvm_link_gc_sections_env() -> Result<String, std::env::VarError> {
    llvm_link_gc_sections_os_env()
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

fn llvm_link_gc_sections_os_env() -> Option<std::ffi::OsString> {
    std::env::var_os("NYASH_LLVM_LINK_GC_SECTIONS")
}

/// Whether ny-llvmc links libnyash_kernel.a with `--whole-archive`.
///
/// Env:
/// - `NYASH_LLVM_LINK_WHOLE_ARCHIVE=1` keeps the current link shape.
/// - `NYASH_LLVM_LINK_WHOLE_ARCHIVE=0` links the runtime archive normally,
///   which is useful for perf/startup probes that want smaller executables.
pub fn aot_link_whole_archive() -> bool {
    match llvm_link_whole_archive_env()
        .ok()
        .as_deref()
        .map(|v| v.trim().to_ascii_lowercase())
    {
        None => true,
        Some(ref v) if v == "1" || v == "true" || v == "on" => true,
        Some(ref v) if v == "0" || v == "false" || v == "off" => false,
        Some(invalid) => {
            eprintln!(
                "[freeze:contract][ny-llvmc/link/whole-archive] NYASH_LLVM_LINK_WHOLE_ARCHIVE='{}' (allowed: 1|0|true|false|on|off)",
                invalid
            );
            std::process::exit(1);
        }
    }
}

/// Whether ny-llvmc passes `--gc-sections` when linking AOT exe.
///
/// Env:
/// - `NYASH_LLVM_LINK_GC_SECTIONS=1` enables linker garbage collection.
/// - `NYASH_LLVM_LINK_GC_SECTIONS=0` keeps the default link shape.
pub fn aot_link_gc_sections() -> bool {
    match llvm_link_gc_sections_env()
        .ok()
        .as_deref()
        .map(|v| v.trim().to_ascii_lowercase())
    {
        None => false,
        Some(ref v) if v == "1" || v == "true" || v == "on" => true,
        Some(ref v) if v == "0" || v == "false" || v == "off" => false,
        Some(invalid) => {
            eprintln!(
                "[freeze:contract][ny-llvmc/link/gc-sections] NYASH_LLVM_LINK_GC_SECTIONS='{}' (allowed: 1|0|true|false|on|off)",
                invalid
            );
            std::process::exit(1);
        }
    }
}

pub(crate) fn tlv_shim_disabled() -> bool {
    std::env::var("HAKO_TLV_SHIM").as_deref() != Ok("1")
}

pub(crate) fn extern_provider_enabled() -> bool {
    extern_provider_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

pub(crate) fn call_trace_filter_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_CALL_TRACE_FILTER")
}

pub(crate) fn llvm_use_capi_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_LLVM_USE_CAPI")
}

pub(crate) fn extern_provider_c_abi_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_V1_EXTERN_PROVIDER_C_ABI")
}

pub(crate) fn emit_exe_nyrt_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_EMIT_EXE_NYRT")
}

pub(crate) fn call_trace_enabled() -> bool {
    std::env::var("HAKO_CALL_TRACE").as_deref() == Ok("1")
}

pub(crate) fn llvm_exe_libs() -> Option<String> {
    super::env_string("NYASH_LLVM_EXE_LIBS")
}

pub(crate) fn compat_capi_link_enabled() -> bool {
    llvm_use_capi_env().as_deref() == Ok("1") && extern_provider_c_abi_env().as_deref() == Ok("1")
}

fn extern_provider_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_V1_EXTERN_PROVIDER")
}

pub(crate) fn extern_provider_literal_enabled() -> bool {
    extern_provider_env().as_deref() == Ok("1")
}

pub(crate) fn llvm_pyvm_env() -> Result<String, std::env::VarError> {
    std::env::var("SMOKES_USE_PYVM")
}

pub(crate) fn llvm_pyvm_requested() -> bool {
    llvm_pyvm_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

pub(crate) fn llc_tool_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_NY_LLVM_LLC_TOOL")
}

pub(crate) fn opt_tool_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_NY_LLVM_OPT_TOOL")
}

pub(crate) fn llc_flags_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_NY_LLVM_LLC_FLAGS")
}

/// C-ABI trace (HAKO_CABI_TRACE=1).
pub fn cabi_trace() -> bool {
    env_bool("HAKO_CABI_TRACE")
}

#[cfg(test)]
mod tests {
    use super::backend_codegen_request_defaults;
    use std::ffi::OsString;
    use std::sync::{Mutex, OnceLock};

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .expect("env lock")
    }

    struct EnvRestore {
        compile_recipe: Option<OsString>,
        compat_replay: Option<OsString>,
        acceptance_case: Option<OsString>,
        transport_owner: Option<OsString>,
        legacy_daily_allowed: Option<OsString>,
        legacy_capi_pure: Option<OsString>,
        link_whole_archive: Option<OsString>,
        link_gc_sections: Option<OsString>,
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            match self.compile_recipe.take() {
                Some(v) => std::env::set_var("HAKO_BACKEND_COMPILE_RECIPE", v),
                None => std::env::remove_var("HAKO_BACKEND_COMPILE_RECIPE"),
            }
            match self.compat_replay.take() {
                Some(v) => std::env::set_var("HAKO_BACKEND_COMPAT_REPLAY", v),
                None => std::env::remove_var("HAKO_BACKEND_COMPAT_REPLAY"),
            }
            match self.acceptance_case.take() {
                Some(v) => std::env::set_var("HAKO_BACKEND_ACCEPTANCE_CASE", v),
                None => std::env::remove_var("HAKO_BACKEND_ACCEPTANCE_CASE"),
            }
            match self.transport_owner.take() {
                Some(v) => std::env::set_var("HAKO_BACKEND_TRANSPORT_OWNER", v),
                None => std::env::remove_var("HAKO_BACKEND_TRANSPORT_OWNER"),
            }
            match self.legacy_daily_allowed.take() {
                Some(v) => std::env::set_var("HAKO_BACKEND_LEGACY_DAILY_ALLOWED", v),
                None => std::env::remove_var("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            }
            match self.legacy_capi_pure.take() {
                Some(v) => std::env::set_var("HAKO_CAPI_PURE", v),
                None => std::env::remove_var("HAKO_CAPI_PURE"),
            }
            match self.link_whole_archive.take() {
                Some(v) => std::env::set_var("NYASH_LLVM_LINK_WHOLE_ARCHIVE", v),
                None => std::env::remove_var("NYASH_LLVM_LINK_WHOLE_ARCHIVE"),
            }
            match self.link_gc_sections.take() {
                Some(v) => std::env::set_var("NYASH_LLVM_LINK_GC_SECTIONS", v),
                None => std::env::remove_var("NYASH_LLVM_LINK_GC_SECTIONS"),
            }
        }
    }

    #[test]
    fn backend_codegen_request_defaults_preserves_explicit_values() {
        let _guard = env_lock();
        let (compile_recipe, compat_replay) = backend_codegen_request_defaults(
            Some("pure-first".to_string()),
            Some("harness".to_string()),
        );
        assert_eq!(compile_recipe.as_deref(), Some("pure-first"));
        assert_eq!(compat_replay.as_deref(), Some("harness"));
    }

    #[test]
    fn backend_codegen_request_defaults_fills_missing_from_env() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::set_var("HAKO_BACKEND_COMPILE_RECIPE", "pure-first");
        std::env::set_var("HAKO_BACKEND_COMPAT_REPLAY", "harness");

        let (compile_recipe, compat_replay) = backend_codegen_request_defaults(None, None);
        assert_eq!(compile_recipe.as_deref(), Some("pure-first"));
        assert_eq!(compat_replay.as_deref(), Some("harness"));
    }

    #[test]
    fn backend_owner_bridge_fields_ignore_empty_values() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };

        std::env::set_var(
            "HAKO_BACKEND_ACCEPTANCE_CASE",
            "hello-simple-llvm-native-probe-v1",
        );
        std::env::set_var("HAKO_BACKEND_TRANSPORT_OWNER", "hako_ll_emitter");
        std::env::set_var("HAKO_BACKEND_LEGACY_DAILY_ALLOWED", "no");
        assert_eq!(
            super::backend_acceptance_case().as_deref(),
            Some("hello-simple-llvm-native-probe-v1")
        );
        assert_eq!(
            super::backend_transport_owner().as_deref(),
            Some("hako_ll_emitter")
        );
        assert_eq!(super::backend_legacy_daily_allowed().as_deref(), Some("no"));

        std::env::set_var("HAKO_BACKEND_ACCEPTANCE_CASE", "");
        std::env::set_var("HAKO_BACKEND_TRANSPORT_OWNER", " ");
        std::env::set_var("HAKO_BACKEND_LEGACY_DAILY_ALLOWED", "");
        assert_eq!(super::backend_acceptance_case(), None);
        assert_eq!(super::backend_transport_owner(), None);
        assert_eq!(super::backend_legacy_daily_allowed(), None);
    }

    #[test]
    fn backend_recipe_requests_pure_first_ignores_legacy_alias() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::remove_var("HAKO_BACKEND_COMPILE_RECIPE");
        std::env::set_var("HAKO_CAPI_PURE", "1");

        assert!(!super::backend_recipe_requests_pure_first());
    }

    #[test]
    fn aot_link_whole_archive_defaults_to_enabled() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::remove_var("NYASH_LLVM_LINK_WHOLE_ARCHIVE");
        assert!(super::aot_link_whole_archive());
    }

    #[test]
    fn aot_link_whole_archive_accepts_disable_aliases() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::set_var("NYASH_LLVM_LINK_WHOLE_ARCHIVE", "0");
        assert!(!super::aot_link_whole_archive());
    }

    #[test]
    fn aot_link_gc_sections_defaults_to_disabled() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::remove_var("NYASH_LLVM_LINK_GC_SECTIONS");
        assert!(!super::aot_link_gc_sections());
    }

    #[test]
    fn aot_link_gc_sections_accepts_enable_aliases() {
        let _guard = env_lock();
        let _restore = EnvRestore {
            compile_recipe: backend_compile_recipe_os_env(),
            compat_replay: backend_compat_replay_os_env(),
            acceptance_case: std::env::var_os("HAKO_BACKEND_ACCEPTANCE_CASE"),
            transport_owner: std::env::var_os("HAKO_BACKEND_TRANSPORT_OWNER"),
            legacy_daily_allowed: std::env::var_os("HAKO_BACKEND_LEGACY_DAILY_ALLOWED"),
            legacy_capi_pure: capi_pure_os_env(),
            link_whole_archive: llvm_link_whole_archive_os_env(),
            link_gc_sections: llvm_link_gc_sections_os_env(),
        };
        std::env::set_var("NYASH_LLVM_LINK_GC_SECTIONS", "1");
        assert!(super::aot_link_gc_sections());
    }
}
