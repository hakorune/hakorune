use std::sync::OnceLock;

#[inline(always)]
pub(crate) fn cli_verbose_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    flag_on_cached(&ENABLED, "NYASH_CLI_VERBOSE")
}

pub(crate) const STAGE1_MODULE_DISPATCH_TRACE_ENV: &str = "HAKO_STAGE1_MODULE_DISPATCH_TRACE";

#[inline(always)]
pub(crate) fn stage1_module_dispatch_trace_cached(cell: &'static OnceLock<bool>) -> bool {
    flag_on_cached(cell, STAGE1_MODULE_DISPATCH_TRACE_ENV)
}

#[inline(always)]
pub(crate) fn stage1_dispatch_trace_cached(cell: &'static OnceLock<bool>) -> bool {
    flag_any_on_cached(cell, &["STAGE1_CLI_DEBUG", STAGE1_MODULE_DISPATCH_TRACE_ENV])
}

#[inline(always)]
pub(crate) fn llvm_map_debug_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    flag_on_cached(&ENABLED, "NYASH_LLVM_MAP_DEBUG")
}

#[cfg(feature = "perf-observe")]
#[inline(always)]
pub(crate) fn parse_trueish(value: &str) -> bool {
    matches!(value, "1" | "on" | "true" | "yes")
}

#[inline(always)]
pub(crate) fn jit_trace_len_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    flag_on_cached(&ENABLED, "NYASH_JIT_TRACE_LEN")
}

#[inline(always)]
pub(crate) fn flag_on(key: &str) -> bool {
    std::env::var(key).ok().as_deref() == Some("1")
}

#[inline(always)]
pub(crate) fn flag_on_cached(_cell: &'static OnceLock<bool>, key: &str) -> bool {
    #[cfg(test)]
    {
        flag_on(key)
    }
    #[cfg(not(test))]
    {
        *_cell.get_or_init(|| flag_on(key))
    }
}

#[inline(always)]
pub(crate) fn flag_any_on_cached(
    _cell: &'static OnceLock<bool>,
    keys: &'static [&'static str],
) -> bool {
    #[inline(always)]
    fn enabled(keys: &[&str]) -> bool {
        keys.iter().any(|key| flag_on(key))
    }

    #[cfg(test)]
    {
        enabled(keys)
    }
    #[cfg(not(test))]
    {
        *_cell.get_or_init(|| enabled(keys))
    }
}

#[inline(always)]
pub(crate) fn flag_default_on_cached(_cell: &'static OnceLock<bool>, key: &str) -> bool {
    #[cfg(test)]
    {
        !matches!(
            std::env::var(key).ok().as_deref(),
            Some("0" | "false" | "off" | "FALSE" | "OFF")
        )
    }
    #[cfg(not(test))]
    {
        *_cell.get_or_init(|| {
            !matches!(
                std::env::var(key).ok().as_deref(),
                Some("0" | "false" | "off" | "FALSE" | "OFF")
            )
        })
    }
}

#[cfg(feature = "perf-observe")]
#[inline(always)]
pub(crate) fn flag_parsed_cached(
    _cell: &'static OnceLock<bool>,
    key: &str,
    parse: fn(&str) -> bool,
) -> bool {
    #[cfg(test)]
    {
        std::env::var(key).ok().as_deref().is_some_and(parse)
    }
    #[cfg(not(test))]
    {
        *_cell.get_or_init(|| std::env::var(key).ok().as_deref().is_some_and(parse))
    }
}
