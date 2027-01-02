//! Located raw invocation body driver.
//!
//! The source transport owns the receipt; this box only walks the already
//! selected body and scopes each statement through that receipt.

use crate::ast::ASTNode;
use crate::mir::builder::stmts::block_driver::{drive_legacy_block_with_result_v1, LegacyBlockDescentPortV1};
use crate::mir::builder::MirBuilder;
use crate::mir::{BasicBlockId, ValueId};

use super::raw_expression_dispatch::RawExpressionDispatchPortV1;
use super::raw_invocation_source_transport::{
    RawInvocationSourceContextV1, RawSourceTransportPortV1,
};
use super::recursive_child_lowering::{RawInvocationChildPortV1, RecursiveChildLoweringPortV1};

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lower_body_with_result_v1<T: std::fmt::Debug>(
        &mut self,
        builder: &mut MirBuilder,
        input: Vec<ASTNode>,
        result_index: Option<usize>,
        result: impl FnOnce(&mut MirBuilder, &mut Self, Option<ValueId>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.prepare_function_control_v1(builder)?;
        let context = self.current_source_context_v1()
            .ok_or_else(|| "[freeze:contract][raw-invocation/missing-root-body-receipt]".to_owned())?;
        let mut body = LocatedInvocationBlockPortV1 {
            statements: input.into_iter(),
            source: context,
            child: self,
        };
        drive_legacy_block_with_result_v1(builder, &mut body, result_index, |builder, body, value| {
            result(builder, body.child, value)
        })
    }
}

struct LocatedInvocationBlockPortV1<'port, Port> {
    statements: std::vec::IntoIter<ASTNode>,
    source: RawInvocationSourceContextV1,
    child: &'port mut Port,
}

impl<Port> LegacyBlockDescentPortV1 for LocatedInvocationBlockPortV1<'_, Port>
where
    Port: RawSourceTransportPortV1
        + RawExpressionDispatchPortV1
        + RecursiveChildLoweringPortV1<StatementInput = ASTNode>,
{
    fn len(&self) -> usize {
        self.statements.len()
    }

    fn statement_boundary(&mut self, index: usize, point: (BasicBlockId, usize)) -> Result<(), String> {
        if let RawInvocationSourceContextV1::Located { site, body_kind: Some(kind), .. } = &self.source {
            let item = |index| super::raw_invocation_source_item_site::body_item_site(*kind, site, index);
            self.child.record_statement_boundary(
                index.checked_sub(1).map(item),
                (self.statements.len() > 0).then(|| item(index)),
                point,
            )?;
        }
        Ok(())
    }

    fn finish_fallthrough(&mut self, builder: &mut MirBuilder, end: usize) -> Result<(), String> {
        self.child.finish_source_body_v1(builder, &self.source, end)
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        index: usize,
    ) -> Result<Option<ValueId>, String> {
        let statement = self
            .statements
            .next()
            .expect("block driver index stays within the owned source iterator");
        let transport = self.source.body_statement(statement, index);
        self.child
            .with_source_transport_v1(transport, |child, statement| {
                child.lower_statement(builder, statement)
            })
    }
}
