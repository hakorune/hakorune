//! Runtime builder policy.

pub fn typed_object_store_env() -> Option<String> {
    super::env_string("HAKO_TYPED_OBJECT_STORE")
}

pub fn debug_sample_every_env() -> Option<String> {
    super::env_string("NYASH_DEBUG_SAMPLE_EVERY")
}
