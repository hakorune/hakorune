//! Verification local to function-relative direct-call observation rows.

use super::direct_call::ResolvedDirectCallVerificationErrorV1;
use super::product::ResolvedFunctionDataV1;

pub(super) fn verify_direct_call_observations(
    data: &ResolvedFunctionDataV1,
) -> Result<(), ResolvedDirectCallVerificationErrorV1> {
    for (site, observation) in &data.direct_call_observations {
        if observation.argument_sites().len() != observation.arity() as usize {
            return Err(
                ResolvedDirectCallVerificationErrorV1::ArgumentSiteCardinalityMismatch {
                    site: site.clone(),
                },
            );
        }
        let mut argument_sites = std::collections::BTreeSet::new();
        for argument in observation.argument_sites() {
            if !argument_sites.insert(argument) {
                return Err(
                    ResolvedDirectCallVerificationErrorV1::DuplicateArgumentSite {
                        site: argument.clone(),
                    },
                );
            }
        }
    }
    Ok(())
}
