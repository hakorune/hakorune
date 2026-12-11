//! Runner/pipeline environment flags and helpers

use super::{env_bool, env_string};

pub fn json_only_flag() -> Option<bool> {
    super::env_flag("NYASH_JSON_ONLY")
}

pub fn json_only_enabled() -> bool {
    json_only_flag().unwrap_or(false)
}

pub fn sched_trace_enabled() -> bool {
    env_bool("NYASH_SCHED_TRACE")
}

/// Whether safepoint bridge should invoke scheduler poll.
///
/// Default: true (keep runtime progress semantics unchanged).
/// Set `NYASH_SCHED_POLL_IN_SAFEPOINT=0` to disable for perf/diagnostic trials.
pub fn sched_poll_in_safepoint() -> bool {
    match env_string("NYASH_SCHED_POLL_IN_SAFEPOINT")
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        None => true,
        Some("1" | "true" | "on") => true,
        Some("0" | "false" | "off") => false,
        Some(invalid) => {
            eprintln!(
                "[freeze:contract][sched/poll_in_safepoint] NYASH_SCHED_POLL_IN_SAFEPOINT='{}' (allowed: 0|1|off|on|false|true)",
                invalid
            );
            std::process::exit(1);
        }
    }
}

pub fn ring0_log_level() -> Option<String> {
    env_string("NYASH_RING0_LOG_LEVEL")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
