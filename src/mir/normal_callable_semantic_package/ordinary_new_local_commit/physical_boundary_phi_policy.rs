//! PHIs in recorded lifecycle blocks need a genuine join or one exact
//! canonical Loop role. A raw one-predecessor block is never permission.
use super::*;

// Existing source prefix loan, with an exact predecessor only for a call's
// checked Normal landing. LoopCond after joins keep their original topology.
pub(super) type SourcePhiRoles =
    BTreeMap<BasicBlockId, (Box<[MirInstruction]>, Option<BasicBlockId>)>;

/// Incoming edge count per target over every draft edge: absent is zero,
/// `Some` is the one edge's source block, `None` is two or more. Two edges
/// from one block count twice; unreached and unrecorded sources count.
pub(super) type IncomingEdgeSources = BTreeMap<BasicBlockId, Option<BasicBlockId>>;

pub(super) fn incoming_edge_sources(
    edges: &[(BasicBlockId, BasicBlockId, Option<EdgeArgs>)],
) -> IncomingEdgeSources {
    let mut sources = IncomingEdgeSources::new();
    for (source, target, _) in edges {
        sources
            .entry(*target)
            .and_modify(|sole| *sole = None)
            .or_insert(Some(*source));
    }
    sources
}

pub(super) fn validate_recorded_phi(
    incoming_edge_sources: &IncomingEdgeSources,
    id: BasicBlockId,
    block: &crate::mir::BasicBlock,
    source_phi_roles: &SourcePhiRoles,
) -> Result<(), String> {
    let mut saw_non_phi = false;
    let mut phis = Vec::new();
    for instruction in &block.instructions {
        match instruction {
            MirInstruction::Phi { .. } if !saw_non_phi => phis.push(instruction),
            MirInstruction::Phi { .. } => return Err(fault("phi-in-recorded-block")),
            _ => saw_non_phi = true,
        }
    }
    let incoming = incoming_edge_sources.get(&id).copied();
    if let Some((_, Some(expected))) = source_phi_roles.get(&id) {
        if incoming != Some(Some(*expected)) {
            return Err(fault("phi-in-recorded-block"));
        }
    }
    // `Some(None)` is a genuine join; only zero or one edge needs a role.
    if !phis.is_empty() && incoming != Some(None) {
        let Some(Some(predecessor)) = incoming.filter(|_| source_phi_roles.contains_key(&id))
        else {
            return Err(fault("phi-in-recorded-block"));
        };
        if phis.iter().any(|instruction| {
            !matches!(instruction,
            MirInstruction::Phi { inputs, .. } if inputs.len() == 1 && inputs[0].0 == predecessor)
        }) {
            return Err(fault("phi-in-recorded-block"));
        }
    }
    if let Some((expected, _)) = source_phi_roles.get(&id) {
        if phis.len() != expected.len()
            || phis
                .iter()
                .zip(expected.iter())
                .any(|(actual, sealed)| *actual != sealed)
        {
            return Err(fault("loop-after-phi-prefix-drift"));
        }
    }
    Ok(())
}

impl PhysicalBoundary {
    pub(in super::super) fn capture_with_source_loop_roles_v2(
        function: &MirFunction, bindings: &Bindings, copies: &[(ValueId, ValueId)], borrowed_copies: &Bindings,
        phi_roles: &SourcePhiRoles,
        roles: &[std::rc::Rc<crate::mir::builder::VerifiedLoopCondAfterPhysicalRoleV1>],
        read_cones: &Bindings,
    ) -> Result<Self, String> {
        Self::capture_with_phi_policy_and_source_loops(function, bindings, copies, borrowed_copies, phi_roles, roles, read_cones)
    }
}
pub(super) fn source_loop_feedback_v2(
    geometry: &crate::mir::verification::geometry::FunctionVerificationGeometry<'_>,
    roles: &[std::rc::Rc<crate::mir::builder::VerifiedLoopCondAfterPhysicalRoleV1>],
) -> Result<BTreeSet<(BasicBlockId, BasicBlockId)>, String> {
    let mut feedback = BTreeSet::new();
    if roles.is_empty() {
        return Ok(feedback);
    }
    // Dominators use cached successors. Reject any disagreement with the
    // terminators before using that graph to certify a feedback edge.
    if geometry.blocks.values().any(|block| block.successors != block.successors_from_terminator()) {
        return Err(fault("source-loop-feedback-cfg"));
    }
    let dominators = geometry.dominators();
    for role in roles {
        let proof = role.source_proof_v2();
        let header = proof.header();
        if role.owner() != proof.product().source.source.owner() || role.site() != proof.product().source.source.site()
            || !dominators.is_reachable(header) {
            return Err(fault("source-loop-feedback-role"));
        }
        for (from, to) in proof.source_feedback_edges_v2()? {
            if to != header || !is_dominating_feedback_jump_v2(geometry, header, from)
                || !feedback.insert((from, to)) {
                return Err(fault("source-loop-feedback-edge"));
            }
        }
    }
    Ok(feedback)
}
pub(super) fn is_dominating_feedback_jump_v2(
    geometry: &crate::mir::verification::geometry::FunctionVerificationGeometry<'_>,
    header: BasicBlockId,
    from: BasicBlockId,
) -> bool {
    let expected = MirInstruction::Jump { target: header, edge_args: None };
    let dominators = geometry.dominators();
    dominators.is_reachable(from) && dominators.dominates(header, from)
        && geometry.blocks.get(&from).and_then(|block| block.terminator.as_ref()) == Some(&expected)
}
pub(super) fn is_source_loop_auxiliary_const_v2(
    roles: &[std::rc::Rc<crate::mir::builder::VerifiedLoopCondAfterPhysicalRoleV1>], function: &MirFunction,
    id: BasicBlockId, row: &MirInstruction,
) -> bool {
    let MirInstruction::Const { dst, value: crate::mir::ConstValue::Void } = row else { return false };
    !function.params.contains(dst) && function.blocks.values().all(|block|
        block.all_instructions().all(|row| !row.used_values().contains(dst))
            && block.return_env.as_ref().is_none_or(|values| !values.contains(dst)))
        && roles.iter().map(|role| role.source_proof_v2())
            .any(|proof| proof.result_binding().is_some_and(|(block, result)| *block == id && result == row))
}
