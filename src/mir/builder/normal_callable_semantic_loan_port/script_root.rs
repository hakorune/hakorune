//! The covered Script root: the same lexical and ownership state as a declared
//! body, with no declaration identity, parameter or caller.

use std::{collections::BTreeMap, rc::Rc};

use crate::mir::builder::normal_callable_binding_materialization_port::{
    CallableBindingMaterializationPortV1, CallableEntryShapeV1,
};
use crate::mir::builder::raw_invocation_source_transport::{
    RawInvocationRootLineageV1, RawInvocationSourceTransportV1, RawSourceTransportPortV1,
};
use crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1;
use crate::mir::MirBuilder;

/// Lend the Script root's own state for the whole program lowering.
pub(in crate::mir::builder) fn with_covered_script_root_v1<R>(
    port: &mut RawInvocationChildPortV1<'_, '_>,
    builder: &mut MirBuilder,
    input: ResolvedOwnerLoweringInputV1<'_>,
    completion: Rc<VerifiedFunctionCompletionV1>,
    ledger: Rc<OrdinaryNewClaimLedgerV1>,
    execute: impl FnOnce(&mut MirBuilder, &mut RawInvocationChildPortV1<'_, '_>) -> Result<R, String>,
) -> Result<R, String> {
    ledger.install_script_root_completion_v1(completion)?;
    super::source_scope::with_callable_source_scope(
        port,
        RawInvocationRootLineageV1::ScriptRoot,
        input,
        None,
        BTreeMap::new(),
        None,
        None,
        ledger,
        None,
        |inner, _| {
            inner.with_source_transport_v1(
                RawInvocationSourceTransportV1::script_semantic_root(()),
                |inner, ()| execute(builder, inner),
            )
        },
    )
}

/// The two ends of the covered Script body inside its wrapper function. Every
/// other root lends no callable state here, so both do nothing for it.
impl super::NormalCallableSemanticPackagePortAdapterV1<'_, '_, '_, '_, '_> {
    pub(in crate::mir::builder) fn open_covered_script_body_v1(
        &mut self,
        builder: &mut MirBuilder,
    ) -> Result<(), String> {
        let Some(state) = self.inner.source_ledger.callable().cloned() else {
            return Ok(());
        };
        let owner = state.borrow().owner();
        state.borrow_mut().select_root_fault_frame()?;
        self.package
            .ordinary_new_claim_ledger()
            .register_new_root(owner)?;
        self.inner.adopt_callable_entry_values_v1(
            builder,
            CallableEntryShapeV1::Static { parameter_count: 0 },
        )
    }

    /// After the last statement, inside the program block so the block's own
    /// scope adds nothing after the exit, and again before the package's
    /// completion check for a body with no statement.
    pub(in crate::mir::builder) fn close_covered_script_body_v1(
        &mut self,
        builder: &mut MirBuilder,
    ) -> Result<(), String> {
        if builder.is_current_block_terminated() {
            return Ok(());
        }
        match self.inner.prepare_implicit_callable_end_v1()? {
            Some(end) => end.emit_program_body_end_v1(builder),
            None => Ok(()),
        }
    }
}
