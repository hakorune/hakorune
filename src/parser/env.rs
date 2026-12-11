//! Parser environment switch facade.
//!
//! Parser code should read feature/debug switches through this module instead
//! of importing main-crate configuration directly. This keeps the parser
//! surface closer to a future frontend crate boundary.

pub(crate) fn block_postfix_catch() -> bool {
    crate::frontend_env::block_postfix_catch()
}

pub(crate) fn debug_parse_local() -> bool {
    std::env::var("NYASH_DEBUG_PARSE_LOCAL").ok().as_deref() == Some("1")
}

pub(crate) fn cli_verbose_enabled() -> bool {
    hakorune_runtime::config::env::cli_verbose_level_from_env() > 0
}

pub(crate) fn expr_postfix_catch() -> bool {
    crate::frontend_env::expr_postfix_catch()
}

pub(crate) fn method_catch() -> bool {
    crate::frontend_env::method_catch()
}

pub(crate) fn parser_allow_semicolon() -> bool {
    crate::config::env::parser_allow_semicolon()
}

pub(crate) fn parser_allow_semicolon_raw() -> bool {
    crate::config::env::parser_semicolon_env()
        .ok()
        .map(|value| {
            let value = value.to_ascii_lowercase();
            !(value == "0" || value == "false" || value == "off")
        })
        .unwrap_or(true)
}

pub(crate) fn parser_stage3_enabled() -> bool {
    crate::frontend_env::parser_stage3_enabled()
}

pub(crate) fn parser_static_seam_tolerant_enabled() -> bool {
    crate::config::env::parser_static_seam_tolerant_enabled()
}

pub(crate) fn parser_static_trace_enabled() -> bool {
    crate::config::env::parser_static_trace_enabled()
}

pub(crate) fn parser_trace_blocks() -> bool {
    std::env::var("NYASH_PARSER_TRACE_BLOCKS").ok().as_deref() == Some("1")
}

pub(crate) fn syntax_sugar_level_raw() -> Option<String> {
    crate::config::env::macro_syntax_sugar_level()
}

pub(crate) fn unified_members() -> bool {
    crate::config::env::unified_members()
}
