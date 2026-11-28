//! Sealed resolved-Loop source to portable recipe-source boundary.
//!
//! See `README.md` for the authority and caller-zero contract.

mod loop_cond_break_continue_source;
#[cfg(test)]
mod resolved_source_adapter;

#[cfg(test)]
pub(crate) use resolved_source_adapter::{
    bind_resolved_loop_root_v1, LoopRootSourceBindingRejectV1,
};

pub(crate) use loop_cond_break_continue_source::{
    VerifiedLoopCondBreakContinueSourceForestProjectionV1,
    VerifiedLoopCondSourceExitV1,
};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use loop_cond_break_continue_source::{
    VerifiedLoopCondBreakContinueSourceProjectionV1, VerifiedLoopCondBreakContinueSourceShapeV1,
};
