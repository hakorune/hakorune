use crate::tokenizer::{Token, TokenType as T};

#[derive(PartialEq, Eq)]
enum Delimiter {
    Group,
    Brace,
}

/// Classify line breaks without moving any source token or semicolon.
pub(super) fn classify(tokens: Vec<Token>) -> Vec<Token> {
    let mut result: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut stack = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        match token.token_type {
            T::LPAREN | T::LBRACK | T::PercentLBrace => stack.push(Delimiter::Group),
            T::LBRACE => stack.push(Delimiter::Brace),
            T::RPAREN | T::RBRACK | T::RBRACE => {
                stack.pop();
            }
            T::NEWLINE => {
                while tokens
                    .next_if(|next| next.token_type == T::NEWLINE)
                    .is_some()
                {}
                if stack.last() == Some(&Delimiter::Group) {
                    continue;
                }
                let Some(previous) = result.last().map(|previous| &previous.token_type) else {
                    continue;
                };
                let next = tokens.peek().map(|next| &next.token_type);
                if !ends_statement(previous)
                    || matches!(next, Some(T::DOT | T::ELSE | T::FatArrow | T::COLON))
                    || (*previous == T::RBRACE && matches!(next, Some(T::CATCH | T::CLEANUP)))
                {
                    continue;
                }
            }
            _ => {}
        }
        result.push(token);
    }
    result
}

fn ends_statement(token: &T) -> bool {
    matches!(
        token,
        T::IDENTIFIER(_)
            | T::STRING(_)
            | T::NUMBER(_)
            | T::TypedNumber(..)
            | T::FLOAT(_)
            | T::TRUE
            | T::FALSE
            | T::NULL
            | T::VOID
            | T::NONE
            | T::THIS
            | T::ME
            | T::RPAREN
            | T::RBRACK
            | T::RBRACE
            | T::RETURN
            | T::BREAK
            | T::CONTINUE
            | T::QUESTION
    )
}
