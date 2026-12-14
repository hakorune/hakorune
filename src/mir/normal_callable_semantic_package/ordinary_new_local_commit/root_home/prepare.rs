//! Shared read-only Home preparation for raw and selected root exits.
//! Selected Static retains the exact order until collector admission succeeds.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    /// The same root order before terminal argument acquisitions. This read
    /// does not begin or consume the exit and remains valid after finishing.
    pub(in crate::mir) fn stored_receiver_return_unwind_v1(
        &self, call: &OwnedExprSiteV1, exit: &SourceStmtSiteV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        if self.verified_terminal_call_source_v1(call.owner(), exit)?
            .is_none_or(|source| source.call_site() != call.site()) {
            return Err(freeze("lexical-terminal/source-missing"));
        }
        let exits = self.root_exits.borrow();
        let order = match exits.get(&(call.owner(), exit.clone().into())) {
            Some(RootHomeExitProgress::Prepared(order) | RootHomeExitProgress::Emitting(order)
                | RootHomeExitProgress::Finalized(order) | RootHomeExitProgress::Emitted { order, .. }) => order,
            _ => return Err(freeze("root-exit-not-prepared")),
        };
        Ok(order.acquisition_fault().into_iter().filter(|origin|
            !matches!(origin.subject(), RootHomeReleaseSubjectV1::ArgumentMap { .. }))
            .map(|origin| origin.operation().clone()).collect())
    }
}

pub(super) enum RootHomePreparationV1 {
    NotSelected,
    Unavailable,
    Prepared {
        order: RootHomeCleanupOrderV1,
        direct_object: bool,
    },
}

/// Default-off (builder debug flag): why a root home exit was not selected for an owner.
#[inline(never)]
fn root_home_not_selected(owner: FunctionOwnerIdV1, why: &str) -> Result<RootHomePreparationV1, String> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[root-home] not selected owner={owner:?}: {why}");
    }
    Ok(RootHomePreparationV1::NotSelected)
}

/// An explicit exit that cannot complete its End order folds into the raw
/// "Unavailable" path only when no counted share must be released there; the
/// raw module then completes and the artifact refuses it as before. A return
/// that would drop an acquired counted share stops at its own site instead,
/// naming the Homes that cannot End and where each dropped share was taken.
fn unavailable_explicit_exit(
    owner: FunctionOwnerIdV1,
    exit: &SourceStmtSiteV1,
    cause: Vec<String>,
    lost: Vec<String>,
) -> Result<RootHomePreparationV1, String> {
    if lost.is_empty() {
        return Ok(RootHomePreparationV1::Unavailable);
    }
    Err(format!(
        "{}: owner={owner:?} exit={exit:?} cause={cause:?} lost={lost:?}",
        freeze("root-home-end-unavailable")
    ))
}

/// The chosen End operation itself releases a counted share (Normal or Fault).
fn counted_release(operation: &HomeCleanupActionV1) -> bool {
    use crate::mir::instruction::CountedBoxInvokeOperation;
    matches!(operation, HomeCleanupActionV1::Invoke(operation)
        | HomeCleanupActionV1::GuardedInvoke { operation, .. }
        if matches!(operation, InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release { .. })))
}

/// The installed acquisition row of a Home, as its semantic source site.
fn home_site(
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    home: &crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1,
) -> String {
    row_site(rows, super::installed_source_home(rows, home).ok())
        .unwrap_or_else(|| format!("{:?}", home.binding()))
}

fn binding_site(
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    binding: BindingRefV1,
) -> String {
    row_site(rows, super::installed_home(rows, binding).ok()).unwrap_or_else(|| format!("{binding:?}"))
}

