//! Select the original Home suffix after the argument-entry transitions.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn expression_home_unwind_at_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        current: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        override_unwind: Option<&[HomeCleanupActionV1]>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        if current
            .iter()
            .any(|home| !frame.prior_homes().contains(home))
        {
            return Err(freeze("borrowed-actual/source-identity"));
        }
        if let Some(original) = override_unwind {
            let mut projected = original.to_vec();
            for home in frame
                .prior_homes()
                .iter()
                .filter(|home| !current.contains(home))
            {
                for operation in self.prior_home_unwind_for(std::slice::from_ref(home))? {
                    let mut positions =
                        projected
                            .iter()
                            .enumerate()
                            .filter_map(|(index, candidate)| {
                                (candidate == &operation).then_some(index)
                            });
                    let position = positions
                        .next()
                        .ok_or_else(|| freeze("borrowed-actual/source-identity"))?;
                    if positions.next().is_some() {
                        return Err(freeze("borrowed-actual/source-identity"));
                    }
                    projected.remove(position);
                }
            }
            return Ok(projected);
        }
        self.prior_home_unwind_for(current)
    }

}
