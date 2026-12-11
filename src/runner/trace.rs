//! Runner tracing helpers (verbose-guarded)

use hakorune_runtime::runtime::get_global_ring0;

#[macro_export]
macro_rules! cli_v {
    ($($arg:tt)*) => {{
        if hakorune_runtime::config::env::cli_verbose() {
            hakorune_runtime::runtime::get_global_ring0().log.debug(&format!($($arg)*));
        }
    }};
}

/// Unstructured trace output function used by pipeline helpers
pub fn log<S: AsRef<str>>(msg: S) {
    get_global_ring0().log.debug(msg.as_ref());
}
