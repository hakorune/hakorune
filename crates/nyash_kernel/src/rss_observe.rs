//! Env-gated process RSS checkpoints for NyRT diagnostics.

pub(crate) fn checkpoint(label: &str) {
    hakorune_runtime::runtime::rss_observe::tagged_checkpoint("nyrt/rss", label);
}
