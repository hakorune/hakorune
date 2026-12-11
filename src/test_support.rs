use hakorune_runtime::test_support::with_env_vars;

/// `HAKO_MIR_BUILDER_METHODIZE` pinned unset. Tests that drive module
/// ingress pin the retired selector so a concurrent selector-mutation
/// window cannot flip the observed route mid-run.
pub const METHODIZE_SELECTOR_UNSET: [(&'static str, Option<&'static str>); 1] =
    [("HAKO_MIR_BUILDER_METHODIZE", None)];

/// JoinIR environment keys pinned by source-lowering tests.
pub const JOINIR_MODE_KEYS: [&'static str; 6] = [
    "NYASH_JOINIR_DEV",
    "HAKO_JOINIR_PLANNER_REQUIRED",
    "HAKO_JOINIR_STRICT",
    "NYASH_JOINIR_STRICT",
    "HAKO_JOINIR_DEBUG",
    "NYASH_JOINIR_DEBUG",
];

/// `JOINIR_MODE_KEYS` cleared for a default-mode pin.  Tests that drive a
/// lowering path pin all six keys so a concurrent strict configuration
/// cannot change the observed result mid-run.
pub const JOINIR_DEFAULT_MODE: [(&'static str, Option<&'static str>); 6] = [
    (JOINIR_MODE_KEYS[0], None),
    (JOINIR_MODE_KEYS[1], None),
    (JOINIR_MODE_KEYS[2], None),
    (JOINIR_MODE_KEYS[3], None),
    (JOINIR_MODE_KEYS[4], None),
    (JOINIR_MODE_KEYS[5], None),
];

pub fn with_stage3_features<R>(f: impl FnOnce() -> R) -> R {
    with_env_vars(&[("NYASH_FEATURES", Some("stage3"))], f)
}

pub fn with_stage3_block_catch<R>(f: impl FnOnce() -> R) -> R {
    with_env_vars(
        &[
            ("NYASH_FEATURES", Some("stage3")),
            ("NYASH_BLOCK_CATCH", Some("1")),
        ],
        f,
    )
}
