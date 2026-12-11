//! A backend binds its first valid process setting.

use std::sync::OnceLock;

pub(crate) fn try_cached_env_choice<T>(
    cache: &OnceLock<T>,
    read: impl FnOnce() -> Result<String, std::env::VarError>,
    resolve: impl FnOnce(Option<&str>) -> Option<T>,
) -> Result<&T, String> {
    if let Some(value) = cache.get() {
        return Ok(value);
    }
    let input = match read() {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => return Err("<non-UTF-8>".into()),
    };
    let selected = resolve(input.as_deref()).ok_or_else(|| input.unwrap_or_default())?;
    Ok(cache.get_or_init(|| selected))
}

/// The old raw value ABI cannot return a configuration status.
pub(crate) fn refuse_env_backend(context: &str, key: &str, value: &str) -> ! {
    eprintln!("[freeze:contract][{context}] unsupported {key}={value}");
    std::process::exit(hakorune_runtime::abi::fault_abi_v1::NYRT_PROCESS_FAULT_EXIT_V1);
}
