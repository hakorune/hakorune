//! Consume the completed source call in the existing Invoke and cleanup writer.
use super::{ASTNode, MirBuilder, RawInvocationChildPortV1, ValueId};
use crate::mir::builder::ordinary_new_admission::selected::{
    emit_scalar_operation_with_pending_v1, fault_frame_binding, root_graph::RawRootGraphWriterV1,
    FaultCleanupPlanV1,
};
use crate::mir::instruction::{InvokeOperation, PluginInvokeV1};
use crate::mir::resolved_semantics::{OwnedExprSiteV1, SourceExprSiteV1};

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lower_selected_plugin_call_v1(
        &mut self,
        builder: &mut MirBuilder,
        syntax: &ASTNode,
    ) -> Result<Option<ValueId>, String> {
        let (Some(ledger), Some(state), Some(node)) = (
            self.ordinary_new_claim_ledger.as_ref(),
            self.source_ledger.callable(),
            self.current_source_site_v1(),
        ) else {
            return Ok(None);
        };
        let mut state = state.borrow_mut();
        let owner = state.owner();
        let site = SourceExprSiteV1::from_node(node);
        let Some((call, homes)) = ledger.plugin_call_v1(owner, &site) else {
            return Ok(None);
        };
        let receiver = match (syntax, &call.receiver_site) {
            (
                ASTNode::New {
                    class,
                    arguments,
                    field_initializers,
                    ..
                },
                None,
            ) if class == &call.declaration.box_name
                && arguments.is_empty()
                && field_initializers.is_empty() =>
            {
                None
            }
            (
                ASTNode::MethodCall {
                    method, arguments, ..
                },
                Some(receiver),
            ) if method == &call.declaration.selector && arguments.is_empty() => Some(
                state
                    .take_exact_lexical_value(owner, receiver.node(), call.binding)
                    .map_err(|issue| issue.to_string())?,
            ),
            _ => return Err("[freeze:contract][plugin/source-call-drift]".into()),
        };
        let operation = PluginInvokeV1 {
            config: call.config.clone(),
            registry: call.registry.clone(),
            declaration: call.declaration.clone(),
            receiver,
        };
        if !operation.has_checked_signature() {
            return Err("[freeze:contract][plugin/source-call-signature]".into());
        }
        let pending = FaultCleanupPlanV1::unwind(Vec::new(), ledger.prior_home_unwind_for(homes)?);
        let pending = if call.owns_fault_cleanup() { pending.private() } else { pending };
        let frame = state.borrow_fault_frame(builder)?;
        let mut bindings = vec![fault_frame_binding(builder, &state, frame)?];
        let (value, _, _) = emit_scalar_operation_with_pending_v1(
            builder,
            &mut RawRootGraphWriterV1,
            InvokeOperation::PluginInvoke(operation),
            frame,
            &pending,
            &mut bindings,
        )?;
        let site = OwnedExprSiteV1::new(owner, site);
        if receiver.is_none() {
            ledger.install_external_home_v1(site.clone(), call, value)?;
        }
        ledger.record_external_call_v1(site, value, bindings)?;
        Ok(Some(value))
    }
}
