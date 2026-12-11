use crate::parser::{NyashParser, ParserBuildConfig, VerifiedFinalCallableProgramSourceV1};
use crate::r#macro::{transform_normal_callable_program_v1, NormalCallableTransformOutcomeV1};

fn source_backed(outcome: NormalCallableTransformOutcomeV1) -> VerifiedFinalCallableProgramSourceV1 {
    let NormalCallableTransformOutcomeV1::SourceBacked(source) = outcome else {
        panic!("fixture must remain source-backed");
    };
    source
}

/// Uses the caller's macro configuration, including an environment lock it already holds.
pub(crate) fn callable_source(
    source: impl Into<String>,
    config: ParserBuildConfig,
) -> VerifiedFinalCallableProgramSourceV1 {
    let parsed = NyashParser::parse_normal_callable_program_with_build_config(source, config)
        .expect("normal callable fixture must parse");
    source_backed(transform_normal_callable_program_v1(parsed).expect("exact callable transform"))
}

pub(crate) fn callable_source_without_macros_with_config(
    source: impl Into<String>,
    config: ParserBuildConfig,
) -> VerifiedFinalCallableProgramSourceV1 {
    let parsed = NyashParser::parse_normal_callable_program_with_build_config(source, config)
        .expect("normal callable fixture must parse");
    let outcome = hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        transform_normal_callable_program_v1(parsed).expect("exact callable transform")
    });
    source_backed(outcome)
}

pub(crate) fn callable_source_without_macros(source: &str) -> VerifiedFinalCallableProgramSourceV1 {
    callable_source_without_macros_with_config(source, ParserBuildConfig::default())
}
