//! Fields parsing (header-first: `name: Type` + unified members gates)
use crate::ast::{ASTNode, FieldDecl, Span};
use crate::parser::common::ParserUtils;
use crate::parser::declarations::box_def::members::{
    property_batch::{PreparedGeneratedPropertyMethodBatchV1, PropertyMemberKindV1},
    syntax::{self, PropertyBodyPostfix},
};
use crate::parser::source_authority::GeneratedPropertySink;
use crate::parser::{NyashParser, ParseError};
use crate::tokenizer::TokenType;

fn try_parse_computed_body(
    p: &mut NyashParser,
    fname: String,
    diagnostic_span: Span,
    sink: &mut impl GeneratedPropertySink,
) -> Result<bool, ParseError> {
    if let Some(body) = syntax::try_parse_property_body(p, PropertyBodyPostfix::BlockOnly)? {
        let batch = PreparedGeneratedPropertyMethodBatchV1::prepare(
            PropertyMemberKindV1::Computed,
            fname,
            body,
            diagnostic_span,
        )?;
        let birth_once_property = batch.commit(sink)?;
        debug_assert!(birth_once_property.is_none());
        return Ok(true);
    }
    Ok(false)
}

/// Parse canonical computed property syntax after contextual `get`.
///
/// `get` remains a normal identifier outside Box member head position, and
/// `get: Type` still parses as a stored field named `get`.
pub(crate) fn try_parse_get_computed_property(
    p: &mut NyashParser,
    get_line: usize,
    sink: &mut impl GeneratedPropertySink,
) -> Result<Option<String>, ParseError> {
    if !crate::parser::env::unified_members() {
        return Ok(None);
    }
    let TokenType::IDENTIFIER(fname) = &p.current_token().token_type else {
        return Ok(None);
    };
    if p.current_token().line != get_line {
        return Ok(None);
    }
    if p.peek_token() != &TokenType::COLON {
        return Err(ParseError::UnexpectedToken {
            expected: "':' after get property name".to_string(),
            found: p.peek_token().clone(),
            line: p.current_token().line,
        });
    }

    let diagnostic_span = p.current_span();
    let fname = fname.clone();
    p.advance(); // consume property name
    let _declared_type_name =
        syntax::parse_optional_type_after_colon(p, "':' after get property name")?;

    if try_parse_computed_body(p, fname.clone(), diagnostic_span, sink)? {
        return Ok(Some(fname));
    }

    Err(ParseError::UnexpectedToken {
        expected: "'=>' expression or block for get property".to_string(),
        found: p.current_token().token_type.clone(),
        line: p.current_token().line,
    })
}

/// Parse a header-first field or property that starts with an already parsed identifier `fname`.
/// Handles:
/// - `name: Type`                      → field
/// - `get name: Type => expr`          → canonical computed property (handled before this function)
/// - `name = expr`                     → field with constructor initializer
/// - `name: Type = expr`               → field with constructor initializer
/// - `name: Type => expr`              → computed property (getter function generated)
/// - `name: Type { ... } [catch|cleanup]` → computed property block with optional postfix handlers
/// Note: weak field parsing is handled at the top level in parse_box_declaration (Phase 285A1.2)
/// Returns Ok(true) when this function consumed and handled the construct; Ok(false) if not applicable.
pub(crate) fn try_parse_header_first_field_or_property(
    p: &mut NyashParser,
    fname: String,
    diagnostic_span: Span,
    sink: &mut impl GeneratedPropertySink,
    fields: &mut Vec<String>,
    field_decls: &mut Vec<FieldDecl>,
    field_initializers: &mut Vec<(String, ASTNode)>,
    is_weak: bool,
) -> Result<bool, ParseError> {
    // Expect ':' Type after name
    if !p.match_token(&TokenType::COLON) {
        // No type annotation: treat as bare stored field, optionally with a
        // constructor initializer.
        let init_expr = if p.match_token(&TokenType::ASSIGN) {
            p.advance();
            Some(p.parse_expression()?)
        } else {
            None
        };
        fields.push(fname.clone());
        field_decls.push(FieldDecl {
            name: fname.clone(),
            declared_type_name: None,
            is_weak,
            default_value: None,
        });
        if let Some(expr) = init_expr {
            field_initializers.push((fname, expr));
            sink.record_generated_birth_trigger_at_current(
                crate::parser::source_authority::GeneratedBirthTriggerKindV1::StoredFieldInitializer,
            );
        }
        return Ok(true);
    }
    p.advance(); // consume ':'
                 // Optional type name (identifier). Keep it as declared field metadata.
    let declared_type_name = syntax::parse_optional_declared_type_name(p, "field type")?;

    // name: Type = expr  → field with constructor initializer.
    if p.match_token(&TokenType::ASSIGN) {
        p.advance();
        let init_expr = p.parse_expression()?;
        fields.push(fname.clone());
        field_decls.push(FieldDecl {
            name: fname.clone(),
            declared_type_name,
            is_weak,
            default_value: None,
        });
        field_initializers.push((fname, init_expr));
        sink.record_generated_birth_trigger_at_current(
            crate::parser::source_authority::GeneratedBirthTriggerKindV1::StoredFieldInitializer,
        );
        return Ok(true);
    }

    // Unified members gate behavior
    if crate::parser::env::unified_members() {
        if try_parse_computed_body(p, fname.clone(), diagnostic_span, sink)? {
            return Ok(true);
        }
    }

    // Default: treat as a plain field when unified-members gate didn't match any special form
    fields.push(fname.clone());
    field_decls.push(FieldDecl {
        name: fname,
        declared_type_name,
        is_weak,
        default_value: None,
    });
    Ok(true)
}

