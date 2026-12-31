//! Exact join observations for source consumers.

use super::{
    BindingRefV1, SourceExprSiteV1, SourceStmtSiteV1, SourceValueEdgeV1,
    SourceValueJoinKindV1, SourceValueOriginV1, SourceValueRefV1, VerifiedSourceValueFlowV1,
};

impl VerifiedSourceValueFlowV1 {
    /// Original Loop join and its complete predecessor census. Readonly
    /// normalization may redirect reads while retaining this original node.
    /// This passive query never picks an incoming or grants a value class.
    pub(crate) fn loop_join(
        &self,
        statement: &SourceStmtSiteV1,
        binding: BindingRefV1,
        kind: SourceValueJoinKindV1,
    ) -> Option<(SourceValueRefV1, &[(SourceValueEdgeV1, SourceValueRefV1)])> {
        if !self.complete
            || binding.owner() != self.owner
            || !matches!(
                kind,
                SourceValueJoinKindV1::LoopHeader | SourceValueJoinKindV1::LoopAfter
            )
        {
            return None;
        }
        let site = SourceExprSiteV1::from_node(statement.node().clone());
        let mut matching =
            self.nodes
                .iter()
                .enumerate()
                .filter_map(|(slot, origin)| match origin {
                    SourceValueOriginV1::Join {
                        binding: original,
                        site: original_site,
                        kind: original_kind,
                        incoming,
                    } if *original == binding
                        && original_site == &site
                        && *original_kind == kind =>
                    {
                        Some((
                            SourceValueRefV1 {
                                owner: self.owner,
                                slot,
                            },
                            incoming.as_ref(),
                        ))
                    }
                    _ => None,
                });
        let result = matching.next()?;
        matching.next().is_none().then_some(result)
    }

    /// Every local the loop body can rebind, including on paths that never
    /// return to the loop. A syntax fact: it holds on an incomplete graph.
    pub(crate) fn loop_body_writes(
        &self,
        statement: &SourceStmtSiteV1,
    ) -> Option<&std::collections::BTreeSet<BindingRefV1>> {
        self.loops.get(&SourceExprSiteV1::from_node(statement.node().clone()))
            .map(|facts| &facts.body_writes)
    }

    /// The locals this loop carries: its Header (entry, backedge, continue)
    /// or its After (condition false, break) is not the entry value. A rebind
    /// that only reaches a return is in neither.
    pub(crate) fn loop_carried(
        &self,
        statement: &SourceStmtSiteV1,
    ) -> Option<&std::collections::BTreeSet<BindingRefV1>> {
        if !self.complete {
            return None;
        }
        self.loops.get(&SourceExprSiteV1::from_node(statement.node().clone()))
            .map(|facts| &facts.carried)
    }

    /// Corroborate the same original ordered predecessors at an already
    /// issued branch value. The producer still belongs to each consumer.
    pub(crate) fn branch_join_inputs_at(
        &self,
        value: SourceValueRefV1,
        binding: BindingRefV1,
        statement: &SourceStmtSiteV1,
    ) -> Option<&[(SourceValueEdgeV1, SourceValueRefV1)]> {
        if !self.complete || binding.owner() != self.owner {
            return None;
        }
        let SourceValueOriginV1::Join {
            binding: original, site, kind: SourceValueJoinKindV1::BranchNormal, incoming,
        } = self.origin(value)? else {
            return None;
        };
        let expected = [&SourceValueEdgeV1::ThenNormal, &SourceValueEdgeV1::ElseNormal];
        (*original == binding && site.node() == statement.node()
            && incoming.iter().map(|(edge, _)| edge).eq(expected))
            .then_some(incoming.as_ref())
    }

    /// Exact original normal-branch join for one source statement and local.
    /// This is passive reaching-definition evidence; consumers still prove
    /// the producer and value class for both ordered arms.
    pub(crate) fn branch_join(
        &self,
        statement: &SourceStmtSiteV1,
        binding: BindingRefV1,
    ) -> Option<(SourceValueRefV1, &[(SourceValueEdgeV1, SourceValueRefV1)])> {
        if !self.complete || binding.owner() != self.owner {
            return None;
        }
        let site = SourceExprSiteV1::from_node(statement.node().clone());
        let mut matching =
            self.nodes
                .iter()
                .enumerate()
                .filter_map(|(slot, origin)| match origin {
                    SourceValueOriginV1::Join {
                        binding: original,
                        site: original_site,
                        kind: SourceValueJoinKindV1::BranchNormal,
                        incoming,
                    } if *original == binding && original_site == &site => Some((
                        SourceValueRefV1 {
                            owner: self.owner,
                            slot,
                        },
                        incoming.as_ref(),
                    )),
                    _ => None,
                });
        let result = matching.next()?;
        matching.next().is_none().then_some(result)
    }
}
