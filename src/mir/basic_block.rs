/*!
 * MIR Basic Block - Control Flow Graph Building Block
 *
 * SSA-form basic blocks with phi functions and terminator instructions
 */

use super::spanned_instruction::{SpannedInstRef, SpannedInstruction};
use super::{EffectMask, MirInstruction, ValueId};
use crate::ast::Span;
use crate::mir::edge_args::{EdgeArgs, JumpArgsLayout};
use crate::runtime::get_global_ring0;
pub use hakorune_mir_core::{BasicBlockId, BasicBlockIdGenerator};
use std::collections::BTreeSet; // Phase 69-3: HashSet → BTreeSet for determinism
use std::fmt;

/// Outgoing edge from a basic block
#[derive(Debug, Clone)]
pub struct OutEdge {
    pub target: BasicBlockId,
    pub args: Option<EdgeArgs>,
}

/// A basic block in SSA form
#[derive(Debug, Clone)]
pub struct BasicBlock {
    /// Unique identifier for this block
    pub id: BasicBlockId,

    /// Instructions in this block (excluding terminator)
    pub instructions: Vec<MirInstruction>,

    /// Span per instruction (aligned with `instructions`)
    pub instruction_spans: Vec<Span>,

    /// Terminator instruction (branch, jump, or return)
    pub terminator: Option<MirInstruction>,

    /// Span for the terminator instruction
    pub terminator_span: Option<Span>,

    /// Predecessors in the control flow graph
    /// Phase 69-3: BTreeSet for deterministic iteration order
    pub predecessors: BTreeSet<BasicBlockId>,

    /// Successors in the control flow graph
    /// Phase 69-3: BTreeSet for deterministic iteration order
    pub successors: BTreeSet<BasicBlockId>,

    /// Combined effect mask for all instructions in this block
    pub effects: EffectMask,

    /// Whether this block is reachable from the entry block
    pub reachable: bool,

    /// Is this block sealed? (all predecessors are known)
    pub sealed: bool,

    /// Phase 260 P2: Return environment metadata
    /// Return has no edge-args operand, so we keep metadata for continuation.
    /// When a JoinIR Jump is converted to MIR Return, this field preserves
    /// all the Jump args (not just the first one) so that exit PHI can correctly
    /// merge carrier values from multiple exit paths.
    pub return_env: Option<Vec<ValueId>>,
    /// Phase 260 P2: Layout for return environment
    pub return_env_layout: Option<JumpArgsLayout>,
}

impl BasicBlock {
    /// Create a new basic block
    pub fn new(id: BasicBlockId) -> Self {
        Self {
            id,
            instructions: Vec::new(),
            instruction_spans: Vec::new(),
            terminator: None,
            terminator_span: None,
            predecessors: BTreeSet::new(), // Phase 69-3: BTreeSet for determinism
            successors: BTreeSet::new(),   // Phase 69-3: BTreeSet for determinism
            effects: EffectMask::PURE,
            reachable: false,
            sealed: false,
            return_env: None,        // Phase 260 P2: No return env by default
            return_env_layout: None, // Phase 260 P2: Unknown by default
        }
    }

    /// Add an instruction to this block
    pub fn add_instruction(&mut self, instruction: MirInstruction) {
        self.add_instruction_with_span(instruction, Span::unknown());
    }

    /// Add an instruction with explicit span to this block
    pub fn add_instruction_with_span(&mut self, instruction: MirInstruction, span: Span) {
        // Update effect mask
        self.effects = self.effects | instruction.effects();

        // Check if this is a terminator instruction
        if self.is_terminator(&instruction) {
            if self.terminator.is_some() {
                panic!("Basic block {} already has a terminator", self.id);
            }
            self.terminator = Some(instruction);
            self.terminator_span = Some(span);

            // Update successors based on terminator
            self.update_successors_from_terminator();
        } else {
            self.instructions.push(instruction);
            self.instruction_spans.push(span);
        }
    }

    /// Add instruction before terminator (for edge-copy in PHI-off mode)
    /// If no terminator exists, behaves like add_instruction()
    pub fn add_instruction_before_terminator(&mut self, instruction: MirInstruction) {
        // Update effect mask
        self.effects = self.effects | instruction.effects();

        // Non-terminator instructions always go into instructions vec
        if !self.is_terminator(&instruction) {
            self.instructions.push(instruction);
            self.instruction_spans.push(Span::unknown());
        } else {
            panic!("Cannot add terminator via add_instruction_before_terminator");
        }
    }

    /// Check if an instruction is a terminator
    pub(in crate::mir) fn is_terminator(&self, instruction: &MirInstruction) -> bool {
        matches!(
            instruction,
            MirInstruction::Branch { .. }
                | MirInstruction::Invoke { .. }
                | MirInstruction::ReturnFault { .. }
                | MirInstruction::Jump { .. }
                | MirInstruction::Return { .. }
                | MirInstruction::CheckedCallOut { .. }
                | MirInstruction::PinnedTextResidenceEnter { .. }
                | MirInstruction::PinnedTextResidenceTrap { .. }
                | MirInstruction::CheckedCallOutFault { .. }
                | MirInstruction::Throw { .. }
        )
    }

