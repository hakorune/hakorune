//! XR-4f-1: the V4 physical program's answer when it refuses an instruction,
//! and how a refused capability becomes a Fit gap at its place.

use crate::mir::{BasicBlockId, MirFunction};

/// Why the V4 physical program refuses an instruction. `capability` is a
/// lowering V4 does not have; otherwise the instruction needs evidence that
/// is missing (an ordinary call without its sealed row, a field access
/// without its field reference), which is a broken contract. The text is the
/// refusal it has always shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct InstructionRefusalV1 {
    pub(super) capability: bool,
    pub(super) reason: &'static str,
}

impl std::ops::Deref for InstructionRefusalV1 {
    type Target = str;
    fn deref(&self) -> &str {
        self.reason
    }
}

/// With a gap collector, a capability refusal is recorded at its place and
/// the projection goes on (`Some`); without one, or for missing evidence,
/// the caller refuses (`None`).
pub(super) fn admission_gap(
    gaps: &mut Option<&mut Vec<crate::mir::compiler::normal_default_pipeline::whole_program_fit::FitGapV1>>,
    refusal: &InstructionRefusalV1,
    function: &MirFunction,
    block: BasicBlockId,
    index: usize,
) -> Option<()> {
    use crate::mir::compiler::normal_default_pipeline::whole_program_fit::{FitGapV1, FitSiteV1};
    let gaps = gaps.as_mut().filter(|_| refusal.capability)?;
    gaps.push(FitGapV1 {
        site: FitSiteV1 { function: function.signature.name.clone(), block: Some(block.0), instruction_index: Some(index) },
        requirement: refusal.reason,
    });
    Some(())
}
