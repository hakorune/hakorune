//! Canonical branch terminator emission owned by one CFG session.
//!
//! Preflight verifies the current MIR shape and both open targets. The same
//! operation then installs the terminator and its predecessor witnesses.

use super::error::CanonicalCfgErrorV1;
use super::session::CanonicalCfgSessionV1;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};

impl CanonicalCfgSessionV1 {
    #[cfg(test)]
    pub(in crate::mir::builder) fn emit_branch(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        condition: ValueId,
        then_block: BasicBlockId,
        else_block: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        self.emit_branch_with_edge_args(
            function,
            source,
            condition,
            (then_block, else_block),
            (None, None),
        )
    }

    pub(in crate::mir::builder) fn emit_branch_with_edge_args(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        condition: ValueId,
        targets: (BasicBlockId, BasicBlockId),
        args: (Option<crate::mir::EdgeArgs>, Option<crate::mir::EdgeArgs>),
    ) -> Result<(), CanonicalCfgErrorV1> {
        self.preflight_branch(function, source, targets.0, targets.1)?;
        self.commit_prepared_branch(
            function, source, condition, targets, args,
        );
        Ok(())
    }

    pub(super) fn preflight_branch(
        &self,
        function: &MirFunction,
        source: BasicBlockId,
        then_block: BasicBlockId,
        else_block: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        if then_block == else_block {
            return Err(CanonicalCfgErrorV1::DuplicateEdge {
                source,
                target: then_block,
            });
        }
        self.preflight_edge(function, source, &[then_block, else_block])?;
        Ok(())
    }

    /// Commit the selected branch after its caller has prepared both edges.
    pub(in crate::mir::builder) fn commit_prepared_branch(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        condition: ValueId,
        targets: (BasicBlockId, BasicBlockId),
        args: (Option<crate::mir::EdgeArgs>, Option<crate::mir::EdgeArgs>),
    ) {
        self.commit_instruction(
            function,
            source,
            MirInstruction::Branch {
                condition,
                then_bb: targets.0,
                else_bb: targets.1,
                then_edge_args: args.0,
                else_edge_args: args.1,
            },
            None,
        );
    }
}