    /// Update successors based on the terminator instruction
    fn update_successors_from_terminator(&mut self) {
        self.successors = self.successors_from_terminator();
    }

    /// Compute the unique CFG targets from the terminator.
    pub fn successors_from_terminator(&self) -> BTreeSet<BasicBlockId> {
        if self
            .terminator
            .as_ref()
            .is_some_and(|instruction| !self.is_terminator(instruction))
        {
            unreachable!("Non-terminator instruction in terminator position");
        }
        self.out_edge_operands().map(|(target, _)| target).collect()
    }

    /// Enumerate all outgoing CFG edges in terminator operand order.
    pub fn out_edges(&self) -> Vec<OutEdge> {
        self.out_edge_operands()
            .map(|(target, args)| OutEdge {
                target,
                args: args.cloned(),
            })
            .collect()
    }

    fn out_edge_operands(&self) -> impl Iterator<Item = (BasicBlockId, Option<&EdgeArgs>)> {
        let edges = match &self.terminator {
            Some(MirInstruction::Branch {
                then_bb,
                else_bb,
                then_edge_args,
                else_edge_args,
                ..
            }) => [
                Some((*then_bb, then_edge_args.as_ref())),
                Some((*else_bb, else_edge_args.as_ref())),
            ],
            Some(MirInstruction::Jump { target, edge_args }) => {
                [Some((*target, edge_args.as_ref())), None]
            }
            Some(MirInstruction::CheckedCallOut {
                normal_landing,
                fault_landing,
                ..
            })
            | Some(MirInstruction::Invoke {
                normal_landing,
                fault_landing,
                ..
            })
            | Some(MirInstruction::PinnedTextResidenceEnter {
                normal_landing,
                trap_landing: fault_landing,
                ..
            }) => [Some((*normal_landing, None)), Some((*fault_landing, None))],
            // Throw's exception flow is separate. Return and fail-stop
            // terminals have no outgoing CFG edge.
            _ => [None, None],
        };
        edges.into_iter().flatten()
    }

    /// Set Return environment metadata (Return-specific)
    ///
    /// Return has no edge-args operand, so we keep this metadata for continuation.
    pub fn set_return_env(&mut self, env: EdgeArgs) {
        if !matches!(self.terminator, Some(MirInstruction::Return { .. })) {
            panic!("set_return_env requires Return terminator");
        }
        self.return_env = Some(env.values);
        self.return_env_layout = Some(env.layout);
    }

    /// Get Return environment metadata
    pub fn return_env(&self) -> Option<EdgeArgs> {
        if matches!(self.terminator, Some(MirInstruction::Return { .. })) {
            match (self.return_env.as_ref(), self.return_env_layout) {
                (Some(values), Some(layout)) => Some(EdgeArgs {
                    layout,
                    values: values.clone(),
                }),
                _ => None,
            }
        } else {
            None
        }
    }


    /// Add a predecessor
    pub fn add_predecessor(&mut self, pred: BasicBlockId) {
        self.predecessors.insert(pred);
    }

    /// Remove a predecessor
    pub fn remove_predecessor(&mut self, pred: BasicBlockId) {
        self.predecessors.remove(&pred);
    }

    /// Get all instructions including terminator
    pub fn all_instructions(&self) -> impl Iterator<Item = &MirInstruction> {
        self.instructions.iter().chain(self.terminator.iter())
    }

    /// Get all values defined in this block
    pub fn defined_values(&self) -> Vec<ValueId> {
        self.all_instructions()
            .filter_map(|inst| inst.dst_value())
            .collect()
    }

    /// Get all values used in this block
    pub fn used_values(&self) -> Vec<ValueId> {
        self.all_instructions()
            .flat_map(|inst| inst.used_values())
            .collect()
    }

    /// Check if this block is empty (no instructions)
    pub fn is_empty(&self) -> bool {
        self.instructions.is_empty() && self.terminator.is_none()
    }

    /// Check if this block has a terminator
    pub fn is_terminated(&self) -> bool {
        self.terminator.is_some()
    }

    /// Get the phi instructions at the beginning of this block
    pub fn phi_instructions(&self) -> impl Iterator<Item = &MirInstruction> {
        self.instructions
            .iter()
            .take_while(|inst| matches!(inst, MirInstruction::Phi { .. }))
    }



