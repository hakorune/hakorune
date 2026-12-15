//! XR-4e: whether the whole finished program can be emitted through the
//! lifecycle V4 route, as one answer. The answer reads the placed module, its
//! strict Verify and the finalized handoff, and runs the existing physical
//! projection and lifecycle capability check; it builds no second projection.
//! It is recorded only: the selected route does not read it yet (XR-4f).

use super::published_backend_view::{
    PublishedLifecyclePhysicalAbiInputV1, PublishedMirBackendView,
    PublishedObjectStorageProfileV1,
};
use crate::mir::verification::ownership_coverage::OwnershipCoverageV1;

/// The whole-program answer: the physical input V4 would emit, or the first
/// owner-named place where a legitimate older contract meets a capability V4
/// does not have yet.
pub(crate) enum FitV1<T> {
    Ready(T),
    Outside { site: FitSiteV1, requirement: &'static str },
}

/// The owner-named place of an `Outside` answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FitSiteV1 {
    pub(crate) function: String,
    pub(crate) block: Option<u32>,
    pub(crate) instruction_index: Option<usize>,
}

/// The lifecycle contract admission, the physical projection and the
/// lifecycle capability check, in the order the V4 consumer runs them. A
/// broken contract after issue is an `Err`.
pub(super) fn whole_program_fit_v1<'view, 'module>(
    view: &'view PublishedMirBackendView<'module>,
) -> Result<FitV1<PublishedLifecyclePhysicalAbiInputV1<'module>>, String> {
    let input = match view.issue_lifecycle_physical_abi_input() {
        Ok(input) => input,
        Err(error) => {
            return match view.take_fit_outside_v1() {
                Some((site, requirement)) => Ok(FitV1::Outside { site, requirement }),
                None => Err(error),
            };
        }
    };
    crate::mir::backend_capability::enforce_published_lifecycle_backend_supported(view, &input)?;
    Ok(FitV1::Ready(input))
}

/// The recorded answer: `Ready` (the issued input is not kept beyond its
/// view), `Outside`, or the named failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FitRecordV1 {
    Ready,
    Outside { site: FitSiteV1, requirement: &'static str },
    Err(String),
}

/// The whole-program Fit of the placed module: a fresh view of the same
/// module, handoff and strict Verify, the lifecycle contract admission and
/// the existing physical projection. Selection does not read it.
pub(super) fn record_v1(
    module: &crate::mir::MirModule,
    selected_normal_admission: bool,
    retained_root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    artifact_verification: &Result<(), Vec<crate::mir::VerificationError>>,
    exit_rows: &crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1,
    profile: Result<&PublishedObjectStorageProfileV1, &String>,
) -> FitRecordV1 {
    let answer = (|| -> Result<FitRecordV1, String> {
        let view = if selected_normal_admission {
            super::published_backend_view::PublishedMirBackendView::try_new_selected_normal(module)
        } else { super::published_backend_view::PublishedMirBackendView::try_new(module) }
            .map_err(|error| error.to_string())?
            .bind_finalized_root_handoff(retained_root)?
            .bind_strict_final_verification(artifact_verification)
            .bind_verified_local_slot_writes()?
            .bind_ownership_coverage(OwnershipCoverageV1::for_module(module, exit_rows));
        let view = if view.retained_script_array().is_some() {
            view
        } else {
            super::lifecycle_admission::admit_lifecycle_contract(view, profile.map_err(Clone::clone)?)?
        };
        Ok(match whole_program_fit_v1(&view)? {
            FitV1::Ready(_) => FitRecordV1::Ready,
            FitV1::Outside { site, requirement } => FitRecordV1::Outside { site, requirement },
        })
    })();
    answer.unwrap_or_else(FitRecordV1::Err)
}
