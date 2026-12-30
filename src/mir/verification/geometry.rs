//! Analysis borrowed only while this exact immutable function is verified.
//! This is not a proof of domain/ownership validity, nor a cross-epoch cache.
use super::uses;
use crate::mir::function::cfg;
use crate::mir::value_origin::ValueDefMap;
use crate::mir::verification_types::VerificationError;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};

type Definitions = (ValueDefMap, Vec<(ValueId, BasicBlockId, BasicBlockId)>);
pub(super) type ModuleGeometry<'a> = HashMap<*const MirFunction, FunctionVerificationGeometry<'a>>;

#[derive(Debug, Default)]
pub(in crate::mir) struct FunctionVerificationFacts {
    definitions: OnceCell<Definitions>,
    predecessors: OnceCell<HashMap<BasicBlockId, Vec<BasicBlockId>>>,
    actual_predecessors: OnceCell<BTreeMap<BasicBlockId, Vec<BasicBlockId>>>,
    invoke_projections: OnceCell<InvokeProjections>,
    dominators: OnceCell<cfg::DominatorTree>,
    reachable: OnceCell<HashSet<BasicBlockId>>,
    normal_reachable: OnceCell<HashSet<BasicBlockId>>,
    use_errors: OnceCell<uses::FunctionUseErrors>,
    used_values: OnceCell<HashSet<ValueId>>,
}
pub(super) type InvokeProjections = BTreeMap<BasicBlockId, (usize, BasicBlockId, ValueId)>;

