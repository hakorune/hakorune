//! Dead Code Elimination (pure instruction DCE)
//!
//! Extracted from the monolithic optimizer to enable modular pass composition.

#[path = "dce/control_anchor.rs"]
pub(in crate::mir::passes) mod control_anchor;
#[path = "dce/elimination.rs"]
mod elimination;
#[path = "dce/local_fields.rs"]
pub(crate) mod local_fields;
#[path = "dce/memory.rs"]
pub(crate) mod memory;
#[cfg(test)]
#[path = "dce/tests/mod.rs"]
mod tests;

use crate::mir::{BasicBlockId, MirFunction, MirModule, ValueId};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Draft-validated source-consumed producer roots. DCE retains their liveness;
/// semantic simplification also preserves their operand dependency identities.
/// These physical constraints never issue source or backend permission.
pub(in crate::mir) type RequiredLivenessRoots = BTreeMap<String, BTreeSet<ValueId>>;

#[derive(Clone, Default)]
pub(super) struct LiveValueSet {
    bits: Vec<bool>,
    values: Vec<ValueId>,
}

#[derive(Default)]
struct UsesByDst {
    entries: Vec<Option<Vec<ValueId>>>,
}

impl UsesByDst {
    fn insert(&mut self, dst: ValueId, uses: Vec<ValueId>) {
        let index = dst.to_usize();
        if index >= self.entries.len() {
            self.entries.resize(index + 1, None);
        }
        self.entries[index] = Some(uses);
    }

    fn get(&self, value: ValueId) -> Option<&[ValueId]> {
        self.entries
            .get(value.to_usize())
            .and_then(|entry| entry.as_deref())
    }
}

impl LiveValueSet {
    fn insert(&mut self, value: ValueId) -> bool {
        let index = value.to_usize();
        if index >= self.bits.len() {
            self.bits.resize(index + 1, false);
        }
        if self.bits[index] {
            return false;
        }
        self.bits[index] = true;
        self.values.push(value);
        true
    }

    fn contains(&self, value: &ValueId) -> bool {
        self.bits.get(value.to_usize()).copied().unwrap_or(false)
    }

    fn extend(&mut self, values: impl IntoIterator<Item = ValueId>) {
        for value in values {
            self.insert(value);
        }
    }

    fn iter(&self) -> impl Iterator<Item = &ValueId> {
        self.values.iter()
    }
}

/// Eliminate dead code (unused results of pure instructions) across the module
/// and prune unreachable blocks as structural CFG cleanup.
///
/// This pass also removes pure no-dst calls plus dead field reads and writes on
/// definitely non-escaping local boxes when they are otherwise unused.
///
/// Returns the number of eliminated instructions.
pub(in crate::mir) fn eliminate_dead_code_with_required_roots(
    module: &mut MirModule,
    roots: &RequiredLivenessRoots,
) -> usize {
    let mut eliminated_total = 0;
    for (symbol, function) in &mut module.functions {
        let required = roots.get(symbol);
        eliminated_total += elimination::eliminate_dead_code_with_required_roots(
            function,
            required
                .into_iter()
                .flat_map(|values| values.iter().copied()),
        );
    }
    eliminated_total
}

/// Eliminate dead code in a single function.
pub(crate) fn eliminate_dead_code_in_function(function: &mut MirFunction) -> usize {
    elimination::eliminate_dead_code_in_function(function)
}

fn propagate_used_values(
    function: &MirFunction,
    reachable_blocks: &HashSet<BasicBlockId>,
    used_values: &mut LiveValueSet,
) {
    let mut uses_by_dst = UsesByDst::default();
    for (dst, uses) in reachable_definition_uses(function, reachable_blocks) {
        uses_by_dst.insert(dst, uses);
    }
    propagate_definition_uses(
        used_values.iter().copied().collect(),
        |value| uses_by_dst.get(value),
        |value| used_values.insert(value),
    );
}

pub(super) fn reachable_definition_uses<'a>(
    function: &'a MirFunction,
    reachable_blocks: &'a HashSet<BasicBlockId>,
) -> impl Iterator<Item = (ValueId, Vec<ValueId>)> + 'a {
    function
        .blocks
        .iter()
        .filter(|(id, _)| reachable_blocks.contains(id))
        .flat_map(|(_, block)| &block.instructions)
        .filter_map(|instruction| {
            let dst = instruction.dst_value()?;
            Some((dst, instruction.used_values()))
        })
}

pub(super) fn propagate_definition_uses<'a>(
    mut worklist: Vec<ValueId>,
    definition_uses: impl Fn(ValueId) -> Option<&'a [ValueId]>,
    mut mark_live: impl FnMut(ValueId) -> bool,
) {
    while let Some(value) = worklist.pop() {
        let operands = definition_uses(value).unwrap_or_default();
        for &operand in operands {
            if mark_live(operand) {
                worklist.push(operand);
            }
        }
    }
}

fn is_removable_no_dst_pure_instruction(inst: &crate::mir::MirInstruction) -> bool {
    matches!(inst, crate::mir::MirInstruction::Safepoint)
}
