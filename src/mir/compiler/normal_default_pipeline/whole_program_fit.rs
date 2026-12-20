//! XR-4e/4f: whether the whole finished program can be emitted through the
//! lifecycle V4 route, as one answer. The answer reads the placed module, its
//! strict Verify and the finalized handoff, admits the lifecycle contract once
//! and runs the existing physical projection and lifecycle capability check;
//! it builds no second projection. Selection reads it once (XR-4f), and the
//! V4 consumer takes its `Ready` input instead of issuing another.

use super::published_backend_view::{
    PublishedConsumerV1, PublishedLifecyclePhysicalAbiInputV1, PublishedMirBackendView,
    PublishedObjectStorageProfileV1,
};

/// The whole-program answer.
#[derive(Debug, Clone)]
pub(crate) enum FitV1<'module> {
    /// The physical input V4 emits, already checked for lifecycle capability.
    Ready(PublishedLifecyclePhysicalAbiInputV1<'module>),
    /// Every owner-named place where a legitimate older contract meets a
    /// capability V4 lacks. The first gap is the diagnostic.
    Outside(Vec<FitGapV1>),
    /// A broken contract. `shown` is the refusal the V4 owner shows first in
    /// its own order: a gap met before the breakage, or the breakage.
    Err { broken: String, shown: String },
}

impl FitV1<'_> {
    /// The refusal the V4 owner shows for a program it cannot emit.
    pub(crate) fn shown_refusal_v1(&self) -> Option<&str> {
        match self {
            Self::Ready(_) => None,
            Self::Outside(gaps) => gaps.first().map(|gap| gap.diagnostic.as_str()),
            Self::Err { shown, .. } => Some(shown),
        }
    }
}

/// One capability V4 lacks, at the place whose owner refused it, with the
/// refusal that owner has always shown (display only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FitGapV1 {
    pub(crate) site: FitSiteV1,
    pub(crate) requirement: &'static str,
    pub(crate) diagnostic: String,
}

/// The owner-named place of a gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FitSiteV1 {
    pub(crate) function: String,
    pub(crate) block: Option<u32>,
    pub(crate) instruction_index: Option<usize>,
}

/// What an owner returns when it refuses: a capability gap, or a broken
/// contract. Text is display only.
#[derive(Debug)]
pub(crate) enum FitRefusalV1 {
    Outside(FitGapV1),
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
            FitRefusalV1::Outside(gap) => gap.diagnostic,
            FitRefusalV1::Broken(refusal) => refusal,
        }
    }
}

/// The physical projection and the lifecycle capability check of a view whose
/// lifecycle contract is admitted. The projection collects capability gaps
/// while every other instruction, arm and function is still checked; a broken
/// contract anywhere is an `Err` at once. The entry, ABI and capability checks
/// read every instruction as lowered, so they run only over a projection
/// without gaps: an input with holes is never built.
fn whole_program_fit_v1<'module>(view: &PublishedMirBackendView<'module>) -> FitV1<'module> {
    let mut gaps = Vec::new();
    let broken = |gaps: &[FitGapV1], broken: String| FitV1::Err {
        shown: gaps.first().map_or_else(|| broken.clone(), |gap| gap.diagnostic.clone()),
        broken,
    };
    let program = match view.issue_lifecycle_physical_program_with_gaps_v1(Some(&mut gaps)) {
        Ok(program) => program,
        Err(FitRefusalV1::Outside(gap)) => return FitV1::Outside(vec![gap]),
        Err(FitRefusalV1::Broken(error)) => return broken(&gaps, error),
    };
    if !gaps.is_empty() {
        return FitV1::Outside(gaps);
    }
    let input = match view
        .compiled_entry_contract_from_program(program)
        .map_err(FitRefusalV1::Broken)
        .and_then(|entry| view.physical_abi_input_from_entry_v1(entry))
    {
        Ok(input) => input,
        Err(FitRefusalV1::Outside(gap)) => return FitV1::Outside(vec![gap]),
        Err(FitRefusalV1::Broken(error)) => return broken(&[], error),
    };
    match crate::mir::backend_capability::enforce_published_lifecycle_backend_supported(view, &input) {
        Ok(()) => FitV1::Ready(input),
        Err(error) => broken(&[], error),
    }
}

/// The Fit of the final view of the placed module, and that view once its
/// lifecycle contract is admitted (the contract runs here once). The storage
/// profile is read only by the contract that needs it.
pub(super) fn evaluate_v1<'module>(
    view: PublishedMirBackendView<'module>,
    profile: Result<&'module PublishedObjectStorageProfileV1, &String>,
) -> (FitV1<'module>, Result<PublishedMirBackendView<'module>, String>) {
    // Capture the previous consumer while the view is still unadmitted.
    // Lifecycle admission changes the view's route, even for a program that
    // must stay with its previous physical consumer in this rollout.
    let script_route_gap = view.script_root()
        .filter(|_| view.selected_consumer_v1() != PublishedConsumerV1::Compatibility)
        .map(|script| FitGapV1 {
            site: FitSiteV1 { function: script.key().to_owned(), block: None, instruction_index: None },
            requirement: "script-route",
            diagnostic: super::lifecycle_admission::fault("script-old-consumer"),
        });
    let admitted = match profile {
        Ok(profile) => super::lifecycle_admission::admit_lifecycle_contract(view, profile),
        Err(error) => Err(FitRefusalV1::Broken(error.clone())),
    };
    match admitted {
        Ok(view) => {
            let fit = script_route_gap.map_or_else(
                || whole_program_fit_v1(&view),
                |gap| FitV1::Outside(vec![gap]),
            );
            (fit, Ok(view))
        }
        Err(FitRefusalV1::Outside(gap)) => {
            let refusal = gap.diagnostic.clone();
            (FitV1::Outside(vec![gap]), Err(refusal))
        }
        Err(FitRefusalV1::Broken(error)) => {
            (FitV1::Err { broken: error.clone(), shown: error.clone() }, Err(error))
        }
    }
}
