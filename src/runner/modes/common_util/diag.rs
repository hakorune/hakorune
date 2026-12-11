use crate::parser::ParseError;
use crate::tokenizer::TokenizeError;

pub use hakorune_runtime::runtime::provider_diagnostics::*;

/// Print a parse error with enriched context (source excerpt + caret + origin mapping).
pub fn print_parse_error_with_context(filename: &str, src: &str, err: &ParseError) {
    eprintln!("❌ Parse error in {}: {}", filename, err);

    let (line_opt, col_opt) = extract_line_col(err);
    if let Some(line) = line_opt {
        print_source_snippet(filename, src, line, col_opt);

        if let Some((of, ol)) =
            crate::runner::modes::common_util::resolve::map_merged_line_to_origin(line)
        {
            if of != filename {
                eprintln!(
                    "[parse/context] merged origin: {}:{} (from merged line {})",
                    of, ol, line
                );
            }
        }
    }
}

fn extract_line_col(err: &ParseError) -> (Option<usize>, Option<usize>) {
    match err {
        ParseError::TransportOnly { line, .. }
        | ParseError::MigrationTransport { line, .. }
        | ParseError::UnexpectedToken { line, .. }
        | ParseError::InvalidExpression { line }
        | ParseError::InvalidStatement { line }
        | ParseError::BuildCfg { line, .. }
        | ParseError::DelegateLowering { line, .. }
        | ParseError::InvalidMatchPattern { line, .. }
        | ParseError::GrammarContract { line, .. }
        | ParseError::UnsupportedIdentifier { line, .. }
        | ParseError::InfiniteLoop { line, .. }
        | ParseError::TransparencySystemRemoved { line, .. }
        | ParseError::UnsupportedNamespace { line, .. }
        | ParseError::ExpectedIdentifier { line } => (Some(*line), None),
        ParseError::DuplicateBoxMethod {
            duplicate_line,
            duplicate_column,
            ..
        } => (Some(*duplicate_line), Some(*duplicate_column)),
        ParseError::UnexpectedEOF | ParseError::CircularDependency { .. } => (None, None),
        ParseError::TokenizeError(te) => match te {
            TokenizeError::UnexpectedCharacter { line, column, .. } => (Some(*line), Some(*column)),
            TokenizeError::UnterminatedString { line }
            | TokenizeError::InvalidNumber { line }
            | TokenizeError::UnterminatedComment { line } => (Some(*line), None),
        },
    }
}

fn print_source_snippet(filename: &str, src: &str, line: usize, col: Option<usize>) {
    let lines: Vec<&str> = src.lines().collect();
    if line == 0 || line > lines.len() {
        return;
    }
    let start = line.saturating_sub(2).max(1);
    let end = (line + 1).min(lines.len());

    eprintln!("[parse/context] in {}", filename);
    for ln in start..=end {
        let text = lines[ln - 1];
        let marker = if ln == line { ">" } else { " " };
        eprintln!("{} {:6} | {}", marker, ln, text);
    }

    if let Some(col) = col {
        let text = lines[line - 1];
        let mut underline = String::new();
        for (i, ch) in text.chars().enumerate() {
            if i + 1 >= col {
                break;
            }
            // Preserve tabs visually; spaces elsewhere
            underline.push(if ch == '\t' { '\t' } else { ' ' });
        }
        let pad = "        "; // align under "  LNNNNN |"
        eprintln!("          {}{}^", pad, underline);
    }
}
