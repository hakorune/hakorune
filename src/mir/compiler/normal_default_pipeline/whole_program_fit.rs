//! XR-4e/4f-1: whether the whole finished program can be emitted through the
//! lifecycle V4 route, as one answer. The answer reads the placed module, its
//! strict Verify and the finalized handoff, admits the lifecycle contract once
//! and runs the existing physical projection and lifecycle capability check;
//! it builds no second projection. The selected route does not read it yet.

use super::published_backend_view::{
    PublishedLifecyclePhysicalAbiInputV1, PublishedMirBackendView,
    PublishedObjectStorageProfileV1,
};

/// The whole-program answer: the physical input V4 would emit, or every
/// owner-named place where a legitimate older contract meets a capability V4
/// does not have yet. The first gap is the diagnostic site.
pub(crate) enum FitV1<T> {
    Ready(T),
    Outside(Vec<FitGapV1>),
}

/// One capability V4 lacks, at the place whose owner refused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FitGapV1 {
    pub(crate) site: FitSiteV1,
    pub(crate) requirement: &'static str,
}

/// The owner-named place of a gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FitSiteV1 {
    pub(crate) function: String,
    pub(crate) block: Option<u32>,
    pub(crate) instruction_index: Option<usize>,
}

/// What an owner returns when it refuses: a capability gap with the refusal
/// text it has always shown, or a broken contract. Text is display only.
#[derive(Debug)]
pub(crate) enum FitRefusalV1 {
    Outside { gap: FitGapV1, refusal: String },
    Broken(String),
}

impl From<String> for FitRefusalV1 {
    fn from(error: String) -> Self {
        Self::Broken(error)
    }
}

impl From<FitRefusalV1> for String {
    fn from(refusal: FitRefusalV1) -> Self {
        match refusal {
            FitRefusalV1::Outside { refusal, .. } | FitRefusalV1::Broken(refusal) => refusal,
        }
    }
}

/// The physical projection and the lifecycle capability check of a view whose
/// lifecycle contract is admitted. The projection collects capability gaps
/// while every other instruction, arm and function is still checked; a broken
/// contract anywhere is an `Err` at once. The entry, ABI and capability checks
/// read every instruction as lowered, so they run only over a projection
/// without gaps: an input with holes is never built.
pub(super) fn whole_program_fit_v1<'module>(
    view: &PublishedMirBackendView<'module>,
) -> Result<FitV1<PublishedLifecyclePhysicalAbiInputV1<'module>>, String> {
    let mut gaps = Vec::new();
    let outside = |gap| Ok(FitV1::Outside(vec![gap]));
    let program = match view.issue_lifecycle_physical_program_with_gaps_v1(Some(&mut gaps)) {
        Ok(program) => program,
        Err(FitRefusalV1::Outside { gap, .. }) => return outside(gap),
        Err(FitRefusalV1::Broken(error)) => return Err(error),
    };
    if !gaps.is_empty() {
        return Ok(FitV1::Outside(gaps));
    }
    let entry = view.compiled_entry_contract_from_program(program)?;
    let input = match view.physical_abi_input_from_entry_v1(entry) {
        Ok(input) => input,
        Err(FitRefusalV1::Outside { gap, .. }) => return outside(gap),
        Err(FitRefusalV1::Broken(error)) => return Err(error),
    };
    crate::mir::backend_capability::enforce_published_lifecycle_backend_supported(view, &input)?;
    Ok(FitV1::Ready(input))
}

/// The recorded answer: `Ready`, every gap, or the named broken contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FitRecordV1 {
    Ready,
    Outside(Vec<FitGapV1>),
    Err(String),
}

/// The Fit of a fresh view of the placed module, and that view once its
/// lifecycle contract is admitted (the contract runs here once; the selected
/// V4 route reuses the admitted view). A Script Array root keeps its own
/// contract and is not admitted again.
pub(super) fn evaluate_v1<'module>(
    view: PublishedMirBackendView<'module>,
    profile: Result<&'module PublishedObjectStorageProfileV1, &String>,
) -> (FitRecordV1, Result<PublishedMirBackendView<'module>, String>) {
    let admitted = if view.retained_script_array().is_some() {
        Ok(view)
    } else {
        match profile {
            Ok(profile) => super::lifecycle_admission::admit_lifecycle_contract(view, profile),
            Err(error) => Err(FitRefusalV1::Broken(error.clone())),
        }
    };
    match admitted {
        Ok(view) => {
            let record = match whole_program_fit_v1(&view) {
                Ok(FitV1::Ready(_)) => FitRecordV1::Ready,
                Ok(FitV1::Outside(gaps)) => FitRecordV1::Outside(gaps),
                Err(error) => FitRecordV1::Err(error),
            };
            (record, Ok(view))
        }
        Err(FitRefusalV1::Outside { gap, refusal }) => (FitRecordV1::Outside(vec![gap]), Err(refusal)),
        Err(FitRefusalV1::Broken(error)) => (FitRecordV1::Err(error.clone()), Err(error)),
    }
}
