/*!
 * Provider Lock (skeleton)
 *
 * Phase 15.5 受け口: 型→Provider のロック状態を保持するための最小スケルトン。
 * 既定では挙動を変えず、環境変数によりエラー化のみ可能にする。
 */

mod array;
mod console;
mod file;
mod map;
mod path;

use std::sync::atomic::{AtomicBool, Ordering};

pub use array::{get_arraybox_provider, new_arraybox_provider_instance, set_arraybox_provider};
pub use console::{
    get_consolebox_provider, new_consolebox_provider_instance, set_consolebox_provider,
};
pub use file::{
    get_filebox_provider, new_filebox_provider_instance, set_filebox_provider,
};
pub use map::{get_mapbox_provider, new_mapbox_provider_instance, set_mapbox_provider};
pub use path::{
    get_pathbox_provider, get_pathbox_provider_instance,
    set_pathbox_provider, PathService,
};

static LOCKED: AtomicBool = AtomicBool::new(false);

/// Return true when providers are locked
pub fn is_locked() -> bool {
    LOCKED.load(Ordering::Relaxed)
}

/// Lock providers (idempotent)
pub fn lock_providers() {
    LOCKED.store(true, Ordering::Relaxed);
}
