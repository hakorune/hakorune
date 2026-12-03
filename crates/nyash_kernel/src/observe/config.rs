use std::sync::OnceLock;

static PERF_OBSERVE_ENABLED: OnceLock<bool> = OnceLock::new();

pub(crate) fn enabled() -> bool {
    crate::env_flags::flag_parsed_cached(
        &PERF_OBSERVE_ENABLED,
        "NYASH_PERF_COUNTERS",
        crate::env_flags::parse_trueish,
    )
}
