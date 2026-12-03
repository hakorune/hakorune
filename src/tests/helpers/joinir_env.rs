//! JoinIR テスト用の軽量 ENV ヘルパー
//!
//! 環境変数を変更する JoinIR テストを直列化する。

#[cfg(test)]
use std::sync::Mutex;

#[cfg(test)]
static JOINIR_ENV_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub fn with_joinir_env_lock<F: FnOnce()>(f: F) {
    let _guard = JOINIR_ENV_LOCK.lock().expect("joinir env lock poisoned");
    f();
}
