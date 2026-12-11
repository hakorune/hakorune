//! Runtime builder policy.

pub fn debug_sample_every_env() -> Option<String> {
    super::env_string("NYASH_DEBUG_SAMPLE_EVERY")
}