fn row_site(
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    row: Option<&LocalCommitV1>,
) -> Option<String> {
    let row = row?;
    rows.iter().find(|(_, candidate)| std::ptr::eq(*candidate, row))
        .map(|(site, _)| format!("{:?} at {:?}", row.binding(), site.site()))
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn preview_root_home_exit_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Result<RootHomePreparationV1, String> {
        if !self.object_return_construction_ready_v1(owner)? {
            return root_home_not_selected(owner, "object return construction is not ready");
        }
        let Some(completion) = self.completion_for_owner(owner) else {
            return root_home_not_selected(owner, "no completion for the owner");
        };
        let Some(_) = completion.cleanup().root_flow() else {
            return root_home_not_selected(owner, "no root flow in the completion cleanup");
        };
        if !self.root_home_flow_ready_v1(completion)? {
            return root_home_not_selected(owner, "the root home flow is not ready");
        }
        let exit = SourceStmtSiteV1::from_node(site.clone());
        if !completion.explicit_sites().contains(&exit) {
            return Err(freeze("root-exit-site-mismatch"));
        }
        let Some(row) = self.normal_exit_projection_v1(owner, &exit)? else {
            return root_home_not_selected(owner, "no normal exit projection for the exit");
        };
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[root-home] exit={exit:?} fault_homes={:?} homes={:?}",
                row.fault_homes().iter().map(|home| home.binding()).collect::<Vec<_>>(),
                row.homes().iter().map(|home| home.binding()).collect::<Vec<_>>());
        }
        let rows = self.local_commits.borrow();
        let mut order = match RootHomeCleanupOrderV1::from_explicit_exit_plans(self,
            &rows,
            &exit,
            row.fault_homes(),
            row.homes(),
        )? {
            Ok(order) => order,
            Err(incomplete) => {
                let lost = incomplete.planned.iter().filter(|(_, _, operation)| counted_release(operation))
                    .map(|(home, _, _)| home_site(&rows, home)).collect();
                let cause = incomplete.unavailable.iter().map(|home| home_site(&rows, home)).collect();
                return unavailable_explicit_exit(owner, &exit, cause, lost);
            }
        };
        let direct = self.verified_direct_object_return_source_v1(owner, &exit)?;
        if let Some(view) = &direct {
            let Some(source) = view.cleanup_source() else {
                let lost = order.full().iter().filter(|origin| counted_release(origin.operation()))
                    .map(|origin| match origin.binding() {
                        Some(binding) => binding_site(&rows, binding),
                        None => format!("{:?}", origin.subject()),
                    })
                    .collect();
                return unavailable_explicit_exit(owner, &exit, vec!["direct-result-cleanup-source".into()], lost);
            };
            order.retain_direct_source(source)?;
        } else if let Some(source) = self.verified_terminal_call_source_v1(owner, &exit)? {
            if let Some(borrowed) = source.borrowed_source() {
                order.retain_direct_source(crate::mir::normal_callable_semantic_package::ordinary_new_coseal::completion_index::DirectRootCleanupSourceV1::from_checked_borrowed(borrowed))?;
            }
            if let Some(loan) = source
                .legacy_terminal()
                .and_then(|terminal| terminal.source_scalar())
            {
                if self
                    .callable_scalar_result_source_v1(loan.source().callee_owner())?
                    .is_none()
                {
                    return Err(freeze("scalar-result-source-missing"));
                }
                order.retain_scalar_source(exit.clone(), loan.clone())?;
            }
        }
        if let Some(loan) = self.stored_map_get_return_source_v1(owner, &exit)? {
            order.retain_stored_map_get_source(loan)?;
        }
        Ok(RootHomePreparationV1::Prepared {
            order,
            direct_object: direct.is_some(),
        })
    }

    #[cfg(test)]
    pub(crate) fn prepared_root_home_graph_plan_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Result<Vec<RootHomeReleaseOriginV1>, String> {
        if self
            .root_exits
            .borrow()
            .get(&(owner, site.clone().into()))
            .is_some_and(|progress| !matches!(progress, RootHomeExitProgress::Unprepared))
        {
            return Err(freeze("selected-static-root-already-prepared"));
        }
        let RootHomePreparationV1::Prepared {
            order,
            direct_object: false,
        } = self.preview_root_home_exit_v1(owner, site.node())?
        else {
            return Err(freeze("selected-static-root-home-unavailable"));
        };
        if self
            .call_source_completion_for_owner_at(owner, site)
            .is_some_and(|(_, terminal)| !terminal.arguments().is_empty())
        {
            return Err(freeze("selected-static-root-arguments-unsupported"));
        }
        Ok(order.normal())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn complete_root_home_ends_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
        order: &mut RootHomeCleanupOrderV1,
    ) -> Result<(), String> {
        self.prepend_root_argument_maps_v1(owner, exit, order)?;
        self.adopt_return_text_ends_v1(owner, exit, order)
    }

    pub(super) fn prepend_root_argument_maps_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
        order: &mut RootHomeCleanupOrderV1,
    ) -> Result<(), String> {
        // Call-argument maps are the youngest caller-owned resources: they
        // are constructed inside the terminal expression, the callee borrows
        // their storage for the call's duration, and the caller Ends them on
        // both exit paths before any older Home. Their leases exist only
        // after argument emission. Read their installed rows and the sealed
        // terminal Call when projecting the exit order.
        let mut operations = Vec::new();
        if let Some((completion, terminal)) = exit
            .explicit_site()
            .and_then(|site| self.call_source_completion_for_owner_at(owner, site))
        {
            if completion.owner() == owner && terminal.owner() == owner {
                let rows = self.local_commits.borrow();
                for (ordinal, argument) in terminal.arguments().iter().enumerate().rev() {
                    let Some(map_site) = argument.map_site() else { continue; };
                    let ordinal = ordinal as u32;
                    let Some(LocalCommitV1::Map(row)) = rows.get(map_site) else {
                        return Err(freeze("root-exit-argument-map-missing"));
                    };
                    if map_site.owner() != owner || row.binding.is_some() {
                        return Err(freeze("root-exit-argument-map-drift"));
                    }
                    let flow = self.map_flow(map_site)?;
                    if !matches!(
                        flow.destination(),
                        crate::mir::resolved_semantics::home_new_prefix::MapDestinationV1::CallArgument {
                            call,
                            ordinal: expected,
                        } if call.site() == terminal.call_site() && *expected == ordinal
                    ) {
                        return Err(freeze("root-exit-argument-map-drift"));
                    }
                    let map = row
                        .emitted_value()
                        .ok_or_else(|| freeze("root-exit-argument-map-missing"))?;
                    operations.push(RootHomeReleaseOriginV1 {
                        subject: RootHomeReleaseSubjectV1::ArgumentMap {
                            site: map_site.clone(),
                            ordinal,
                        },
                        exit: exit.clone(),
                        operation: InvokeOperation::Map(
                            crate::mir::instruction::MapInvokeOperation::End { map },
                        )
                        .into(),
                    });
                }
            }
        }
        order.prepend_argument_maps(operations)
    }
}
