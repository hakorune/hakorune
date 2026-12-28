/*!
 * Statement Parser Module Organization
 *
 * Refactored from monolithic statements.rs (723 lines)
 * Split into focused modules following Single Responsibility Principle
 */

// Helper functions
pub mod helpers;

// Control flow statements
pub mod control_flow;

// Declaration statements
pub mod declarations;

// Variable declarations and assignments
pub mod variables;

// I/O and async statements
pub mod context_scope;
pub mod fastmem;
pub mod io_async;
pub mod release;
pub mod task_scope;

// Exception handling
pub mod exceptions;

// Module system
pub mod modules;

use crate::ast::{ASTNode, CatchClause, Span};
use crate::parser::common::ParserUtils;
use crate::parser::{NyashParser, ParseError};
use crate::tokenizer::TokenType;

enum ScopeExitItem {
    Statement(ASTNode),
    FiniRegistration(Vec<ASTNode>),
}

impl NyashParser {
    fn normalize_scope_exit_registrations(statements: Vec<ASTNode>) -> Vec<ASTNode> {
        let mut items: Vec<ScopeExitItem> = Vec::new();
        for stmt in statements {
            if let Some((prelude_stmts, fini_body)) =
                exceptions::extract_fini_registration_marker(&stmt)
            {
                for prelude_stmt in prelude_stmts {
                    items.push(ScopeExitItem::Statement(prelude_stmt));
                }
                items.push(ScopeExitItem::FiniRegistration(fini_body));
            } else {
                items.push(ScopeExitItem::Statement(stmt));
            }
        }

        let mut lowered_tail: Vec<ASTNode> = Vec::new();
        for item in items.into_iter().rev() {
            match item {
                ScopeExitItem::Statement(stmt) => {
                    let mut next = Vec::with_capacity(lowered_tail.len() + 1);
                    next.push(stmt);
                    next.extend(lowered_tail);
                    lowered_tail = next;
                }
                ScopeExitItem::FiniRegistration(fini_body) => {
                    lowered_tail = vec![ASTNode::TryCatch {
                        try_body: lowered_tail,
                        catch_clauses: Vec::new(),
                        finally_body: Some(fini_body),
                        span: Span::unknown(),
                    }];
                }
            }
        }

        lowered_tail
    }

    /// Parse a standalone block `{ ... }` and optional postfix `catch/cleanup` sequence
    pub(super) fn parse_standalone_block_statement(&mut self) -> Result<ASTNode, ParseError> {
        // Parse the block body first
        let try_body = self.parse_block_statements()?;

        if crate::parser::env::block_postfix_catch()
            && (self.match_token(&TokenType::CATCH) || self.match_token(&TokenType::CLEANUP))
        {
            // Parse at most one catch, then optional cleanup
            let mut catch_clauses: Vec<CatchClause> = Vec::new();
            if self.match_token(&TokenType::CATCH) {
                self.advance(); // consume 'catch'
                self.consume(TokenType::LPAREN)?;
                let (exception_type, exception_var) = self.parse_catch_param()?;
                self.consume(TokenType::RPAREN)?;
                let catch_body = self.parse_block_statements()?;

                catch_clauses.push(CatchClause {
                    exception_type,
                    variable_name: exception_var,
                    body: catch_body,
                    span: Span::unknown(),
                });
            }

            // Optional cleanup
            let finally_body = if self.match_token(&TokenType::CLEANUP) {
                self.advance(); // consume 'cleanup'
                Some(self.parse_block_statements()?)
            } else {
                None
            };

            // Return TryCatch with the standalone block as try_body
            Ok(ASTNode::TryCatch {
                try_body,
                catch_clauses,
                finally_body,
                span: Span::unknown(),
            })
        } else {
            // No postfix catch/cleanup - return as Program
            Ok(ASTNode::Program {
                statements: try_body,
                span: Span::unknown(),
            })
        }
    }

    /// Parse block statements: { statement* }
    pub(super) fn parse_block_statements(&mut self) -> Result<Vec<ASTNode>, ParseError> {
        let trace_blocks = crate::parser::env::parser_trace_blocks();
        if trace_blocks {
            crate::parser::log::debug(&format!(
                "[parser][block] enter '{{' at line {}",
                self.current_token().line
            ));
        }
        self.consume_required_block_open()?;
        let mut statements = Vec::new();
        while !self.is_at_end() {
            self.skip_statement_separators();
            if self.match_token(&TokenType::RBRACE) {
                break;
            }
            if self.maybe_parse_opt_annotation_noop(helpers::AnnotationSite::Statement)? {
                continue;
            }
            let mut statement = self.parse_statement()?;
            self.attach_pending_runes_to_declaration(&mut statement)?;
            statements.push(statement);
        }
        if trace_blocks {
            crate::parser::log::debug(&format!(
                "[parser][block] exit '}}' at line {}",
                self.current_token().line
            ));
        }
        self.consume(TokenType::RBRACE)?;
        Ok(Self::normalize_scope_exit_registrations(statements))
    }

