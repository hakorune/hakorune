//! One original physical SSA dependency walk for Call arguments and controls.
//! No result class, source permission or replacement value is learned here.
use super::*;

pub(in super::super) fn original_value_dependencies_v1(
    originals: &Bindings, params: &[ValueId], values: &[ValueId],
) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
    let mut definitions = BTreeMap::<_, Vec<_>>::new();
    for original in originals {
        if let Some(dst) = original.1.dst_value() { definitions.entry(dst).or_default().push(original); }
    }
    let mut pending = values.to_vec();
    let mut seen = BTreeSet::new();
    let mut dependencies = Vec::new();
    while let Some(value) = pending.pop() {
        if !seen.insert(value) { continue; }
        let rows = definitions.get(&value).map(Vec::as_slice).unwrap_or_default();
        if params.contains(&value) {
            if !rows.is_empty() { return Err(fault("dependency-parameter-collision")); }
            continue;
        }
        let [original] = rows else { return Err(fault("dependency-producer-unique")) };
        pending.extend(original.1.used_values());
        dependencies.push((*original).clone());
        if let MirInstruction::InvokeNormalResult { invoke_block, .. } = &original.1 {
            let mut invokes = originals.iter().filter(|(block, row)| block == invoke_block
                && matches!(row, MirInstruction::Invoke { normal_landing, .. } if *normal_landing == original.0));
            let invoke = invokes.next().ok_or_else(|| fault("dependency-normal-origin"))?;
            if invokes.next().is_some() { return Err(fault("dependency-normal-duplicate")); }
            pending.extend(invoke.1.used_values());
            if !dependencies.contains(invoke) { dependencies.push(invoke.clone()); }
        }
    }
    Ok(dependencies)
}

/// One function, its captured boundary and that exact projection, so several
/// consumers share one walk. The fields stay private: a borrower cannot pass
/// another function, and the shared borrow ends before finishing takes `&mut`.
pub(in super::super) struct ProjectedBoundaryV1<'a> {
    function: &'a MirFunction,
    boundary: &'a PhysicalBoundary,
    projection: FinishedBindings,
}

impl PhysicalBoundary {
    pub(in super::super) fn projected<'a>(
        &'a self,
        function: &'a MirFunction,
    ) -> Result<ProjectedBoundaryV1<'a>, String> {
        Ok(ProjectedBoundaryV1 {
            function,
            boundary: self,
            projection: self.project(function)?,
        })
    }
}

impl ProjectedBoundaryV1<'_> {
    pub(in super::super) fn relation_binding(
        &self,
        original: &(BasicBlockId, MirInstruction),
    ) -> Result<Option<(BasicBlockId, MirInstruction)>, String> {
        self.projection.relation_binding(self.function, original)
    }

    pub(in super::super) fn captured_effect_binding(
        &self,
        original: &(BasicBlockId, MirInstruction),
    ) -> Result<(BasicBlockId, MirInstruction), String> {
        self.projection
            .captured_effect_binding(self.function, original)
    }

    pub(in super::super) fn permits_dead_source_elision_v1(
        &self,
        original: &(BasicBlockId, MirInstruction),
    ) -> bool {
        self.boundary.permits_dead_source_elision_v1(original)
    }

    /// Lend exactly the producers whose identities the control sequence consumes
    /// to the existing finishing preservation owner, before optimization.
    pub(in super::super) fn control_producer_bindings_v1(&self)
        -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let projection = &self.projection;
        let used: BTreeSet<_> = projection.captured.iter().flat_map(|(_, row)| row.used_values()).collect();
        let mut values = Vec::new();
        for (rows, terminal) in projection.sequences.values() {
            for row in rows.iter().chain(std::iter::once(terminal)) {
                match row {
                    MirInstruction::Branch { condition, .. } => values.push(*condition),
                    MirInstruction::Phi { dst, inputs, .. } if used.contains(dst) => {
                        values.push(*dst);
                        values.extend(inputs.iter().map(|(_, value)| *value));
                    }
                    MirInstruction::Invoke { operation: operation @ crate::mir::instruction::InvokeOperation::Birth(_), .. } =>
                        values.extend(operation.used_values()),
                    MirInstruction::Call(call) => values.extend(call.args.iter().copied()),
                    MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::Call { call, .. }, .. } =>
                        values.extend(call.args.iter().copied()),
                    _ => (),
                }
            }
        }
        original_value_dependencies_v1(&projection.captured, &self.function.params, &values)
    }
}
