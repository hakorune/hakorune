use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::resolved_semantics::{
    BodyChildRoleV1, ExprChildRoleV1, SourceBodyKindV1, SourcePathSegmentV1, SourcePathV1,
};

use crate::mir::test_support::ast::integer;

mod nested_control;
mod root_control_lambda;
mod scalar_local;
