//! Runtime dispatch and fallback settings.

use super::env_bool;

#[cfg(not(debug_assertions))]
static VM_COMPAT_FALLBACK_ALLOWED_CACHE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(2);

/// Compat fallback policy shared by runtime/kernel internals.
///
/// Contract:
/// - `NYASH_VM_USE_FALLBACK=0` => compat fallback prohibited
/// - otherwise => compat fallback allowed by policy (subject to additional gates)
#[inline(always)]
pub fn vm_compat_fallback_allowed() -> bool {
    #[cfg(debug_assertions)]
    {
        std::env::var("NYASH_VM_USE_FALLBACK").ok().as_deref() != Some("0")
    }
    #[cfg(not(debug_assertions))]
    {
        match VM_COMPAT_FALLBACK_ALLOWED_CACHE.load(std::sync::atomic::Ordering::Relaxed) {
            0 => false,
            1 => true,
            _ => {
                let allowed = std::env::var("NYASH_VM_USE_FALLBACK").ok().as_deref() != Some("0");
                VM_COMPAT_FALLBACK_ALLOWED_CACHE
                    .store(allowed as u8, std::sync::atomic::Ordering::Relaxed);
                allowed
            }
        }
    }
}

/// Apply the runtime plugin policy before reading the fallback switch.
#[inline]
pub fn plugin_compat_fallback_enabled() -> bool {
    !super::fail_fast() && vm_compat_fallback_allowed()
}

/// Trace runtime string dispatch through its existing diagnostic flag.
#[inline(always)]
pub fn vm_route_trace() -> bool {
    env_bool("NYASH_VM_ROUTE_TRACE")
}
