//! Original lexical body fallthrough consumes the shared cleanup order.
use super::*;
use crate::mir::builder::EmittedSourceCleanupV2;
use crate::mir::resolved_semantics::home_new_prefix::{HomePrefixUnavailableV1, LexicalBodyEndsV1};
use crate::mir::resolved_semantics::{SourceExprSiteV1, SourceNodeSiteV1};
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::FinishedBindings;

fn lexical_end_unavailable(site: &SourceNodeSiteV1, issue: &HomePrefixUnavailableV1) -> String {
    format!("[freeze:contract][lexical-end/unavailable] {site:?}: {issue:?}")
}

fn validate_lexical_body_sources_v1(
    ends: &LexicalBodyEndsV1,
    rows: &[Rc<EmittedSourceCleanupV2<SourceNodeSiteV1>>],
) -> Result<(), String> {
    for (site, end) in ends {
        let end = end.as_ref().map_err(|issue| lexical_end_unavailable(site, issue))?;
        if end.normal_homes().next().is_some() && !rows.iter().any(|row| &row.plan.exit == site) {
            return Err(freeze("lexical-end/cleanup-missing"));
        }
    }
    Ok(())
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn lexical_scope_ending_bindings_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Vec<BindingRefV1> {
        self.completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.lexical_body_ends().get(site))
            .and_then(|row| row.as_ref().ok())
            .map(|end| end.normal_homes().map(|home| home.binding()).collect())
            .unwrap_or_default()
    }

    pub(in crate::mir) fn prepare_lexical_body_cleanup(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Result<Option<SourceCleanupPlanV2<SourceNodeSiteV1>>, String> {
        let Some(end) = self
            .completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.lexical_body_ends().get(site))
        else {
            return Ok(None);
        };
        let end = end.as_ref().map_err(|issue| lexical_end_unavailable(site, issue))?;
        if end.scope().owner() != owner {
            return Err(freeze("lexical-end/foreign-scope"));
        }
        let normal: Vec<_> = end.normal_homes().cloned().collect();
        let (full, normal) = if normal.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            super::super::super::source_home_end_selection_v2(
                self,
                &self.local_commits.borrow(),
                end.homes(),
                &normal,
            )?
            .ok_or_else(|| freeze("lexical-end/home-not-installed"))?
        };
        let full = full.into_iter()
            .map(|(home, subject, operation)| (Some(home), subject, operation)).collect();
        SourceCleanupPlanV2::new(site.clone(), owner, full, normal, &[]).map(Some)
    }

    pub(crate) fn complete_binding_replacement_v1(
        &self, site: &OwnedExprSiteV1, binding: BindingRefV1, initializer: ValueId,
        local: ValueId, placed_at: BasicBlockId, placement: Option<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let mut rows = self.local_commits.borrow_mut();
        let Some(row) = rows.get_mut(site) else {
            return self.external_write_result_v1(site, binding, initializer)
                .then_some(()).ok_or_else(|| freeze("replacement-commit-missing"));
        };
        if let LocalCommitV1::OwnedArray(array) = row {
            if placement.is_some() || local != initializer || array.binding() != binding
                || array.local().is_some() || array.initializer() != Some(initializer)
                || self.named_array_replacement_destination_v1(site).is_none()
            {
                return Err(freeze("replacement-commit-placement"));
            }
            array.install_replacement(placed_at, local);
            return Ok(());
        }
        let Some(placement) = placement else {
            return Err(freeze("replacement-commit-placement"));
        };
        let MirInstruction::Copy { dst, src } = placement.1 else {
            return Err(freeze("replacement-commit-placement"));
        };
        if src != initializer || dst != local {
            return Err(freeze("replacement-commit-placement"));
        }
        if row.ordinary().and_then(|row| row.home_prefix.as_ref().ok())
            .and_then(CallerNewHomePrefixV1::replacement).is_none()
            || row.binding() != Some(binding) || row.local().is_some()
            || row.initializer() != Some(initializer) || initializer == local
        {
            return Err(freeze("local-initializer-mismatch"));
        }
        row.install(local);
        row.ordinary_mut().expect("checked ordinary replacement").replacement_placement = Some(placement);
        Ok(())
    }

    pub(in crate::mir) fn prepare_local_replacement_cleanup_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Result<Option<SourceCleanupPlanV2<SourceNodeSiteV1>>, String> {
        let rows = self.local_commits.borrow();
        let Some(row) = rows.get(site) else {
            return Ok(None);
        };
        let (binding, previous, prior) = if let LocalCommitV1::Counted(row) = row {
            let Some(previous) = row.effect.displaced.as_ref() else { return Ok(None); };
            let (_, original, prior) = self.counted_binding_source_v1(site.owner(), row.effect.statement.node())?
                .ok_or_else(|| freeze("counted-binding/replacement-source"))?;
            if original != row.effect || !prior.contains(previous) {
                return Err(freeze("counted-binding/replacement-source"));
            }
            (row.effect.destination, previous.clone(), prior)
        } else {
            let array_prefix = match row {
                LocalCommitV1::OwnedArray(_) => self.named_array_source_v1(site).map(|(_, prefix)| prefix),
                _ => None,
            };
            let prefix = array_prefix.as_ref().or_else(|| row.ordinary()?.home_prefix.as_ref().ok());
            let Some((prefix, previous)) = prefix.and_then(|prefix| {
                Some((prefix, prefix.replacement()?.previous.as_ref()?))
            }) else {
                return Ok(None);
            };
            if row.local().is_none() || !prefix.normal_homes().contains(previous) {
                return Err(freeze("replacement-end/installation-missing"));
            }
            (prefix.destination(), previous.clone(), prefix.normal_homes().to_vec())
        };
        let new = crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Acquired {
            binding, site: site.clone(),
        };
        let live = std::iter::once(new.clone())
            .chain(prior.into_iter().filter(|home| home != &previous))
            .collect::<Vec<_>>();
        let (full, normal) = super::super::super::root_home::source_replacement_end_selection_v2(
            self, &rows, &previous, &live,
        )?.ok_or_else(|| freeze("replacement-end/home-not-installed"))?;
        let full = full.into_iter().map(|(home, subject, operation)| (Some(home), subject, operation)).collect();
        SourceCleanupPlanV2::new(site.site().node().clone(), site.owner(), full, normal, &[previous.clone(), new]).map(Some)
    }

    pub(in crate::mir) fn record_lexical_body_cleanup(
        &self,
        owner: FunctionOwnerIdV1,
        emitted: Rc<EmittedSourceCleanupV2<SourceNodeSiteV1>>,
    ) -> Result<(), String> {
        let mut rows = self.lexical_cleanup.borrow_mut();
        let entries = rows.entry(owner).or_default();
        if entries.iter().any(|row| row.plan.exit == emitted.plan.exit) {
            return Err(freeze("lexical-end/duplicate"));
        }
        entries.push(emitted);
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_lexical_body_cleanup(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        let rows = self.lexical_cleanup.borrow();
        let rows = rows.get(&owner).map_or(&[][..], Vec::as_slice);
        if let Some(flow) = self
            .completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())
        {
            validate_lexical_body_sources_v1(flow.lexical_body_ends(), rows)?;
        }
        {
            let commits = self.local_commits.borrow();
            for (site, commit) in commits.iter().filter(|(site, _)| site.owner() == owner) {
                if let LocalCommitV1::Counted(commit) = commit {
                    if commit.effect.displaced.is_some() {
                        let MirInstruction::Invoke { normal_landing, .. } = &commit.retain()?.1 else {
                            return Err(freeze("counted-binding/retain-drift"));
                        };
                        if !rows.iter().any(|emitted| {
                            &emitted.plan.exit == site.site().node() && emitted.from == *normal_landing
                        }) {
                            return Err(freeze("replacement-end/cleanup-before-placement-or-missing"));
                        }
                    }
                    continue;
                }
                let array_prefix = match commit {
                    LocalCommitV1::OwnedArray(_) => self.named_array_source_v1(site).map(|(_, prefix)| prefix),
                    _ => None,
                };
                let prefix = array_prefix.as_ref().or_else(|| commit.ordinary()?.home_prefix.as_ref().ok());
                let Some(replacement) = prefix.and_then(CallerNewHomePrefixV1::replacement) else {
                    continue;
                };
                let placed_at = match commit {
                    LocalCommitV1::OwnedArray(array) => {
                        let (block, local) = array.replacement_placement()
                            .ok_or_else(|| freeze("replacement-end/placement-missing"))?;
                        if array.local() != Some(local) || array.acquisition_value() != Some(local) {
                            return Err(freeze("replacement-end/placement-drift"));
                        }
                        block
                    }
                    LocalCommitV1::Ordinary(ordinary) => {
                        let (block, instruction) = ordinary.replacement_placement.as_ref()
                            .ok_or_else(|| freeze("replacement-end/placement-missing"))?;
                        if !super::super::physical_boundary::check_binding(function, finishing, *block, instruction)? {
                            return Err(freeze("replacement-end/placement-drift"));
                        }
                        *block
                    }
                    _ => unreachable!("replacement source requires an installed acquisition"),
                };
                if replacement.previous.is_some() && !rows.iter().any(|emitted| {
                    &emitted.plan.exit == site.site().node() && emitted.from == placed_at
                }) {
                    return Err(freeze("replacement-end/cleanup-before-placement-or-missing"));
                }
            }
        }
        for emitted in rows {
            let replacement_site = OwnedExprSiteV1::new(owner, SourceExprSiteV1::from_node(emitted.plan.exit.clone()));
            let expected = match self.prepare_local_replacement_cleanup_v1(&replacement_site)? {
                Some(plan) => plan,
                None => self.prepare_lexical_body_cleanup(owner, &emitted.plan.exit)?
                    .ok_or_else(|| freeze("lexical-end/source-missing"))?,
            };
            if emitted.plan.full != expected.full || emitted.plan.normal != expected.normal
                || emitted.plan.unsettled != expected.unsettled {
                return Err(freeze("lexical-end/source-plan-drift"));
            }
            emitted.plan.validate_cleanup_emission(
                emitted,
                CallValidationContextV1::Lowering(self),
                function,
                finishing,
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn finalized_local_replacement_requires_the_displaced_end_after_placement() {
    use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::map_local_store::stored_map_checks_the_original_holder_and_the_counted_acquisition;
    stored_map_checks_the_original_holder_and_the_counted_acquisition(|ledger, function, projection| {
        let owner = ledger.root_owner().unwrap();
        let flow = ledger.completion_for_owner(owner).unwrap().cleanup().root_flow().unwrap();
        let rows = ledger.lexical_cleanup.borrow();
        let scope = rows[&owner].iter().find(|emitted|
            flow.lexical_body_ends().contains_key(&emitted.plan.exit)
                && !emitted.normal_origins.is_empty()
        ).expect("a normal lexical End");
        let (block, end) = projection.required_effect_binding(function, &scope.normal_origins[0])?;
        let MirInstruction::Invoke { normal_landing, .. } = end else { panic!("lexical End"); };
        let mut changed = function.clone();
        changed.blocks.get_mut(&block).unwrap().set_terminator(MirInstruction::Jump {
            target: normal_landing, edge_args: None,
        });
        assert!(ledger.validate_lexical_body_cleanup(owner, &changed, Some(projection)).is_err());

        let mut ends = flow.lexical_body_ends().clone();
        ends.insert(scope.plan.exit.clone(), Err(HomePrefixUnavailableV1::LexicalCarrierEndUnproved));
        let error = validate_lexical_body_sources_v1(&ends, &rows[&owner]).unwrap_err();
        assert!(error.contains("lexical-end/unavailable"), "{error}");
        Ok(())
    });
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(
            "box Cell { slot: i64
                birth(n: i64) { me.slot = n }
                get(): i64 { return me.slot }
            }
            static box Main { main() {
                local other = new Cell(19)
                local c = null
                c = new Cell(7)
                c = new Cell(11)
                local n = c.get()
                print(\"value=\" + n)
                return 0
            } }",
        );
    let (key, module, same, keys, cohort) =
        completed.document_preflight_parts_for_test(true).unwrap();
    assert!(Rc::ptr_eq(&same, &ledger));
    ledger
        .seal_finalized_root_birth_handoff(Some(key), &module, &keys, cohort, Vec::new())
        .unwrap();
    let (owner, placement, other) = {
        let commits = ledger.local_commits.borrow();
        let replacement = commits.iter().find_map(|(site, row)| {
            let row = row.ordinary()?;
            row.home_prefix.as_ref().ok()?.replacement()?.previous.as_ref()?;
            Some((site.owner(), row.replacement_placement.clone().unwrap()))
        }).expect("the replacement has an old Home and a committed placement");
        let other = commits.iter().find_map(|(site, row)| {
            matches!(site.site().node().segments(), [
                crate::mir::resolved_semantics::SourcePathSegmentV1::Body(0),
                crate::mir::resolved_semantics::SourcePathSegmentV1::Initializer(0),
            ]).then(|| row.local()).flatten()
        }).expect("a different live binding");
        (replacement.0, replacement.1, other)
    };
    let old_end = ledger.lexical_cleanup.borrow()[&owner][0].normal_origins[0].clone();
    ledger.with_finished_projection(owner, |symbol, projection| {
        let function = module.get_function(symbol).unwrap();
        ledger.validate_lexical_body_cleanup(owner, function, Some(projection))?;
        let (end_id, expected_end) = projection.required_effect_binding(function, &old_end)?;
        let (install_id, install) = projection.relation_binding(function, &placement)?
            .expect("the installed new value is live");
        let MirInstruction::Invoke { normal_landing, .. } = expected_end else {
            panic!("object End");
        };
        for mutation in ["end-before-placement", "wrong-binding", "missing-end"] {
            let mut changed = function.clone();
            match mutation {
                "end-before-placement" => {
                    let instructions = &mut changed.blocks.get_mut(&install_id).unwrap().instructions;
                    let index = instructions.iter().position(|row| *row == install).unwrap();
                    let install = instructions.remove(index);
                    changed.blocks.get_mut(&normal_landing).unwrap().instructions.insert(0, install);
                }
                "wrong-binding" => {
                    let terminator = changed.blocks.get_mut(&end_id).unwrap().terminator.as_mut().unwrap();
                    let MirInstruction::Invoke { operation, .. } = terminator else { panic!("object End") };
                    operation.rewrite_values(|value| *value = other);
                }
                "missing-end" => {
                    changed.blocks.get_mut(&end_id).unwrap().terminator = Some(
                        MirInstruction::Jump { target: normal_landing, edge_args: None },
                    );
                }
                _ => unreachable!(),
            }
            let error = ledger.validate_lexical_body_cleanup(owner, &changed, Some(projection)).unwrap_err();
            assert!(error.contains("freeze:contract"), "{mutation}: {error}");
            eprintln!("AS1_MUTATION\t{mutation}\t{error}");
        }
        Ok(())
    }).unwrap();
}
