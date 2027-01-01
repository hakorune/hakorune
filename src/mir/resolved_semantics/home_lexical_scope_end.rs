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

impl super::super::RootHomeFlow {
    pub(crate) fn lexical_body_ends(&self) -> &LexicalBodyEndsV1 {
        &self.lexical_ends
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LexicalBodyEndV1 {
    scope: ScopeId,
    homes: Box<[LiveHomeV1]>,
    normal: Box<[usize]>,
}

impl LexicalBodyEndV1 {
    pub(crate) fn scope(&self) -> ScopeId {
        self.scope
    }

    pub(crate) fn normal_homes(&self) -> impl Iterator<Item = &LiveHomeV1> {
        self.normal.iter().map(|&index| &self.homes[index])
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
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;

        if self.source_loop.is_some() {
            return None;
        }
        let function = self.input.core();
        let LiveHomeV1::Text(prior) = homes.iter().rev()
            .find(|home| !matches!(home, LiveHomeV1::TextBranch(_)))? else { return None };
        let declarations = function.scope(scope)?.declarations();
        let old = prior.binding();
        if !declarations.contains(&old)
            || homes.iter().filter(|home| declarations.contains(&home.binding())).count() != 1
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
            || !matches!(self.rebind_destination_v1(target, homes), Some((destination, Class::String)) if destination.is_local_without_home())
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
            if !matches!(self.rebind_destination_v1(binding, homes), Some((destination, Class::I64)) if destination.is_local_without_home()) {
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
        let full = homes.fault_order();
        let last_ordinary = full.iter().enumerate().find(|(_, home)| !matches!(home, LiveHomeV1::TextBranch(_)));
        let Some((index, LiveHomeV1::Text(prior))) = last_ordinary else { return false };
        if prior != &retirement.prior || self.has_conditional_text_end_v1(&[retirement.scope], true, homes) {
            return false;
        }
        let site = SourcePathV1::from_node(statement.node()).child(SourcePathSegmentV1::IfElseBody).node();
        let plan = LexicalBodyEndV1 {
            scope: retirement.scope,
            homes: full,
            normal: Box::new([index]),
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
        let Some(record) = self.input.core().scope(scope) else {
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
        if self.has_conditional_text_end_v1(&[scope], !normal.is_empty(), homes) {
            unavailable.get_or_insert(HomePrefixUnavailableV1::LexicalCarrierEndUnproved);
        }
        let end = match unavailable {
            Some(issue) => Err(issue.clone()),
            None => Ok(std::rc::Rc::new(LexicalBodyEndV1 {
                scope,
                homes: full,
                normal,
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
            self.dynamic_declaration_prefixes.remove(binding);
        }
        normal
    }

    /// A conditional Text owner must have a corresponding obligation when
    /// its scope closes or a new End can Fault.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_conditional_text_end_v1(
        &self,
        scopes: &[ScopeId],
        cleanup_can_fault: bool,
        selected: &[LiveHomeV1],
    ) -> bool {
        self.locals.iter().any(|(binding, stored)| {
            let unproved = match stored {
                StoredLocal::LoopText { product } => !selected.contains(&LiveHomeV1::LoopCarrier {
                    binding: *binding,
                    producer: super::super::SourceLoopValueProducerV1::Text(
                        super::SourceLoopTextProducerV1::After {
                            product: std::rc::Rc::clone(product),
                            binding: *binding,
                        },
                    ),
                }),
                StoredLocal::TextBranch { source } => !selected.contains(&LiveHomeV1::TextBranch(source.clone())),
                _ => false,
            };
            unproved && (cleanup_can_fault
                || self
                    .input
                    .core()
                    .binding(*binding)
                    .is_some_and(|record| scopes.contains(&record.owner_scope())))
        })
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
                    end.normal_homes().any(|home| matches!(home, LiveHomeV1::Text(_) | LiveHomeV1::TextBranch(_)))
                })
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn lexical_ends(
        &self,
    ) -> LexicalBodyEndsV1 {
        self.lexical_ends.borrow().clone()
    }
}