    /// Get instruction with span by index.
    pub fn instruction_with_span(&self, idx: usize) -> Option<SpannedInstRef<'_>> {
        self.instructions
            .get(idx)
            .zip(self.instruction_spans.get(idx))
            .map(|(inst, span)| SpannedInstRef { inst, span: *span })
    }


    /// Get terminator together with its span.
    pub fn terminator_spanned(&self) -> Option<SpannedInstRef<'_>> {
        self.terminator.as_ref().map(|inst| SpannedInstRef {
            inst,
            span: self.terminator_span.unwrap_or_else(Span::unknown),
        })
    }

    /// Iterate instructions with their spans.
    pub fn iter_spanned(&self) -> impl Iterator<Item = SpannedInstRef<'_>> {
        self.instructions
            .iter()
            .zip(self.instruction_spans.iter())
            .map(|(inst, span)| SpannedInstRef { inst, span: *span })
    }

    /// Iterate instructions with index and span.
    pub fn iter_spanned_enumerated(&self) -> impl Iterator<Item = (usize, SpannedInstRef<'_>)> {
        self.iter_spanned().enumerate().map(|(idx, sp)| (idx, sp))
    }

    /// Iterate all instructions (including terminator) with spans.
    pub fn all_spanned_instructions(&self) -> impl Iterator<Item = SpannedInstRef<'_>> {
        crate::mir::compile_timing::trace_refresh_block_visit();
        self.iter_spanned()
            .chain(self.terminator_spanned().into_iter())
            .inspect(|_| crate::mir::compile_timing::trace_refresh_instruction_visit())
    }

    /// Iterate all instructions (including terminator) with index and span.
    /// Non-phi + phi + terminator share the same indexing as `all_instructions()`.
    pub fn all_spanned_instructions_enumerated(
        &self,
    ) -> impl Iterator<Item = (usize, SpannedInstRef<'_>)> {
        self.all_spanned_instructions().enumerate()
    }

    /// Insert instruction at the beginning (after phi instructions)
    pub fn insert_instruction_after_phis(&mut self, instruction: MirInstruction) {
        let phi_count = self.phi_instructions().count();
        if crate::config::env::builder_schedule_trace() {
            if let MirInstruction::Copy { dst, src } = &instruction {
                get_global_ring0().log.debug(&format!(
                    "[insert-after-phis] bb={:?} phi_count={} inserting Copy dst=%{} src=%{} total_inst={}",
                    self.id,
                    phi_count,
                    dst.0,
                    src.0,
                    self.instructions.len()
                ));
            }
        }
        self.effects = self.effects | instruction.effects();
        self.instructions.insert(phi_count, instruction);
        self.instruction_spans.insert(phi_count, Span::unknown());
    }

    /// Insert spanned instruction at the beginning (after phi instructions)
    pub fn insert_spanned_after_phis(&mut self, sp: SpannedInstruction) {
        let phi_count = self.phi_instructions().count();
        if crate::config::env::builder_schedule_trace() {
            if let MirInstruction::Copy { dst, src } = &sp.inst {
                get_global_ring0().log.debug(&format!(
                    "[insert-after-phis] bb={:?} phi_count={} inserting Copy dst=%{} src=%{} total_inst={}",
                    self.id, phi_count, dst.0, src.0, self.instructions.len()));
            }
        }
        self.effects = self.effects | sp.inst.effects();
        self.instructions.insert(phi_count, sp.inst);
        self.instruction_spans.insert(phi_count, sp.span);
    }

    /// Replace terminator instruction
    pub fn set_terminator(&mut self, terminator: MirInstruction) {
        if !self.is_terminator(&terminator) {
            panic!("Instruction is not a valid terminator: {:?}", terminator);
        }

        self.effects = self.effects | terminator.effects();
        self.terminator = Some(terminator);
        self.terminator_span = Some(self.fallback_terminator_span());
        self.update_successors_from_terminator();
    }

    /// Replace terminator with explicit span
    pub fn set_terminator_with_span(&mut self, terminator: MirInstruction, span: Span) {
        if !self.is_terminator(&terminator) {
            panic!("Instruction is not a valid terminator: {:?}", terminator);
        }
        self.effects = self.effects | terminator.effects();
        self.terminator = Some(terminator);
        self.terminator_span = Some(span);
        self.update_successors_from_terminator();
    }

    fn fallback_terminator_span(&self) -> Span {
        self.instruction_spans
            .last()
            .copied()
            .unwrap_or_else(Span::unknown)
    }

    /// Drain instructions into spanned form (keeps block empty and aligned).
    pub fn drain_spanned_instructions(&mut self) -> Vec<SpannedInstruction> {
        let insts = std::mem::take(&mut self.instructions);
        let spans = std::mem::take(&mut self.instruction_spans);
        insts
            .into_iter()
            .zip(spans.into_iter())
            .map(|(inst, span)| SpannedInstruction { inst, span })
            .collect()
    }


    /// Seal this block (all predecessors are known)
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Check if this block is sealed
    pub fn is_sealed(&self) -> bool {
        self.sealed
    }

}

impl fmt::Display for BasicBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}:", self.id)?;

        // Show predecessors
        if !self.predecessors.is_empty() {
            let preds: Vec<String> = self.predecessors.iter().map(|p| format!("{}", p)).collect();
            writeln!(f, "  ; preds: {}", preds.join(", "))?;
        }

        // Show instructions
        for instruction in &self.instructions {
            writeln!(f, "  {}", instruction)?;
        }

        // Show terminator
        if let Some(ref terminator) = self.terminator {
            writeln!(f, "  {}", terminator)?;
        }

        // Show effects if not pure
        if !self.effects.is_pure() {
            writeln!(f, "  ; effects: {}", self.effects)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
