// Host-side futures and the plugin method-spawn hook.

fn boxed_value_or_integer(value: i64) -> Box<dyn hakorune_runtime::box_trait::NyashBox> {
    use hakorune_runtime::box_trait::IntegerBox;
    use hakorune_runtime::runtime::host_handles;

    match host_handles::get(value as u64) {
        Some(obj) => obj.clone_box(),
        None => Box::new(IntegerBox::new(value)),
    }
}

fn future_box_handle(fut_box: &std::sync::Arc<hakorune_runtime::boxes::future::FutureBox>) -> i64 {
    use hakorune_runtime::box_trait::NyashBox;

    hakorune_runtime::runtime::host_handles::to_handle_arc(fut_box.clone() as std::sync::Arc<dyn NyashBox>)
        as i64
}

/// Forward the plugin method spawn to the registered Hako hook.
pub extern "C" fn nyash_future_spawn_instance3_i64(a0: i64, a1: i64, a2: i64, argc: i64) -> i64 {
    crate::hako_forward_bridge::call_future_spawn_instance(a0, a1, a2, argc).unwrap_or(0)
}

// LLVM harness currently resolves ExternCall(iface="env.future", method="spawn_instance")
// to the raw symbol name `env.future.spawn_instance`.
#[export_name = "env.future.spawn_instance"]
pub extern "C" fn env_future_spawn_instance(a0: i64, a1: i64, a2: i64, argc: i64) -> i64 {
    nyash_future_spawn_instance3_i64(a0, a1, a2, argc)
}

#[export_name = "env.future.new"]
pub extern "C" fn env_future_new(value: i64) -> i64 {
    let fut_box = hakorune_runtime::boxes::future::FutureBox::new();
    let fut_box = std::sync::Arc::new(fut_box);
    let handle = future_box_handle(&fut_box);

    let boxed = boxed_value_or_integer(value);
    fut_box.set_result(boxed);
    handle
}

#[export_name = "env.future.set"]
pub extern "C" fn env_future_set(fut_handle: i64, value: i64) -> i64 {
    use hakorune_runtime::runtime::host_handles;

    let boxed = boxed_value_or_integer(value);

    if let Some(obj) = host_handles::get(fut_handle as u64) {
        if let Some(fut) = obj
            .as_any()
            .downcast_ref::<hakorune_runtime::boxes::future::FutureBox>()
        {
            fut.set_result(boxed);
        }
    }
    0
}

#[export_name = "env.future.await"]
pub extern "C" fn env_future_await(fut_handle: i64) -> i64 {
    use hakorune_runtime::box_trait::{BoolBox, IntegerBox, NyashBox, VoidBox};
    use hakorune_runtime::runtime::host_handles;

    let Some(obj) = host_handles::get(fut_handle as u64) else {
        return 0;
    };
    let Some(fut) = obj
        .as_any()
        .downcast_ref::<hakorune_runtime::boxes::future::FutureBox>()
    else {
        return 0;
    };

    let v = fut.get();
    if let Some(ib) = v.as_any().downcast_ref::<IntegerBox>() {
        return ib.value;
    }
    if let Some(bb) = v.as_any().downcast_ref::<BoolBox>() {
        return if bb.value { 1 } else { 0 };
    }
    if v.as_any().downcast_ref::<VoidBox>().is_some() {
        return 0;
    }
    let arc: std::sync::Arc<dyn NyashBox> = v.into();
    host_handles::to_handle_arc(arc) as i64
}

// env.future.delay(ms) -> Future
//
// Lowered by the LLVM harness to `nyash.future.delay_i64` (see extern_normalize.py).
#[export_name = "nyash.future.delay_i64"]
pub extern "C" fn nyash_future_delay_i64(ms: i64) -> i64 {
    use hakorune_runtime::box_trait::{StringBox, VoidBox};
    use hakorune_runtime::runtime::ring0::{ThreadExit, ThreadSpawnSpec};
    use std::time::Duration;

    let fut_box = std::sync::Arc::new(hakorune_runtime::boxes::future::FutureBox::new());
    let handle = future_box_handle(&fut_box);
    let ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let fut_for_thread = fut_box.clone();
    let fut_for_error = fut_box.clone();
    let ms_u64 = ms.max(0) as u64;

    match ring0.thread.spawn(
        ThreadSpawnSpec::named("nyash.future.delay_i64"),
        Box::new({
            let ring0 = ring0.clone();
            move || {
                ring0.thread.sleep(Duration::from_millis(ms_u64));
                fut_for_thread.set_result(Box::new(VoidBox::new()));
                ThreadExit::Ok
            }
        }),
    ) {
        Ok(thread_handle) => {
            if let Err(err) = ring0.thread.detach(thread_handle) {
                fut_for_error.set_failed(Box::new(StringBox::new(format!(
                    "thread detach failed: {:?}",
                    err
                ))));
            }
        }
        Err(err) => {
            fut_for_error.set_failed(Box::new(StringBox::new(format!(
                "thread spawn failed: {}",
                err.message
            ))));
        }
    }
    handle as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn future_spawn_instance3_invalid_receiver_returns_zero() {
        assert_eq!(nyash_future_spawn_instance3_i64(0, 0, 0, 0), 0);
        assert_eq!(nyash_future_spawn_instance3_i64(-1, 0, 0, 1), 0);
    }

    #[test]
    fn env_future_invalid_handle_paths_return_zero() {
        assert_eq!(env_future_set(0, 1), 0);
        assert_eq!(env_future_await(0), 0);
    }

    #[test]
    fn future_delay_i64_resolves_via_thread_api() {
        let handle = nyash_future_delay_i64(1);

        assert!(handle > 0);
        assert_eq!(env_future_await(handle), 0);
    }

    #[test]
    fn future_spawn_instance_prefers_hako_forward_hook_when_registered() {
        extern "C" fn future_hook(_a0: i64, _a1: i64, _a2: i64, _argc: i64) -> i64 {
            777
        }

        crate::hako_forward_bridge::with_test_reset(|| {
            assert_eq!(
                crate::hako_forward_bridge::register_future_spawn_instance(Some(future_hook)),
                1
            );
            assert_eq!(nyash_future_spawn_instance3_i64(0, 0, 0, 0), 777);
        });
    }
}
