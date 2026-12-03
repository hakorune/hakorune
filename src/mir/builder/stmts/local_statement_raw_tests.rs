use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::ast::{ASTNode, FieldDecl, LiteralValue, Span};
use crate::mir::builder::vars::lexical_scope::LexicalScopeGuard;
use crate::mir::{MirBuilder, MirInstruction};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn local(
    variables: &[&str],
    initial_values: Vec<Option<Box<ASTNode>>>,
    declared_type_names: Vec<Option<&str>>,
) -> ASTNode {
    ASTNode::Local {
        variables: variables.iter().map(|name| (*name).to_string()).collect(),
        initial_values,
        declared_type_names: declared_type_names
            .into_iter()
            .map(|name| name.map(str::to_string))
            .collect(),
        span: Span::unknown(),
    }
}

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn instructions(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current LCL0-I0 function")
        .blocks
        .values()
        .flat_map(|block| block.instructions.iter().cloned())
        .collect()
}

#[test]
fn raw_local_typed_array_reuses_specialized_claim_before_appends() {
    let mut builder = builder("lcl0_raw_typed_array/0");
    let _scope = LexicalScopeGuard::new(&mut builder);

    with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        local(
            &["xs"],
            vec![Some(Box::new(ASTNode::ArrayLiteral {
                elements: vec![integer(1), integer(2)],
                span: Span::unknown(),
            }))],
            vec![Some("Array<u8>")],
        ),
    ))
    .unwrap();

    let rows = instructions(&builder);
    let claim = rows
        .iter()
        .position(|instruction| {
            matches!(instruction, MirInstruction::ArrayStateContractClaim { .. })
        })
        .expect("typed-array claim");
    let append = rows
        .iter()
        .position(|instruction| matches!(instruction, MirInstruction::ArrayElementWrite { .. }))
        .expect("typed-array append");
    assert!(claim < append);
    assert!(builder.function_state.binding_ctx.contains("xs"));
}

#[test]
fn raw_local_record_initializer_reuses_existing_constructor_owner() {
    let mut builder = builder("lcl0_raw_record/0");
    builder.comp_ctx.register_record_decl(
        "Pair".to_string(),
        Vec::new(),
        &[FieldDecl {
            name: "value".to_string(),
            declared_type_name: None,
            is_weak: false,
            default_value: None,
        }],
    );
    let _scope = LexicalScopeGuard::new(&mut builder);

    with_raw_script_port(|raw_port| raw_port.lower_expression(
        &mut builder,
        local(
            &["pair"],
            vec![Some(Box::new(ASTNode::New {
                class: "Pair".to_string(),
                arguments: vec![integer(7)],
                type_arguments: Vec::new(),
                field_initializers: Vec::new(),
                span: Span::unknown(),
            }))],
            vec![None],
        ),
    ))
    .unwrap();

    assert!(builder.function_state.binding_ctx.contains("pair"));
    assert!(instructions(&builder)
        .iter()
        .any(|instruction| matches!(instruction, MirInstruction::RecordValuePublish { .. })));
}
