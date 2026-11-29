use crate::mir::resolved_semantics::CanonicalCallableKeyV1;

fn callable_key(name: &str, arity: u32) -> CanonicalCallableKeyV1 {
    use crate::mir::resolved_semantics::{
        VerifiedCallableHeaderSourceUnitV1, VerifiedOwnerFreeCallableCatalogSourceUnitV1,
    };
    use crate::ast::{ASTNode, DeclarationAttrs, ParamDecl, Span};
    let params: Vec<_> = (0..arity).map(|i| format!("p{i}")).collect();
    let param_decls = params.iter().map(|name| ParamDecl {
        name: name.clone(),
        declared_type_name: Some("i64".into()),
    }).collect();
    let program = ASTNode::Program {
        statements: vec![ASTNode::FunctionDeclaration {
            name: name.into(),
            params,
            param_decls,
            return_type_name: Some("i64".into()),
            body: Vec::new(),
            uses: Vec::new(),
            contracts: Vec::new(),
            is_static: true,
            is_override: false,
            attrs: DeclarationAttrs::default(),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    };
    let headers = VerifiedCallableHeaderSourceUnitV1::seal_header_surface(program)
        .expect("test callable header source");
    let site = headers.declaration_sites()[0];
    let catalog = VerifiedOwnerFreeCallableCatalogSourceUnitV1::seal(headers)
        .expect("test callable key issuer");
    catalog.candidate(site).expect("test callable header").source_key().clone()
}
