//! Macro logging SSOT (guarded by env flags)

/// Macro log guard (trace or CLI verbose).
pub fn enabled() -> bool {
    crate::config::env::macro_trace() || hakorune_runtime::config::env::cli_verbose_level_from_env() == 1
}

#[macro_export]
macro_rules! macro_log {
    ($($arg:tt)*) => {
        if $crate::r#macro::log::enabled() {
            $crate::frontend_host::FrontendHostBoundary::log(
                &$crate::frontend_host::RuntimeFrontendHost,
                $crate::frontend_host::FrontendLogLevel::Debug,
                &format!($($arg)*),
            );
        }
    };
}