    /// Main statement parser dispatch
    pub(super) fn parse_statement(&mut self) -> Result<ASTNode, ParseError> {
        let start = self.current();
        // For grammar diff: capture starting token to classify statement keyword
        let start_tok = self.current_token().token_type.clone();
        if let TokenType::IDENTIFIER(name) = &start_tok {
            if name == "finally" && matches!(self.peek_token(), TokenType::LBRACE) {
                return Err(ParseError::UnexpectedToken {
                    found: start_tok.clone(),
                    expected: "[freeze:contract][parser/cleanup_canonical] use `cleanup { ... }`; `finally` is reserved as terminology only".to_string(),
                    line: self.current_token().line,
                });
            }
        }
        if !crate::parser::env::parser_stage3_enabled() {
            if let TokenType::IDENTIFIER(name) = &start_tok {
                let is_stage3_keyword = matches!(
                    name.as_str(),
                    "local"
                        | "flow"
                        | "try"
                        | "catch"
                        | "cleanup"
                        | "fini"
                        | "throw"
                        | "while"
                        | "for"
                        | "in"
                );
                if is_stage3_keyword {
                    return Err(ParseError::UnexpectedToken {
                        found: start_tok.clone(),
                        expected: "enable NYASH_FEATURES=stage3 for Stage-3 keywords".to_string(),
                        line: self.current_token().line,
                    });
                }
            }
        }

        if self.is_build_gate_head() {
            return self.parse_build_gate_item();
        }

        let result = match &start_tok {
            TokenType::LBRACE => self.parse_standalone_block_statement(),

            // Declarations
            TokenType::BOX
            | TokenType::RECORD
            | TokenType::ENUM
            | TokenType::BRAND
            | TokenType::TYPE
            | TokenType::FLOW
            | TokenType::IMPORT
            | TokenType::INTERFACE
            | TokenType::GLOBAL
            | TokenType::FUNCTION
            | TokenType::STATIC => self.parse_declaration_statement(),

            // Control flow
            TokenType::IF
            | TokenType::GUARD
            | TokenType::WHILE
            | TokenType::FOR
            | TokenType::DO
            | TokenType::REPEAT
            | TokenType::UNTIL
            | TokenType::LOOP
            | TokenType::BREAK
            | TokenType::CONTINUE
            | TokenType::RETURN => self.parse_control_flow_statement(),

            // I/O and async
            TokenType::PRINT | TokenType::NOWAIT => self.parse_io_module_statement(),

            // Variables
            TokenType::LOCAL | TokenType::OUTBOX => self.parse_variable_declaration_statement(),

            // Exceptions
            TokenType::TRY | TokenType::FINI | TokenType::THROW => self.parse_exception_statement(),
            TokenType::CATCH | TokenType::CLEANUP => self.parse_postfix_catch_cleanup_error(),

            // Module system
            TokenType::USING => self.parse_using(),
            TokenType::FROM => self.parse_from_call_statement(),

            // Assignment or function call
            TokenType::IDENTIFIER(_) | TokenType::THIS | TokenType::ME => {
                if self.is_release_statement_start() {
                    return self.parse_release_statement();
                }
                if self.is_unsafe_block_statement_start() {
                    return self.parse_unsafe_block_statement_error();
                }
                if self.is_fastmem_region_statement_start() {
                    return self.parse_fastmem_region_statement();
                }
                if self.is_task_scope_statement_start() {
                    return self.parse_task_scope_statement();
                }
                if self.is_context_scope_statement_start() {
                    return self.parse_context_scope_statement();
                }
                if self.is_sync_box_declaration_start() {
                    return crate::parser::declarations::box_def::parse_sync_box_declaration(self);
                }
                self.parse_assignment_or_function_call()
            }

            // Fallback: expression statement
            _ => self.parse_expression(),
        };

        let Err(ParseError::InvalidExpression { line }) = result else {
            return result;
        };
        let hint = if start_tok == TokenType::RETURN
            && self.current() == start + 1
            && self.match_token(&TokenType::NEWLINE)
        {
            "Write the value on the same line as `return` or open `(` on that line."
        } else if self.current() == start
            && !self.is_at_end()
            && self.tokens[..start]
                .last()
                .is_some_and(|token| token.token_type == TokenType::NEWLINE)
        {
            "This line starts a new statement. Move the operator to the end of the previous line or wrap the entire expression in parentheses."
        } else {
            return Err(ParseError::InvalidExpression { line });
        };
        Err(ParseError::InvalidExpressionWithHint { line, hint })
    }
}
