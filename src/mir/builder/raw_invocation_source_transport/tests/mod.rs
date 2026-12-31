use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::resolved_semantics::{
    BodyChildRoleV1, ExprChildRoleV1, SourceBodyKindV1, SourcePathSegmentV1, SourcePathV1,
};

use crate::mir::test_support::ast::integer;

mod nested_control;
mod root_control_lambda;
mod scalar_local;

#[test]
fn a_program_root_and_a_main_root_keep_their_own_receipts() {
    use super::{
        RawInvocationRootLineageV1, RawInvocationSourceContextV1, RawInvocationSourceTransportV1,
    };
    use crate::mir::builder::RawSourceLocatorV1;

    let (_, program) = RawInvocationSourceContextV1::from_transport(
        RawInvocationSourceTransportV1::program_root(Vec::<ASTNode>::new()),
    );
    let RawInvocationSourceContextV1::Located {
        site, body_kind, ..
    } = &program
    else {
        panic!("program root must be located");
    };
    assert_eq!(site.segments(), &[SourcePathSegmentV1::ProgramBodyRoot]);
    assert_eq!(*body_kind, Some(SourceBodyKindV1::Program));

    let (_, function) =
        RawInvocationSourceContextV1::from_transport(RawInvocationSourceTransportV1::root(
            Vec::<ASTNode>::new(),
            RawInvocationRootLineageV1::Main(RawSourceLocatorV1::for_test(
                0,
                "Main",
                "main",
                "Main.main/0",
                0,
            )),
        ));
    let RawInvocationSourceContextV1::Located { body_kind, .. } = function else {
        panic!("function root must be located");
    };
    assert_eq!(body_kind, Some(SourceBodyKindV1::Function));

    let (_, child) = RawInvocationSourceContextV1::from_transport(program.body_statement(
        ASTNode::StaticConstTable {
            name: "TABLE".to_owned(),
            element_type: "u16".to_owned(),
            values: vec![1, 2, 3],
            span: Span::unknown(),
        },
        2,
    ));
    assert_eq!(
        child.site().expect("located program item").segments(),
        &[
            SourcePathSegmentV1::ProgramBodyRoot,
            SourcePathSegmentV1::ProgramBody(2),
        ]
    );
}
