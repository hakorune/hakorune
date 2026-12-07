use super::*;

#[test]
fn ncl1_externalizes_inline_newclosure_body() {
    let mut module = MirModule::new("ncl1".to_string());
    let signature = FunctionSignature {
        name: "ncl1/0".to_string(),
        params: vec![],
        return_type: MirType::Void,
        effects: EffectMask::PURE,
    };
    let mut func = MirFunction::new(signature, BasicBlockId(0));

    let block = func
        .blocks
        .get_mut(&BasicBlockId(0))
        .expect("entry block exists");
    let inline_body = vec![crate::ast::ASTNode::Literal {
        value: crate::ast::LiteralValue::Integer(1),
        span: Span::unknown(),
    }];
    block.instructions.push(MirInstruction::NewClosure {
        dst: ValueId(11),
        params: vec!["x".to_string()],
        body_id: None,
        body: inline_body.clone(),
        captures: vec![],
        me: None,
    });
    block.instruction_spans.push(Span::unknown());
    block.set_terminator(MirInstruction::Return { value: None });
    module.add_function(func);

    let rewritten = canonicalize_callsites(&mut module);
    assert_eq!(rewritten, 1);

    let inst = &module
        .get_function("ncl1/0")
        .expect("function exists")
        .blocks
        .get(&BasicBlockId(0))
        .expect("entry block exists")
        .instructions[0];

    let body_id = match inst {
        MirInstruction::NewClosure { body_id, body, .. } => {
            assert!(body.is_empty(), "inline body must be externalized");
            body_id.expect("body_id must be assigned")
        }
        _ => panic!("expected NewClosure after canonicalization"),
    };

    assert_eq!(
        module.metadata.closure_bodies.get(&body_id),
        Some(&inline_body)
    );
}
