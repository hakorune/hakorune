// Host-service contract for hookable `.hako` entrypoints.
// This file belongs to the Rust host microkernel glue layer.

pub(crate) type HakoFutureSpawnInstanceFn = extern "C" fn(i64, i64, i64, i64) -> i64;
#[cfg(test)]
use parking_lot::ReentrantMutex;
use std::sync::atomic::{AtomicUsize, Ordering};

static FUTURE_SPAWN_INSTANCE_FN: AtomicUsize = AtomicUsize::new(0);
mod ffi {
    use super::HakoFutureSpawnInstanceFn;

    unsafe extern "C" {
        pub fn nyrt_hako_register_future_spawn_instance(
            f: Option<HakoFutureSpawnInstanceFn>,
        ) -> i64;
    }
}

pub(crate) fn call_future_spawn_instance(a0: i64, a1: i64, a2: i64, argc: i64) -> Option<i64> {
    #[cfg(test)]
    let _guard = TEST_FORWARD_LOCK.lock();
    let raw = FUTURE_SPAWN_INSTANCE_FN.load(Ordering::Acquire);
    if raw == 0 {
        return None;
    }
    let spawn: HakoFutureSpawnInstanceFn = unsafe { std::mem::transmute(raw) };
    Some(spawn(a0, a1, a2, argc))
}

pub(crate) fn register_future_spawn_instance(f: Option<HakoFutureSpawnInstanceFn>) -> i64 {
    #[cfg(test)]
    let _guard = TEST_FORWARD_LOCK.lock();
    let raw = f.map(|fp| fp as usize).unwrap_or(0);
    FUTURE_SPAWN_INSTANCE_FN.store(raw, Ordering::Release);
    // SAFETY: function pointer is passed through to C registry as an opaque callback.
    unsafe { ffi::nyrt_hako_register_future_spawn_instance(f) }
}

#[inline]
fn trace_hook_miss(route: &str, policy: &str) {
    if hakorune_runtime::config::env::vm_route_trace() {
        eprintln!("[hako-forward/hook-miss] route={} policy={}", route, policy);
    }
}

#[inline]
pub(crate) fn hook_miss_freeze_handle(route: &str) -> i64 {
    use hakorune_runtime::box_trait::{NyashBox, StringBox};
    use hakorune_runtime::runtime::host_handles;
    use std::sync::Arc;

    trace_hook_miss(route, "freeze_handle_on_fallback_off");
    let msg = format!(
        "[freeze:contract][hako_forward/hook_miss] route={} require=hook_registered_or_NYASH_VM_USE_FALLBACK=1",
        route
    );
    let boxed: Arc<dyn NyashBox> = Arc::new(StringBox::new(msg));
    host_handles::to_handle_arc(boxed) as i64
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    let _ = register_future_spawn_instance(None);
    FUTURE_SPAWN_INSTANCE_FN.store(0, Ordering::Release);
}

#[cfg(test)]
static TEST_FORWARD_LOCK: ReentrantMutex<()> = ReentrantMutex::new(());

#[cfg(test)]
pub(crate) fn with_test_reset<F: FnOnce()>(f: F) {
    let _guard = TEST_FORWARD_LOCK.lock();
    reset_for_tests();
    f();
    reset_for_tests();
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn future_stub(a0: i64, a1: i64, a2: i64, argc: i64) -> i64 {
        a0 + a1 + a2 + argc
    }

    #[test]
    fn hako_forward_registration_and_call_contract() {
        with_test_reset(|| {
            assert!(call_future_spawn_instance(1, 2, 3, 4).is_none());

            assert_eq!(register_future_spawn_instance(Some(future_stub)), 1);

            assert_eq!(call_future_spawn_instance(1, 2, 3, 4), Some(10));
        });
    }
}
