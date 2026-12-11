//! Tokenizer-related environment flags
//!
//! Groups NYASH_TOK_* and tokenizer-facing parser toggles.

pub fn parser_semicolon_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_PARSER_ALLOW_SEMICOLON")
}

/// Allow optional semicolon separator (default ON).
/// Disable with NYASH_PARSER_ALLOW_SEMICOLON=0|false|off.
pub fn parser_allow_semicolon() -> bool {
    match parser_semicolon_env().ok().as_deref() {
        Some("0") | Some("false") | Some("off") => false,
        Some(_) => true,
        None => true,
    }
}
