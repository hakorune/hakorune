//! Common diagnostics helpers (concise, centralized)


/// Whether provider logs should be emitted under current policy.
/// quiet_pipe usually reflects NYASH_JSON_ONLY; allowing override with HAKO_PROVIDER_TRACE=1.
pub fn provider_log_enabled(quiet_pipe: bool) -> bool {
    // Explicit trace override always wins (even in quiet JSON pipelines).
    if crate::config::env::env_string("HAKO_PROVIDER_TRACE").as_deref() == Some("1") {
        return true;
    }
    // Otherwise, keep provider selection logs dev-only to avoid gate output noise.
    if crate::config::env::cli_verbose_enabled() || crate::config::env::debug_plugin() {
        return true;
    }
    // Default: OFF (even when not quiet).
    let _ = quiet_pipe;
    false
}

/// Emit a consistent provider-registry info line.
pub fn provider_log_info(msg: &str) {
    crate::runtime::get_global_ring0()
        .log
        .info(&format!("[provider-registry] {}", msg));
}

/// Emit the provider selection tag in a stable shape.
pub fn provider_log_select(box_name: &str, ring: &str, source: &str, caps: Option<&str>) {
    match caps {
        Some(c) if !c.is_empty() => {
            crate::runtime::get_global_ring0().log.info(&format!(
                "[provider/select:{} ring={} src={} caps={}]",
                box_name, ring, source, c
            ));
        }
        _ => {
            crate::runtime::get_global_ring0().log.info(&format!(
                "[provider/select:{} ring={} src={}]",
                box_name, ring, source
            ));
        }
    }
}

/// Emit a Fail-Fast tag for provider fallback/selection errors.
pub fn failfast_provider(reason: &str) {
    crate::runtime::get_global_ring0()
        .log
        .error(&format!("[failfast/provider/{}]", reason));
}
