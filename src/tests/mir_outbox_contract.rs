#[cfg(test)]
mod tests {
    use crate::mir::{ConstValue, MirInstruction, MirType};
    use crate::parser::NyashParser;

    fn compile_result(code: &str) -> crate::mir::MirCompileResult {
        let ast = NyashParser::parse_from_string(code).expect("parse");
        let mut compiler = crate::mir::MirCompiler::with_options(false);
        compiler.compile(ast).expect("compile should succeed")
    }

    #[test]
    fn outbox_lowers_as_explicit_contract_binding() {
        let code = r#"
        static box Main { main() {
            outbox payload
            return payload
        } }
        "#;
        let result = compile_result(code);
        assert!(
            result.verification_result.is_ok(),
            "unexpected verification failure: {:?}",
            result.verification_result
        );

        let function = result.module.get_function("main").expect("main");
        let entry = function.entry_block();
        let Some(MirInstruction::Return { value: Some(local) }) = entry.terminator.as_ref() else {
            panic!("the final read must return the materialized outbox local");
        };
        assert_eq!(
            function.metadata.value_types.get(local),
            Some(&MirType::Void)
        );
        let initial_value = entry
            .instructions
            .iter()
            .find_map(|instruction| match instruction {
                MirInstruction::Copy { dst, src } if dst == local => Some(*src),
                _ => None,
            })
            .expect("the outbox local must be initialized by a copy");
        assert!(entry.instructions.iter().any(|instruction| matches!(
            instruction,
            MirInstruction::Const { dst, value: ConstValue::Void } if *dst == initial_value
        )));
    }
}
