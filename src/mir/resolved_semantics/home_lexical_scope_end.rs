//! The source walk records its live responsibilities at the original brace.
use super::super::HomePrefixUnavailableV1;
use super::*;
use crate::mir::compiler::located::SourceBodySiteV1;
use crate::mir::resolved_semantics::{ScopeId, ScopeOriginV1, SourceNodeSiteV1};

/// A tail If closes its enclosing arm. On the written edge an existing
/// residence replacement can consume the old Text, while the other edge
/// closes that same residence as part of the arm's normal exit.
#[derive(Debug, Clone)]
pub(in crate::mir::resolved_semantics::home_new_prefix) struct TailTextRetirementV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) prior: TextResidenceAcquisitionV1,
    pub(in crate::mir::resolved_semantics::home_new_prefix) assignment: SourceStmtSiteV1,
    pub(in crate::mir::resolved_semantics::home_new_prefix) target: BindingRefV1,
    scope: ScopeId,
}

pub(crate) type LexicalBodyEndsV1 =
    BTreeMap<SourceNodeSiteV1, Result<std::rc::Rc<LexicalBodyEndV1>, HomePrefixUnavailableV1>>;

pub(crate) type BranchTextEndsV1 =
    BTreeMap<SourceNodeSiteV1, std::rc::Rc<[BranchTextEndV1]>>;

impl super::super::RootHomeFlow {
    pub(crate) fn branch_text_ends_at_v1(&self, site: &SourceNodeSiteV1) -> &[BranchTextEndV1] {
        self.branch_text_ends.get(site).map_or(&[], |rows| rows.as_ref())
    }

    pub(crate) fn branch_text_ends_v1(&self) -> impl Iterator<Item = &BranchTextEndV1> {
        self.branch_text_ends.values().flat_map(|rows| rows.iter()).chain(
            self.lexical_ends.values().filter_map(|row| row.as_ref().ok())
                .flat_map(|end| end.text_ends_v1()),
        )
    }

