//! Frontend environment facade. The root parser uses the shared configuration
//! readers while the independent frontend parser crate owns its own settings.

pub(crate) use crate::config::env::parser_stage3_enabled;

pub(crate) fn block_postfix_catch() -> bool {
    crate::config::env::block_catch_enabled()
}

pub(crate) fn method_catch() -> bool {
    crate::config::env::method_catch_enabled()
}

pub(crate) fn expr_postfix_catch() -> bool {
    parser_stage3_enabled()
}
