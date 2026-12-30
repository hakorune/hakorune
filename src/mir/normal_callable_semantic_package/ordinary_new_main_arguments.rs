//! Retain the same Main wrapper source/emission through the existing root ledger.
use crate::mir::builder::main_arguments_fault as fault;
use super::*;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction};
impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn finish_main_arguments_after_phi_materialization_v1(
        &self,
        function: &mut MirFunction,
    ) -> Result<(), String> {
        let mut slot = self.main_arguments.borrow_mut();
        let Some(emission) = slot.as_mut() else {
            return Ok(());
        };
        let owner = self.root_owner().ok_or_else(|| fault("root-completion"))?;
        if emission.owner() != owner {
            return Err(fault("source-mismatch"));
        }
        let emission = Rc::get_mut(emission).ok_or_else(|| fault("emission-shared-before-finish"))?;
        emission.finish(function)
    }

    /// Lend the same source-only policy to ABI selection and physical emission.
    pub(in crate::mir) fn main_arguments_source_v1(
        &self,
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
        identity: &crate::parser::CallableDeclarationIdentityV1,
    ) -> Result<Rc<MainArgumentsSourceV1>, String> {
        let source = self.main_arguments_source.as_ref().ok_or_else(|| fault("source-missing"))?;
        let key = self.app_main_catalog_key.as_ref().ok_or_else(|| fault("source-key"))?;
        let original = self.app_main_identity.as_ref().ok_or_else(|| fault("root-identity"))?;
        if !original.same_as(identity) || !source.corroborates_anchor(input.owner(), original, key)
            || !source.corroborates_input(input, identity) {
            return Err(fault("source-mismatch"));
        }
        Ok(Rc::clone(source))
    }
    pub(in crate::mir) fn retain_main_arguments_v1(
        &self,
        emission: crate::mir::builder::MainArgumentsEmissionV1,
    ) -> Result<(), String> {
        corroborate_main_arguments_v1(self, &emission)?;
        let mut slot = self.main_arguments.borrow_mut();
        if slot.is_some() {
            return Err(fault("duplicate-entry"));
        }
        *slot = Some(Rc::new(emission));
        Ok(())
    }
    pub(super) fn main_arguments_original_bindings_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Vec<(BasicBlockId, MirInstruction)> {
        self.main_arguments
            .borrow()
            .as_ref()
            .filter(|row| row.owner() == owner)
            .map_or_else(Vec::new, |row| row.original_bindings())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn body_fault_exit(
        &self,
        owner: FunctionOwnerIdV1,
        project: impl FnOnce(&(BasicBlockId, MirInstruction)) -> Result<BasicBlockId, String>,
    ) -> Result<crate::mir::builder::BodyFaultExit, String> {
        let slot = self.main_arguments.borrow();
        let Some(emission) = slot.as_ref().filter(|row| row.owner() == owner) else {
            return Ok(Default::default());
        };
        corroborate_main_arguments_v1(self, emission)?;
        let mut expected = emission.body_fault_exit()?;
        if let Some(failed) = expected.allocation_failure.as_mut() {
            failed.0 = project(failed)?;
        }
        Ok(expected)
    }

    pub(crate) fn main_arguments_release_suffix_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        if !self
            .main_arguments
            .borrow()
            .as_ref()
            .filter(|row| row.owner() == owner)
            .map(|row| row.body_fault_exit())
            .transpose()?
            .is_some_and(|exit| exit.outer.is_some())
        {
            return Ok(Vec::new());
        }
        Ok(self
            .main_arguments_projected_bindings_v1(function, |row| Ok(row.clone()))?
            .into_iter()
            .filter(|(_, row)| matches!(row, MirInstruction::ArrayResidenceRelease { .. }))
            .collect())
    }
    pub(super) fn main_arguments_projected_bindings_v1(
        &self,
        function: &MirFunction,
        map: impl FnMut(
            &(BasicBlockId, MirInstruction),
        ) -> Result<(BasicBlockId, MirInstruction), String>,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let slot = self.main_arguments.borrow();
        let Some(emission) = slot.as_ref() else {
            return Ok(Vec::new());
        };
        corroborate_main_arguments_v1(self, emission)?;
        emission.projected_bindings(function, map)
    }
}

/// Lowering can read the wrapper's original declaration before the body is complete.
fn corroborate_main_arguments_v1(
    ledger: &OrdinaryNewClaimLedgerV1,
    emission: &crate::mir::builder::MainArgumentsEmissionV1,
) -> Result<(), String> {
    let source = ledger.main_arguments_source.as_ref().ok_or_else(|| fault("source-missing"))?;
    if !emission.corroborates_source(source.owner(), source) {
        return Err(fault("source-mismatch"));
    }
    Ok(())
}