    pub(crate) fn lexical_body_ends(&self) -> &LexicalBodyEndsV1 {
        &self.lexical_ends
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LexicalBodyEndV1 {
    scope: ScopeId,
    homes: Box<[LiveHomeV1]>,
    normal: Box<[usize]>,
    text: Box<[BranchTextEndV1]>,
    normal_text: Box<[BindingRefV1]>,
}

impl LexicalBodyEndV1 {
    pub(crate) fn scope(&self) -> ScopeId {
        self.scope
    }

    pub(crate) fn normal_homes(&self) -> impl Iterator<Item = &LiveHomeV1> {
        self.normal.iter().map(|&index| &self.homes[index])
    }

    pub(crate) fn text_ends_v1(&self) -> &[BranchTextEndV1] {
        &self.text
    }

    pub(crate) fn normal_text_v1(&self) -> &[BindingRefV1] {
        &self.normal_text
    }

    pub(crate) fn homes(&self) -> &[LiveHomeV1] {
        &self.homes
    }
}

impl<'source> PrefixLocalFlow<'source> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn tail_text_retirement_v1(
        &self,
        scope: ScopeId,
        body: &crate::mir::compiler::located::LocatedBodyV1<'source>,
        homes: &HomesV1,
    ) -> Option<TailTextRetirementV1> {
        use crate::mir::resolved_semantics::{ResolvedAssignmentTargetV1, ResolvedLexicalRefV1};
        use crate::mir::resolved_value_profile::expression_plan::assignment_expression_source_plan_v1;

        if self.source_loop.is_some() {
            return None;
        }
        let function = self.input.function();
        let LiveHomeV1::Text(prior) = homes.last()? else { return None };
        let declarations = function.scope(scope)?.declarations();
        let old = prior.binding();
        if !declarations.contains(&old)
            || homes.iter().filter(|home| declarations.contains(&home.binding())).count() != 1
            || homes.text_ends_v1().iter().any(|end| declarations.contains(&end.source.binding()))
            || self.locals.iter().any(|(binding, local)| *binding != old
                && matches!(local, StoredLocal::Text { root, .. } if *root == old))
        {
            return None;
        }

        let shape = self.input.body_shape()?;
        let source_ledger = self.input.forest().callable_source_ledger(self.input.owner()).ok()?;
        let assignment_at = |index| {
            let statement = self.input.source().body_stmt(body, index).ok()?;
            let mut rows = shape.assignment_sources().iter()
                .filter(|row| row.statement_site() == statement.site());
            let row = rows.next()?;
            let ResolvedAssignmentTargetV1::BindingRebind(target) =
                function.assignment_target(row.target_site())? else { return None };
            (rows.next().is_none()).then_some((*target, row))
        };

        let (target, assignment) = assignment_at(0)?;
        if declarations.contains(&target)
            || !matches!(self.rebind_destination_v1(target, homes), Some(super::super::BindingRebindDestinationV1::TextStatic(_)))
        {
            return None;
        }
        let original = assignment_expression_source_plan_v1(&source_ledger, shape, assignment).ok()?;
        if !original.nodes().iter().any(|node|
            function.variable_ref(node.site()) == Some(ResolvedLexicalRefV1::Local(old)))
        {
            return None;
        }
        // Only frame-free integer rebinds may precede the brace after settlement.
        // A later read, Invoke, or unrelated Home write needs another proof.
        for index in 1..body.statements().len() {
            let (binding, assignment) = assignment_at(index)?;
            if !matches!(self.rebind_destination_v1(binding, homes), Some(super::super::BindingRebindDestinationV1::Integer)) {
                return None;
            }
            let source = assignment_expression_source_plan_v1(&source_ledger, shape, assignment).ok()?;
            let [head, lhs, rhs] = source.nodes() else { return None };
            let binary = head.binary()?;
            if binary.operator() != crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                || function.variable_ref(lhs.site()) != Some(ResolvedLexicalRefV1::Local(binding))
                || !matches!(function.expression_source().literal(rhs.site()), Some(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Integer(_)))
            {
                return None;
            }
        }
        Some(TailTextRetirementV1 { prior: prior.clone(), assignment: assignment.statement_site().clone(), target, scope })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn close_tail_text_other_arm_v1(
        &mut self,
        statement: &SourceStmtSiteV1,
        retirement: &TailTextRetirementV1,
        homes: &mut HomesV1,
    ) -> bool {
        use crate::mir::resolved_semantics::{SourcePathSegmentV1, SourcePathV1};
        let old = retirement.prior.binding();
        if homes.last() != Some(&LiveHomeV1::Text(retirement.prior.clone())) {
            return false;
        }
        let site = SourcePathV1::from_node(statement.node()).child(SourcePathSegmentV1::IfElseBody).node();
        let text = homes.text_ends_v1();
        if self.has_conditional_text_end_v1(&[retirement.scope], true, &text) {
            return false;
        }
        let plan = LexicalBodyEndV1 {
            scope: retirement.scope,
            homes: homes.fault_order(),
            normal: vec![0].into_boxed_slice(),
            text: text.into_boxed_slice(),
            normal_text: Box::new([]),
        };
        let mut ends = self.lexical_ends.borrow_mut();
        let std::collections::btree_map::Entry::Vacant(exit) = ends.entry(site) else {
            return false;
        };
        exit.insert(Ok(std::rc::Rc::new(plan)));
        homes.release(old);
        self.locals.remove(&old);
        true
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn finish_lexical_body_v1(
        &mut self,
        body: &SourceBodySiteV1,
        scope: ScopeId,
        homes: &mut HomesV1,
        unavailable: &mut Option<HomePrefixUnavailableV1>,
    ) -> Option<std::rc::Rc<LexicalBodyEndV1>> {
        let Some(record) = self.input.function().scope(scope) else {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
            return None;
        };
        if !matches!(record.origin(), ScopeOriginV1::Source(root) if *root == body.root()) {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
            return None;
        }
        let declarations = record.declarations();
        let full = homes.fault_order();
        let normal: Box<[_]> = full
            .iter()
            .enumerate()
            .filter(|(_, home)| declarations.contains(&home.binding()))
            .map(|(index, _)| index)
            .collect();
        let text = homes.text_ends_v1();
        let normal_text: Box<_> = text.iter().map(|end| end.source.binding())
            .filter(|binding| declarations.contains(binding)).collect();
        if self.has_conditional_text_end_v1(&[scope], !normal.is_empty() || !normal_text.is_empty(), &text) {
            unavailable.get_or_insert(HomePrefixUnavailableV1::LexicalCarrierEndUnproved);
        }
        let end = match unavailable {
            Some(issue) => Err(issue.clone()),
            None => Ok(std::rc::Rc::new(LexicalBodyEndV1 {
                scope,
                homes: full,
                normal,
                text: text.into_boxed_slice(),
                normal_text,
            })),
        };
        let normal = end.as_ref().ok().cloned();
        if self
            .lexical_ends
            .borrow_mut()
            .insert(body.root(), end)
            .is_some()
        {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        }
        homes.release_all(declarations);
        for binding in declarations {
            self.locals.remove(binding);
        }
        normal
    }

    /// A conditional Text owner without a Home needs a separate source
    /// producer proof. It matters if its scope closes or a new End can Fault.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_conditional_text_end_v1(
        &self,
        scopes: &[ScopeId],
        cleanup_can_fault: bool,
        selected: &[BranchTextEndV1],
    ) -> bool {
        self.locals.iter().any(|(binding, stored)| {
            let unproved = match stored {
                StoredLocal::LoopText { .. } => true,
                StoredLocal::TextBranch { source } => !selected.iter().any(|end| end.source == *source),
                _ => false,
            };
            unproved && (cleanup_can_fault
                || self
                    .input
                    .function()
                    .binding(*binding)
                    .is_some_and(|record| scopes.contains(&record.owner_scope())))
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_branch_text_ends_v1(
        &self, statement: &SourceStmtSiteV1, homes: &HomesV1,
    ) {
        let Some(ends) = self.record_branch_text_ends_v1(statement.node().clone(), homes) else {
            return;
        };
        let mut points = self.branch_text_ends.borrow_mut();
        let function = self.input.function();
        for (site, _) in function.method_calls() {
            if function.source_site_inventory().containing_statement(site) == Some(statement) {
                points.insert(site.node().clone(), ends.clone());
            }
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn record_branch_text_ends_v1(
        &self, site: SourceNodeSiteV1, homes: &HomesV1,
    ) -> Option<std::rc::Rc<[BranchTextEndV1]>> {
        let ends = homes.text_ends_v1();
        if ends.is_empty() {
            return None;
        }
        let ends: std::rc::Rc<[_]> = ends.into();
        self.branch_text_ends.borrow_mut().insert(site, ends.clone());
        Some(ends)
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn branch_text_ends_v1(&self) -> BranchTextEndsV1 {
        self.branch_text_ends.borrow().clone()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_preceding_branch_text_end_v1(
        &self,
        statement: &SourceStmtSiteV1,
    ) -> bool {
        use crate::mir::resolved_semantics::SourcePathSegmentV1::{IfElseBody, IfThenBody};

        let Some((_, current_parent)) = statement.node().segments().split_last() else {
            return false;
        };
        self.lexical_ends.borrow().iter().any(|(site, end)| {
            let Some((IfThenBody | IfElseBody, branch)) = site.segments().split_last() else {
                return false;
            };
            let Some((_, parent)) = branch.split_last() else {
                return false;
            };
            parent == current_parent
                && SourceNodeSiteV1::from_segments(branch.to_vec()).precedes_in_sequence(statement.node())
                && end.as_ref().is_ok_and(|end| {
                    end.normal_homes().any(|home| matches!(home, LiveHomeV1::Text(_)))
                        || !end.normal_text_v1().is_empty()
                })
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn lexical_ends(
        &self,
    ) -> LexicalBodyEndsV1 {
        self.lexical_ends.borrow().clone()
    }
}
