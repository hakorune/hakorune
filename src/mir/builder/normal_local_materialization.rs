//! Lower an already located local declaration and publish its completed binding.

use crate::ast::ASTNode;

use super::normal_callable_binding_materialization::freeze;
use super::raw_invocation_source_transport::RawInvocationSourceContextV1;
use super::recursive_child_lowering::RawInvocationChildPortV1;
use super::stmts::variable_stmt::LocalValuePlacement;
use super::stmts::{
    drive_local_statement_with_placement_v1, CompletedLocalStatementV1, RawLegacyLocalInputV1,
};
use super::MirBuilder;

impl RawInvocationChildPortV1<'_, '_> {
    /// The source frame owns the binding, so a constructor lowers a distinct
    /// function-body site.
    pub(in crate::mir::builder) fn lower_source_local_v1(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
    ) -> Result<CompletedLocalStatementV1, String> {
        let source = self.active_source.as_ref();
        let ledger = self
            .source_ledger
            .callable()
            .cloned()
            .expect("callable local lowering has a source ledger");
        let site = source
            .and_then(RawInvocationSourceContextV1::site)
            .cloned()
            .ok_or_else(|| "[freeze:contract][callable-semantic-lowering/local-site]".to_owned())?;
        let input = RawLegacyLocalInputV1::new(input);
        let claims = self.ordinary_new_claim_ledger.clone();
        let mut completed = drive_local_statement_with_placement_v1(
            builder,
            self,
            input,
            |ordinal, value| match &claims {
                Some(claims) => ledger
                    .borrow()
                    .local_placement(&site, ordinal, value, claims),
                None => Ok(LocalValuePlacement::Copy),
            },
        )?;
        ledger
            .borrow_mut()
            .record_completed_local(&site, &completed)?;
        if let Some(claims) = self.ordinary_new_claim_ledger.as_ref() {
            ledger
                .borrow()
                .record_completed_ordinary_new_local(&site, &completed, claims)?;
            for emission in completed.take_checked_initializers() {
                let receipt = completed
                    .bindings()
                    .iter()
                    .find(|row| row.ordinal() == emission.ordinal())
                    .ok_or_else(|| freeze("initializer-expression/completed-ordinal"))?;
                let computed = emission.computed_integer_root_v1();
                let state = &mut builder.function_state;
                let function = state
                    .current_function
                    .as_ref()
                    .ok_or_else(|| freeze("no-function"))?;
                emission.publish(receipt, claims, function)?;
                // Only a published initializer lends its computed result to
                // later reads; its root and Local Copy are kept together.
                if let Some(operator) = computed {
                    state.local_ssa_correspondence.retain_computed_initializer_v1(
                        function,
                        operator,
                        receipt.initializer(),
                        receipt.local(),
                    )?;
                }
            }
        } else if !completed.take_checked_initializers().is_empty() {
            return Err(freeze("initializer-expression/claim-ledger-missing"));
        }
        Ok(completed)
    }
}
