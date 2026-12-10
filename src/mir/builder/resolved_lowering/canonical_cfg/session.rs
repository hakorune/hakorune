use super::error::{require_block, CanonicalCfgBlockRoleV1, CanonicalCfgErrorV1};
use super::predecessors::{derive_and_verify_predecessors, TerminatorPredecessorsV1};
#[cfg(test)]
use crate::mir::builder::MirBuilder;
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
#[cfg(test)]
use crate::mir::ValueId;
use crate::mir::{BasicBlock, BasicBlockId, MirFunction, MirInstruction};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::builder) struct VerifiedPredecessorsV1 {
    block: BasicBlockId,
    predecessors: Box<[BasicBlockId]>,
}

impl VerifiedPredecessorsV1 {
    pub(in crate::mir::builder) fn block(&self) -> BasicBlockId {
        self.block
    }

    pub(in crate::mir::builder) fn predecessors(&self) -> &[BasicBlockId] {
        &self.predecessors
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn from_test_parts(
        block: BasicBlockId,
        mut predecessors: Vec<BasicBlockId>,
    ) -> Self {
        predecessors.sort_unstable();
        predecessors.dedup();
        Self {
            block,
            predecessors: predecessors.into_boxed_slice(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::builder) struct VerifiedCanonicalCfgV1 {
    blocks: Box<[VerifiedPredecessorsV1]>,
}

impl VerifiedCanonicalCfgV1 {
    pub(in crate::mir::builder) fn blocks(&self) -> &[VerifiedPredecessorsV1] {
        &self.blocks
    }
}

#[derive(Debug, Default)]
struct CanonicalCfgCreationStateV1 {
    owner: Option<FunctionOwnerIdV1>,
    created: BTreeSet<BasicBlockId>,
}

impl CanonicalCfgCreationStateV1 {
    fn is_empty(&self) -> bool {
        self.owner.is_none() && self.created.is_empty()
    }
    fn bind_source_owner(&mut self, owner: FunctionOwnerIdV1) -> Result<(), String> {
        if self.owner.is_some_and(|old| old != owner) {
            return Err("[freeze:contract][canonical-control/foreign-owner]".to_owned());
        }
        self.owner = Some(owner);
        Ok(())
    }
    fn record_created(&mut self, block: BasicBlockId) {
        self.created.insert(block);
    }
}

#[derive(Debug, Default)]
pub(in crate::mir::builder) struct CanonicalCfgSessionV1 {
    pub(super) sealed: BTreeMap<BasicBlockId, VerifiedPredecessorsV1>,
    creation: CanonicalCfgCreationStateV1,
    pub(super) forward_predecessors: RefCell<Option<TerminatorPredecessorsV1>>,
}

impl CanonicalCfgSessionV1 {
    pub(in crate::mir::builder) fn is_empty_for_commit(&self) -> bool {
        self.sealed.is_empty()
            && self.creation.is_empty()
            && self.forward_predecessors.borrow().is_none()
    }
    pub(in crate::mir::builder) fn bind_source_owner(
        &mut self,
        owner: FunctionOwnerIdV1,
    ) -> Result<(), String> {
        self.creation.bind_source_owner(owner)
    }
    #[cfg(test)]
    pub(in crate::mir::builder) fn new() -> Self {
        Self::default()
    }

    pub(in crate::mir::builder) fn create_block(
        &mut self,
        function: &mut MirFunction,
        block: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        if function.get_block(block).is_some() {
            return Err(CanonicalCfgErrorV1::BlockAlreadyExists { block });
        }
        let incoming = self.forward_predecessors(function).remove(&block);
        let mut created = BasicBlock::new(block);
        if let Some(incoming) = incoming {
            created.predecessors = incoming;
        }
        function.add_block(created);
        self.creation.record_created(block);
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn select_block(
        &self,
        builder: &mut MirBuilder,
        block: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        let missing = || CanonicalCfgErrorV1::MissingBlock {
            block,
            role: CanonicalCfgBlockRoleV1::Source,
        };
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(&missing)?;
        require_block(function, block, CanonicalCfgBlockRoleV1::Source)?;
        builder.start_new_block(block).map_err(|_| missing())
    }

    pub(in crate::mir::builder) fn emit_jump(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        target: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        self.preflight_edge(function, source, &[target])?;
        self.commit_prepared_jump(function, source, target, None);
        Ok(())
    }

    /// Check the sources of a prepared control construct without requiring
    /// its reserved targets to be installed yet.
    pub(in crate::mir::builder) fn check_prepared_sources(
        &self,
        function: &MirFunction,
        sources: impl IntoIterator<Item = BasicBlockId>,
    ) -> Result<(), CanonicalCfgErrorV1> {
        let mut distinct = std::collections::BTreeSet::new();
        for source in sources {
            let block = require_block(function, source, CanonicalCfgBlockRoleV1::Source)?;
            if block.is_terminated() || !distinct.insert(source) {
                return Err(CanonicalCfgErrorV1::SourceAlreadyTerminated { source });
            }
        }
        Ok(())
    }

    /// The selected target may be reserved for a subsequent CFG block creation.
    pub(in crate::mir::builder) fn commit_prepared_jump(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        target: BasicBlockId,
        edge_args: Option<crate::mir::EdgeArgs>,
    ) {
        self.commit_instruction(
            function,
            source,
            MirInstruction::Jump { target, edge_args },
            None,
        );
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn emit_return(
        &self,
        function: &mut MirFunction,
        source: BasicBlockId,
        value: Option<ValueId>,
    ) -> Result<(), CanonicalCfgErrorV1> {
        self.preflight_terminator(function, source)?;
        self.commit_instruction(function, source, MirInstruction::Return { value }, None);
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn seal_block(
        &mut self,
        function: &mut MirFunction,
        block: BasicBlockId,
    ) -> Result<VerifiedPredecessorsV1, CanonicalCfgErrorV1> {
        let raw = require_block(function, block, CanonicalCfgBlockRoleV1::Seal)?;
        if raw.is_sealed() || self.sealed.contains_key(&block) {
            return Err(CanonicalCfgErrorV1::SealTwice { block });
        }

        let witness = self
            .predecessor_witnesses(function)?
            .into_iter()
            .find(|witness| witness.block == block)
            .expect("seal block was checked");
        function
            .get_block_mut(block)
            .expect("seal block was checked")
            .seal();
        self.sealed.insert(block, witness.clone());
        Ok(witness)
    }

    /// Observe actual edges without closing a block against later writers.
    /// The function owner rechecks these witnesses at its final close.
    pub(in crate::mir::builder) fn predecessor_witnesses(
        &self,
        function: &MirFunction,
    ) -> Result<Vec<VerifiedPredecessorsV1>, CanonicalCfgErrorV1> {
        Ok(derive_and_verify_predecessors(function)?
            .into_iter()
            .map(|(block, incoming)| VerifiedPredecessorsV1 {
                block,
                predecessors: incoming.into_iter().collect(),
            })
            .collect())
    }

    /// Adopt completed prefix/checked-packet blocks and seal open blocks once
    /// all function edges are known. Existing seals must keep their witnesses.
    pub(in crate::mir::builder) fn close_function_blocks(
        &mut self,
        function: &mut MirFunction,
    ) -> Result<Vec<VerifiedPredecessorsV1>, CanonicalCfgErrorV1> {
        let witnesses = self.predecessor_witnesses(function)?;
        self.validate_recorded_seals(function, &witnesses, false)?;
        for witness in &witnesses {
            function
                .get_block_mut(witness.block)
                .expect("witness block")
                .seal();
            self.sealed.insert(witness.block, witness.clone());
        }
        Ok(witnesses)
    }

    pub(in crate::mir::builder) fn finish(
        self,
        function: &MirFunction,
    ) -> Result<VerifiedCanonicalCfgV1, CanonicalCfgErrorV1> {
        self.validate_finish(function)?;

        Ok(VerifiedCanonicalCfgV1 {
            blocks: self
                .sealed
                .into_values()
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        })
    }

    pub(in crate::mir::builder) fn validate_finish(
        &self,
        function: &MirFunction,
    ) -> Result<(), CanonicalCfgErrorV1> {
        let witnesses = self.predecessor_witnesses(function)?;
        self.validate_recorded_seals(function, &witnesses, true)
    }

    fn validate_recorded_seals(
        &self,
        function: &MirFunction,
        current: &[VerifiedPredecessorsV1],
        require_all: bool,
    ) -> Result<(), CanonicalCfgErrorV1> {
        for witness in current {
            let block = witness.block;
            let Some(previous) = self.sealed.get(&block) else {
                if require_all {
                    return Err(CanonicalCfgErrorV1::UnsealedBlockAtFinish { block });
                }
                continue;
            };
            if !function
                .get_block(block)
                .expect("witness block")
                .is_sealed()
            {
                return Err(CanonicalCfgErrorV1::SealStateMismatch { block });
            }
            if previous != witness {
                return Err(CanonicalCfgErrorV1::SealedPredecessorsChanged {
                    block,
                    sealed: previous.predecessors.clone(),
                    current: witness.predecessors.clone(),
                });
            }
        }
        for block in self.sealed.keys().copied() {
            if function.get_block(block).is_none() {
                return Err(CanonicalCfgErrorV1::SealedBlockRemoved { block });
            }
        }
        Ok(())
    }

    pub(in crate::mir::builder::resolved_lowering::canonical_cfg) fn preflight_edge(
        &self,
        function: &MirFunction,
        source: BasicBlockId,
        targets: &[BasicBlockId],
    ) -> Result<(), CanonicalCfgErrorV1> {
        let source_block = require_block(function, source, CanonicalCfgBlockRoleV1::Source)?;
        for target in targets.iter().copied() {
            require_block(function, target, CanonicalCfgBlockRoleV1::Target)?;
        }
        derive_and_verify_predecessors(function)?;
        if source_block.is_terminated() {
            return Err(CanonicalCfgErrorV1::SourceAlreadyTerminated { source });
        }
        for target in targets.iter().copied() {
            let target_block = function.get_block(target).expect("target was checked");
            if target_block.is_sealed() || self.sealed.contains_key(&target) {
                return Err(CanonicalCfgErrorV1::EdgeAfterSeal { source, target });
            }
        }
        Ok(())
    }

    #[cfg(test)]
    fn preflight_terminator(
        &self,
        function: &MirFunction,
        source: BasicBlockId,
    ) -> Result<(), CanonicalCfgErrorV1> {
        let source_block = require_block(function, source, CanonicalCfgBlockRoleV1::Source)?;
        derive_and_verify_predecessors(function)?;
        if source_block.is_terminated() {
            return Err(CanonicalCfgErrorV1::SourceAlreadyTerminated { source });
        }
        if source_block.is_sealed() || self.sealed.contains_key(&source) {
            return Err(CanonicalCfgErrorV1::SourceAfterSeal { source });
        }
        Ok(())
    }
}
