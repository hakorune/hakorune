//! Resolver-backed source products for the Loop forest handoff.
//!
//! See `README.md` for the source authority boundary.

mod loop_cond_break_continue_source;
pub(crate) use loop_cond_break_continue_source::{
    VerifiedLoopCondBreakContinueSourceForestProjectionV1,
    VerifiedLoopCondSourceExitV1,
};