fn record_visibility(
    visibility: &str,
    member_name: String,
    public_fields: &mut Vec<String>,
    private_fields: &mut Vec<String>,
) {
    match visibility {
        "public" => public_fields.push(member_name),
        "private" => private_fields.push(member_name),
        _ => unreachable!("visibility keyword is validated before member recording"),
    }
}

/// Parse a visibility block or a single header-first property with visibility prefix.
/// Handles:
/// - `public { a, b, c }`  → pushes to fields/public_fields
/// - `private { ... }`      → pushes to fields/private_fields
/// - `public name: Type ...` (delegates to header-first field/property)
/// Returns Ok(true) if consumed, Ok(false) if visibility keyword not matched.
pub(crate) fn try_parse_visibility_block_or_single(
    p: &mut NyashParser,
    visibility: &str,
    sink: &mut impl GeneratedPropertySink,
    fields: &mut Vec<String>,
    field_decls: &mut Vec<FieldDecl>,
    field_initializers: &mut Vec<(String, ASTNode)>,
    public_fields: &mut Vec<String>,
    private_fields: &mut Vec<String>,
    weak_fields: &mut Vec<String>,
) -> Result<bool, ParseError> {
    if visibility != "public" && visibility != "private" {
        return Ok(false);
    }
    if p.match_token(&TokenType::LBRACE) {
        p.advance();
        loop {
            p.skip_statement_separators();
            if p.match_token(&TokenType::RBRACE) || p.is_at_end() {
                break;
            }
            // Phase 285A1.3: Check for weak modifier in visibility block
            let is_weak = if p.match_token(&TokenType::WEAK) {
                p.advance();
                true
            } else {
                false
            };

            if let TokenType::IDENTIFIER(fname) = &p.current_token().token_type {
                let fname = fname.clone();
                record_visibility(visibility, fname.clone(), public_fields, private_fields);
                if is_weak {
                    weak_fields.push(fname.clone());
                }
                fields.push(fname.clone());
                field_decls.push(FieldDecl {
                    name: fname,
                    declared_type_name: None,
                    is_weak,
                    default_value: None,
                });
                p.advance();
                if p.match_token(&TokenType::COMMA) {
                    p.advance();
                }
                continue;
            }
            return Err(ParseError::UnexpectedToken {
                expected: if is_weak {
                    "field name after 'weak' in visibility block"
                } else {
                    "identifier in visibility block"
                }
                .to_string(),
                found: p.current_token().token_type.clone(),
                line: p.current_token().line,
            });
        }
        p.consume(TokenType::RBRACE)?;
        return Ok(true);
    }
    // Phase 285A1.4: Sugar syntax - public weak parent, private weak parent
    if p.match_token(&TokenType::WEAK) {
        crate::parser::grammar_contract::require_semantic_entry(
            "weak_visibility_field",
            p.build_config.grammar_profile,
            p.current_token().token_type.clone(),
            p.current_token().line,
        )?;
        p.advance(); // consume WEAK only

        // Read field name (reuse existing pattern)
        if let TokenType::IDENTIFIER(fname) = &p.current_token().token_type {
            let fname = fname.clone();
            p.advance(); // consume IDENTIFIER

            // Delegate to existing weak field parser (handles type annotation, etc.)
            parse_weak_field(p, fname.clone(), fields, field_decls, weak_fields)?;

            // Register with visibility tracking
            record_visibility(visibility, fname, public_fields, private_fields);

            return Ok(true);
        } else {
            return Err(ParseError::UnexpectedToken {
                expected: "field name after 'weak' in visibility context".to_string(),
                found: p.current_token().token_type.clone(),
                line: p.current_token().line,
            });
        }
    }
    if let TokenType::IDENTIFIER(n) = &p.current_token().token_type {
        let diagnostic_span = p.current_span();
        let n = n.clone();
        if crate::parser::env::unified_members() && n == "get" {
            let get_line = p.current_token().line;
            p.advance();
            if let Some(property_name) = try_parse_get_computed_property(p, get_line, sink)? {
                record_visibility(visibility, property_name, public_fields, private_fields);
                return Ok(true);
            }
            let fname = "get".to_string();
            if try_parse_header_first_field_or_property(
                p,
                fname.clone(),
                diagnostic_span,
                sink,
                fields,
                field_decls,
                field_initializers,
                false,
            )? {
                record_visibility(visibility, fname, public_fields, private_fields);
                return Ok(true);
            }
        }

        let fname = n;
        p.advance();
        if try_parse_header_first_field_or_property(
            p,
            fname.clone(),
            diagnostic_span,
            sink,
            fields,
            field_decls,
            field_initializers,
            false,
        )? {
            record_visibility(visibility, fname, public_fields, private_fields);
            return Ok(true);
        }
    }
    Ok(false)
}

