//! Active MIR ValueId inventory for lifecycle contracts.
//!
//! This is intentionally not a remapper.  It records the ValueIds present in
//! an instruction, including its destination, so lifecycle checks can compare
//! typed rows with the completed function.  Call target operands come from
//! `Callee`'s canonical projection; no JoinIR map or target inference belongs
//! here.

use crate::mir::{BasicBlock, MirInstruction, ValueId};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MirValueIdInventory;

impl MirValueIdInventory {
    pub(crate) const fn new() -> Self {
        Self
    }

    pub(crate) fn collect_values_in_block(&self, block: &BasicBlock) -> Vec<ValueId> {
        let mut values = Vec::new();
        for instruction in &block.instructions {
            values.extend(self.collect_values_in_instruction(instruction));
        }
        if let Some(terminator) = block.terminator.as_ref() {
            values.extend(self.collect_values_in_instruction(terminator));
        }
        values
    }

    pub(crate) fn collect_values_in_instruction(
        &self,
        instruction: &MirInstruction,
    ) -> Vec<ValueId> {
        let mut values = Vec::new();
        if let Some(dst) = instruction.dst_value() {
            values.push(dst);
        }
        values.extend(instruction.used_values());
        values
    }
}

#[cfg(test)]
mod tests {
    use super::MirValueIdInventory;
    use crate::mir::{Callee, EffectMask, MirInstruction, ValueId};
}
