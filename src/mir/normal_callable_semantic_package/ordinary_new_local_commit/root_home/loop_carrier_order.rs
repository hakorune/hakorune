//! Replace or insert carrier cleanup while keeping the original exit order.
use super::*;
use super::super::RootHomeReleaseSubjectV1;

impl RootHomeCleanupOrderV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::root_home) fn insert_text_carrier_ends(
        &mut self,
        prior: &[crate::mir::resolved_semantics::BindingRefV1],
        ends: &[RootHomeReleaseOriginV1],
    ) -> Result<(), String> {
        let at = self
            .full
            .iter()
            .position(|origin| {
                origin
                    .binding()
                    .is_some_and(|binding| prior.contains(&binding))
            })
            .unwrap_or(self.full.len());
        let mut full = self.full.to_vec();
        let mut additions = Vec::new();
        for end in ends {
            if matches!(end.subject(), RootHomeReleaseSubjectV1::Binding(binding) if prior.contains(binding)) {
                let mut matches = full.iter_mut().filter(|origin| origin.subject() == end.subject());
                let original = matches.next().ok_or_else(|| freeze("root-exit-origin-order"))?;
                if matches.next().is_some() {
                    return Err(freeze("root-exit-origin-order"));
                }
                *original = end.clone();
            } else {
                additions.push(end.clone());
            }
        }
        let added = additions.len();
        full.splice(at..at, additions);
        let with_ends = |indices: &[usize]| {
            let mut indices = indices.to_vec();
            splice_cleanup_indices_v2(&mut indices, at, added, true);
            indices.into_iter().map(|index| full[index].clone()).collect::<Vec<_>>()
        };
        let normal = with_ends(&self.normal);
        let acquisition_fault = with_ends(&self.acquisition_fault);
        self.replace_sequences(full, &normal, &acquisition_fault)
    }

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