/// Parse a weak field after WEAK token has been consumed.
/// Handles both bare `weak parent` and `weak parent: Type` syntax.
/// Returns Ok(()) on success.
/// Phase 285A1.3: Unified weak field parsing logic.
pub(crate) fn parse_weak_field(
    p: &mut NyashParser,
    field_name: String,
    fields: &mut Vec<String>,
    field_decls: &mut Vec<FieldDecl>,
    weak_fields: &mut Vec<String>,
) -> Result<(), ParseError> {
    let declared_type_name = if p.match_token(&TokenType::COLON) {
        p.advance();
        syntax::parse_optional_declared_type_name(p, "weak field type")?
    } else {
        None
    };

    if p.match_token(&TokenType::ASSIGN)
        || p.match_token(&TokenType::FatArrow)
        || p.match_token(&TokenType::LBRACE)
        || p.match_token(&TokenType::CATCH)
        || p.match_token(&TokenType::CLEANUP)
    {
        return Err(ParseError::UnexpectedToken {
            expected: "weak stored field declaration without initializer or computed body"
                .to_string(),
            found: p.current_token().token_type.clone(),
            line: p.current_token().line,
        });
    }

    fields.push(field_name.clone());
    field_decls.push(FieldDecl {
        name: field_name.clone(),
        declared_type_name,
        is_weak: true,
        default_value: None,
    });
    weak_fields.push(field_name);
    Ok(())
}

/// Parse `init { ... }` non-call block to collect initializable fields and weak flags.
/// Returns Ok(true) if consumed; Ok(false) if no `init {` at current position.
pub(crate) fn parse_init_block_if_any(
    p: &mut NyashParser,
    init_fields: &mut Vec<String>,
    weak_fields: &mut Vec<String>,
) -> Result<bool, ParseError> {
    if !(p.match_token(&TokenType::INIT) && p.peek_token() != &TokenType::LPAREN) {
        return Ok(false);
    }
    p.advance(); // consume 'init'
    p.consume(TokenType::LBRACE)?;
    loop {
        p.skip_statement_separators();
        if p.match_token(&TokenType::RBRACE) || p.is_at_end() {
            break;
        }
        let is_weak = if p.match_token(&TokenType::WEAK) {
            crate::parser::grammar_contract::require_semantic_entry(
                "weak_legacy_init_field",
                p.build_config.grammar_profile,
                p.current_token().token_type.clone(),
                p.current_token().line,
            )?;
            p.advance();
            true
        } else {
            false
        };
        if let TokenType::IDENTIFIER(field_name) = &p.current_token().token_type {
            init_fields.push(field_name.clone());
            if is_weak {
                weak_fields.push(field_name.clone());
            }
            p.advance();
            if p.match_token(&TokenType::COMMA) {
                p.advance();
            }
        } else {
            return Err(ParseError::UnexpectedToken {
                expected: if is_weak {
                    "field name after 'weak'"
                } else {
                    "field name"
                }
                .to_string(),
                found: p.current_token().token_type.clone(),
                line: p.current_token().line,
            });
        }
    }
    p.consume(TokenType::RBRACE)?;
    Ok(true)
}
