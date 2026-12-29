//! Replace or insert carrier cleanup while keeping the original exit order.
use super::*;

impl RootHomeCleanupOrderV1 {
    /// A completed pending Return result transfers only after prior cleanup.
    /// Its End belongs to later Fault residuals, never Normal/acquisition.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::root_home) fn prepend_fault_only_result(
        &mut self,
        prefix: Vec<RootHomeReleaseOriginV1>,
    ) -> Result<(), String> {
        if prefix.is_empty() {
            return Err(freeze("result-cleanup/empty-plan"));
        }
        let mut full = prefix;
        full.extend_from_slice(&self.full);
        self.replace_sequences(full, &self.normal(), &self.acquisition_fault())
    }

    /// Reorder obligations atomically without replacing their original source
    /// products. New source fields must not require another hand-copy list.
    pub(super) fn replace_sequences(
        &mut self,
        full: Vec<RootHomeReleaseOriginV1>,
        normal: &[RootHomeReleaseOriginV1],
        acquisition_fault: &[RootHomeReleaseOriginV1],
    ) -> Result<(), String> {
        let next = Self::from_sequences(full, normal, acquisition_fault)?;
        self.full = next.full;
        self.normal = next.normal;
        self.acquisition_fault = next.acquisition_fault;
        Ok(())
    }

}