pub(in crate::mir) struct FunctionVerificationGeometry<'a> {
    function: &'a MirFunction,
    facts: std::rc::Rc<FunctionVerificationFacts>,
}
impl<'a> std::ops::Deref for FunctionVerificationGeometry<'a> {
    type Target = MirFunction;
    fn deref(&self) -> &MirFunction {
        self.function
    }
}
impl<'a> FunctionVerificationGeometry<'a> {
    pub(in crate::mir) fn new(function: &'a MirFunction) -> Self {
        Self {
            function,
            facts: std::rc::Rc::default(),
        }
    }
    pub(in crate::mir) fn as_function(&self) -> &'a MirFunction {
        self.function
    }
    pub(in crate::mir) fn borrow(
        function: &'a MirFunction,
        facts: &std::rc::Rc<FunctionVerificationFacts>,
    ) -> Self {
        Self {
            function,
            facts: std::rc::Rc::clone(facts),
        }
    }
    pub(in crate::mir) fn normal_reachable(&self) -> &HashSet<BasicBlockId> {
        self.facts.normal_reachable.get_or_init(|| {
            let mut reached = HashSet::new();
            let mut pending = vec![self.entry_block];
            while let Some(block) = pending.pop() {
                if reached.insert(block) {
                    pending.extend(normal_successors(self.function, block));
                }
            }
            reached
        })
    }

    pub(in crate::mir) fn definitions(&self) -> &ValueDefMap {
        &self.definition_image().0
    }
    fn definition_image(&self) -> &Definitions {
        self.facts
            .definitions
            .get_or_init(|| crate::mir::value_origin::indexed_value_definitions(self.function))
    }
    pub(in crate::mir) fn conflicts(&self) -> &[(ValueId, BasicBlockId, BasicBlockId)] {
        &self.definition_image().1
    }
    pub(in crate::mir) fn definition_count(&self, value: ValueId) -> usize {
        usize::from(self.definitions().contains_key(&value))
            + self
                .conflicts()
                .iter()
                .filter(|(old, _, _)| *old == value)
                .count()
    }
    /// Absence is a property of the complete MIR, including unreachable blocks.
    pub(in crate::mir) fn value_is_absent(&self, value: ValueId) -> bool {
        // The definition index includes parameters and all instruction definitions.
        !self.definitions().contains_key(&value)
            && !self.facts.used_values.get_or_init(|| {
                self.blocks.values().flat_map(|block| {
                    block.used_values().into_iter().chain(block.return_env.iter().flatten().copied())
                }).collect()
            }).contains(&value)
    }
    /// Exact instruction identity; callers retain their parameter-collision policy.
    pub(in crate::mir) fn matches_exact_definition(
        &self,
        block: BasicBlockId,
        row: &MirInstruction,
        forbid_parameters: bool,
    ) -> bool {
        row.dst_value().is_some_and(|value| {
            self.instruction_definition_count(value) == 1
                && (!forbid_parameters || !self.params.contains(&value))
                && self
                    .definition(value)
                    .is_some_and(|(actual, _, instruction)| actual == block && instruction == row)
        })
    }
    /// Original instruction-only uniqueness, distinct from parameter collisions.
    pub(in crate::mir) fn instruction_definition_count(&self, value: ValueId) -> usize {
        self.definition_count(value)
            - self
                .function
                .params
                .iter()
                .filter(|old| **old == value)
                .count()
    }
    pub(in crate::mir) fn parameters_have_unique_definitions(&self) -> bool {
        self.conflicts()
            .iter()
            .all(|(value, _, _)| !self.params.contains(value))
    }
    pub(in crate::mir) fn ambiguous(&self, value: ValueId) -> bool {
        self.conflicts().iter().any(|(old, _, _)| *old == value)
    }
    pub(in crate::mir) fn definition(
        &self,
        value: ValueId,
    ) -> Option<(BasicBlockId, usize, &'a MirInstruction)> {
        let &(block, index) = self.definitions().get(&value)?;
        let body = self.function.blocks.get(&block)?;
        let row = body.instructions.get(index).or_else(|| {
            (index == body.instructions.len())
                .then_some(body.terminator.as_ref())
                .flatten()
        })?;
        Some((block, index, row))
    }
    pub(in crate::mir) fn definition_block(&self, value: ValueId) -> Option<BasicBlockId> {
        self.definitions().get(&value).map(|(block, _)| *block)
    }
    pub(in crate::mir) fn predecessors(&self) -> &HashMap<BasicBlockId, Vec<BasicBlockId>> {
        self.facts
            .predecessors
            .get_or_init(|| cfg::compute_predecessors(self.function))
    }
    pub(super) fn invoke_projections(&self) -> &InvokeProjections {
        self.facts.invoke_projections.get_or_init(|| {
            let mut projections = InvokeProjections::new();
            for (&landing, block) in &self.blocks {
                for row in block.all_instructions() {
                    if let Some((invoke, result)) = row.invoke_normal_projection() {
                        let row = projections.entry(invoke).or_insert((0, landing, result));
                        row.0 += 1;
                    }
                }
            }
            projections
        })
    }

    pub(in crate::mir) fn actual_predecessors(&self) -> &BTreeMap<BasicBlockId, Vec<BasicBlockId>> {
        self.facts.actual_predecessors.get_or_init(|| {
            let mut result = BTreeMap::<_, Vec<_>>::new();
            for (source, target) in cfg::terminator_edges(self.function) {
                result.entry(target).or_default().push(source);
            }
            result
        })
    }
    /// Visit the actual edge slots, including repeated targets of one terminator.
    pub(in crate::mir) fn actual_incoming_edges(
        &self,
        target: BasicBlockId,
    ) -> impl Iterator<Item = (BasicBlockId, usize, &'a MirInstruction, crate::mir::basic_block::OutEdge)> + '_ {
        self.actual_predecessors().get(&target).into_iter().flat_map(|sources| {
            sources.chunk_by(|left, right| left == right)
        }).flat_map(move |sources| {
            let source = sources[0];
            let block = &self.function.blocks[&source];
            block.out_edges().into_iter().enumerate().filter_map(move |(slot, edge)| {
                let terminal = block.terminator.as_ref()?;
                (edge.target == target).then_some((source, slot, terminal, edge))
            })
        })
    }
    pub(in crate::mir) fn dominators(&self) -> &cfg::DominatorTree {
        self.facts.dominators.get_or_init(|| {
            cfg::compute_dominators_with_predecessors(self.function, self.predecessors())
        })
    }
    pub(in crate::mir) fn reachable(&self) -> &HashSet<BasicBlockId> {
        self.facts
            .reachable
            .get_or_init(|| cfg::compute_reachable_blocks(self.function))
    }
    pub(in crate::mir) fn definition_errors(&self) -> Vec<VerificationError> {
        self.conflicts()
            .iter()
            .map(
                |&(value, first_block, second_block)| VerificationError::MultipleDefinition {
                    value,
                    first_block,
                    second_block,
                },
            )
            .collect()
    }
    fn use_errors(&self) -> &uses::FunctionUseErrors {
        self.facts.use_errors.get_or_init(|| {
            uses::check(
                self.function,
                self.definitions(),
                self.definition_errors(),
                self.dominators(),
                self.predecessors(),
                self.actual_predecessors(),
            )
        })
    }
    pub(in crate::mir) fn ssa_errors(&self) -> &[VerificationError] {
        &self.use_errors().ssa
    }
    pub(in crate::mir) fn dominance_errors(&self) -> &[VerificationError] {
        &self.use_errors().dominance
    }
    pub(in crate::mir) fn strict_edge_errors(&self) -> &[VerificationError] {
        &self.use_errors().strict_edges
    }
    pub(super) fn merge_errors(&self) -> &[VerificationError] {
        &self.use_errors().merge
    }
}


pub(in crate::mir) fn normal_successors(function: &MirFunction, id: BasicBlockId) -> Vec<BasicBlockId> {
    let Some(block) = function.blocks.get(&id) else { return Vec::new(); };
    match block.terminator.as_ref() {
        Some(MirInstruction::Invoke { normal_landing, .. }
            | MirInstruction::CheckedCallOut { normal_landing, .. }) => vec![*normal_landing],
        _ => block.successors_from_terminator().into_iter().collect(),
    }
}
