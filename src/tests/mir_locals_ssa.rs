/*!
 * Test for MIR locals SSA form with Copy instructions
 *
 * This test verifies that local variable declarations emit Copy instructions
 * to establish proper SSA form.
 */

use crate::ast::ASTNode;
use crate::mir::printer::MirPrinter;
use crate::mir::MirCompiler;
use crate::parser::NyashParser;

fn with_parser_config<R>(f: impl FnOnce() -> R) -> R {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_vars(
        &[
            ("NYASH_FEATURES", Some("stage3")),
            ("NYASH_PARSER_ALLOW_SEMICOLON", Some("1")),
        ],
        f,
    )
}

#[test]
fn mir_locals_copy_instructions_emitted() {
    with_parser_config(|| {
        let src = r#"
static box Main {
  main() {
    local a = 1
    local b = 2
    local c = new ArrayBox()
    return 0
  }
}
"#;

        eprintln!("=== Parsing source ===");
        let ast: ASTNode = NyashParser::parse_from_string(src).expect("parse ok");

        eprintln!("=== AST Debug ===");
        eprintln!("{:#?}", ast);

        eprintln!("=== Compiling to MIR ===");
        let mut mc = MirCompiler::with_options(false);
        let cr = mc.compile(ast).expect("compile");

        let printer = MirPrinter::verbose();
        let mir_output = printer.print_module(&cr.module);

        eprintln!("=== MIR Dump ===");
        eprintln!("{}", mir_output);

        // Check if Copy instructions are present
        let has_copy = mir_output.contains("copy");
        eprintln!("=== Copy instruction check: {} ===", has_copy);

        // Count the number of "copy" occurrences
        let copy_count = mir_output.matches("copy").count();
        eprintln!("=== Number of copy instructions: {} ===", copy_count);

        // Check for SSA violations (multiple definitions of same register)
        let lines: Vec<&str> = mir_output.lines().collect();
        let mut defined_regs = std::collections::HashSet::new();
        let mut violations = Vec::new();

        for line in &lines {
            // Look for register definitions: %N =
            if let Some(pos) = line.find('%') {
                if let Some(eq_pos) = line.find('=') {
                    if eq_pos > pos {
                        let reg_part = &line[pos..eq_pos].trim();
                        if let Some(space_pos) = reg_part.find(' ') {
                            let reg = &reg_part[..space_pos].trim();
                            if !defined_regs.insert(reg.to_string()) {
                                violations.push(format!("Register {} defined multiple times", reg));
                            }
                        }
                    }
                }
            }
        }

        if !violations.is_empty() {
            eprintln!("=== SSA Violations Found ===");
            for v in &violations {
                eprintln!("  {}", v);
            }
        }

        // Assert Copy instructions are present
        assert!(
            has_copy,
            "MIR should contain Copy instructions for local variable initializations"
        );

        // Assert no SSA violations
        assert!(
            violations.is_empty(),
            "MIR should not have SSA violations: {:?}",
            violations
        );

        // We expect at least 3 copy instructions (for a, b, c)
        assert!(
            copy_count >= 3,
            "Expected at least 3 copy instructions, found {}",
            copy_count
        );
    });
}

#[test]
fn mir_locals_uninitialized() {
    with_parser_config(|| {
        let src = r#"
static box Main {
  main() {
    local x
    local y
    return 0
  }
}
"#;

        let ast: ASTNode = NyashParser::parse_from_string(src).expect("parse ok");
        let mut mc = MirCompiler::with_options(false);
        let cr = mc.compile(ast).expect("compile");

        let printer = MirPrinter::verbose();
        let mir_output = printer.print_module(&cr.module);

        eprintln!("=== MIR for uninitialized locals ===");
        eprintln!("{}", mir_output);

        // Uninitialized locals are Void-typed null constants (ConstValue::Null
        // prints as `null`), each followed by the local's own copy.
        assert!(
            mir_output.contains("Void = const null"),
            "Uninitialized locals should have void constants"
        );
    });
}
