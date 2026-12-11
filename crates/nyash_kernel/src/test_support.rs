pub(crate) fn handle_registry_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    match LOCK.get_or_init(|| std::sync::Mutex::new(())).lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[cfg(test)]
mod tests {
    use hakorune_runtime::test_support::with_env_var;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    #[test]
    fn with_env_vars_recovers_after_panic_without_poisoning_follow_on_calls() {
        const KEY: &str = "NYASH_TEST_ENV_LOCK_RECOVERY";

        std::env::remove_var(KEY);
        let panic_result = catch_unwind(AssertUnwindSafe(|| {
            with_env_var(KEY, "panic", || {
                assert_eq!(std::env::var(KEY).ok().as_deref(), Some("panic"));
                panic!("intentional env panic");
            });
        }));

        assert!(panic_result.is_err(), "panic should propagate to caller");
        assert_eq!(
            std::env::var(KEY).ok().as_deref(),
            None,
            "panic path must restore the original env state"
        );

        with_env_var(KEY, "after", || {
            assert_eq!(std::env::var(KEY).ok().as_deref(), Some("after"));
        });

        assert_eq!(
            std::env::var(KEY).ok().as_deref(),
            None,
            "follow-on call should run after a poisoned panic path"
        );
    }
}
