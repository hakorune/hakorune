use crate::hako_forward_bridge::{self, HakoFutureSpawnInstanceFn};

#[export_name = "nyrt.hako.register_future_spawn_instance"]
pub(crate) extern "C" fn nyrt_hako_register_future_spawn_instance(
    f: HakoFutureSpawnInstanceFn,
) -> i64 {
    hako_forward_bridge::register_future_spawn_instance(Some(f))
}
