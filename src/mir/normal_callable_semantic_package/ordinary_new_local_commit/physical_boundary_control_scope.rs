//! Keep recorded scalar Calls' governing control in the SAME boundary sequence.
//! This is physical correspondence, never additional source or Loop permission.
use super::*;

pub(super) fn governing_predecessors(
    boundary: &PhysicalBoundary,
    graph: &BTreeMap<BasicBlockId, Node>,
) -> BTreeSet<BasicBlockId> {
    let mut reachable = BTreeSet::new();
    let mut pending = vec![boundary.entry];
    while let Some(id) = pending.pop() {
        if reachable.insert(id) {
            if let Some(node) = graph.get(&id) { pending.extend(node.edges.iter().copied()); }
        }
    }
    let mut predecessors = BTreeMap::<_, Vec<_>>::new();
    for (id, node) in graph.iter().filter(|(id, _)| reachable.contains(id)) {
        for target in &node.edges { predecessors.entry(*target).or_default().push(*id); }
    }
    let mut pending: Vec<_> = boundary.nodes.iter().filter_map(|(id, node)| {
        let selected = node.instructions.iter().any(|row|
            matches!(row, MirInstruction::Call(call) if call.dst.is_some_and(|dst| boundary.recorded_dsts.contains(&dst))))
            || matches!(&node.terminal, MirInstruction::Invoke {
                operation: crate::mir::instruction::InvokeOperation::Call {
                    result: crate::mir::instruction::InvokeCallResultKind::I64, .. }, ..
            });
        (selected && reachable.contains(id)).then_some(*id)
    }).collect();
    let mut scope = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if scope.insert(id) {
            if let Some(incoming) = predecessors.get(&id) { pending.extend(incoming.iter().copied()); }
        }
    }
    scope
}

impl FinishedBindings {
    /// Both final source consumers replay the already sealed sequence contract.
    /// Only omissions proved by validate_complete survive; no new DCE permission
    /// can be inferred from the module presented by a later consumer.
    pub(in super::super) fn validate_finished_sequences_v1(&self, function: &MirFunction) -> Result<(), String> {
        if function.entry_block != self.entry { return Err(fault("control-entry")); }
        let scope = self.sequences.keys().copied().collect();
        if self.sealed_incoming.as_ref() != Some(&incoming(function, &scope)) {
            return Err(fault("control-finished-incoming"));
        }
        let mut definitions = BTreeMap::<_, Vec<_>>::new();
        for (block, body) in &function.blocks {
            for row in body.all_instructions() {
                if let Some(dst) = row.dst_value() {
                    if function.params.contains(&dst) { return Err(fault("control-parameter-collision")); }
                    definitions.entry(dst).or_default().push((*block, row));
                }
            }
        }
        let mut omitted = BTreeMap::<_, Vec<_>>::new();
        for (block, row) in &self.validated_sequence_omissions {
            omitted.entry((*block, row.dst_value())).or_default().push(row);
        }
        for (id, (instructions, terminal)) in &self.sequences {
            let actual = function.blocks.get(id).ok_or_else(|| fault("control-sequence-block"))?;
            let expected: Vec<_> = instructions.iter().enumerate()
                .filter(|(index, _)| !self.metadata_omissions.contains(&(*id, *index)))
                .map(|(_, row)| self.instruction(row.clone()))
                .filter(|row| !omitted.get(&(*id, row.dst_value()))
                    .is_some_and(|rows| rows.contains(&row)))
                .collect();
            for row in &expected {
                if let Some(dst) = row.dst_value() {
                    if definitions.get(&dst).map(Vec::as_slice) != Some(&[(*id, row)][..]) {
                        return Err(fault("control-producer-unique"));
                    }
                }
            }
            let terminal = self.instruction(terminal.clone());
            if actual.instructions.len() != expected.len()
                || actual.instructions.iter().zip(&expected)
                    .any(|(found, wanted)| !super::same_finished_instruction(found, wanted))
                || !actual.terminator.as_ref().is_some_and(|found|
                    super::same_finished_instruction(found, &terminal))
            {
                return Err(fault("control-finished-sequence"));
            }
        }
        for (id, index) in &self.metadata_omissions {
            if !matches!(self.sequences.get(id).and_then(|(rows, _)| rows.get(*index)), Some(MirInstruction::KeepAlive { .. })) {
                return Err(fault("control-metadata-omission"));
            }
        }
        let omitted_values: BTreeSet<_> = omitted.keys().filter_map(|(_, dst)| *dst).collect();
        if !omitted_values.is_empty()
            && (function.params.iter().chain(definitions.keys()).any(|value| omitted_values.contains(value))
                || function.blocks.values().any(|block| {
                    block.all_instructions().flat_map(|row| row.used_values())
                        .chain(block.return_env.iter().flatten().copied())
                        .any(|value| omitted_values.contains(&value))
                }))
        {
            return Err(fault("control-omitted-producer-used"));
        }
        Ok(())
    }
}
