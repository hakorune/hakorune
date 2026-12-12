//! Source Loop carrier Ends in the existing Call Fault and root exit plans.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    /// Record the Header/Residence Text carriers an in-loop `return` still owes
    /// (older than the loop's own Homes, younger than its prior Homes).
    pub(crate) fn attach_loop_return_carrier_ends_v2(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
        prior: Vec<BindingRefV1>,
        ends: Vec<(RootHomeReleaseSubjectV1, HomeCleanupActionV1)>,
    ) -> Result<(), String> {
        if ends.is_empty() {
            return Ok(());
        }
        let exit: RootHomeExitKeyV1 = site.clone().into();
        let origins = ends
            .into_iter()
            .map(|(subject, operation)| RootHomeReleaseOriginV1 {
                subject,
                exit: exit.clone(),
                operation,
            })
            .collect();
        if self
            .loop_return_text_ends
            .borrow_mut()
            .insert((owner, exit), (prior, origins))
            .is_some()
        {
            return Err(freeze("loop-return-text-ends/duplicate"));
        }
        Ok(())
    }

    pub(crate) fn record_loop_call_text_carrier_ends_v2(
        &self,
        call: OwnedExprSiteV1,
        product: &crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2,
        ends: Vec<(RootHomeReleaseSubjectV1, HomeCleanupActionV1)>,
    ) -> Result<(), String> {
        let prior_len = product.source.condition.prior_homes().len();
        let ends: Vec<_> = ends.into_iter().map(|(subject, end)| {
            let entry = match subject {
                RootHomeReleaseSubjectV1::Binding(binding) => product.displaced_dynamic_entry_home_v2(binding),
                _ => None,
            };
            (entry, end)
        }).collect();
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[loop-call-ends] record call={call:?} prior_len={prior_len} ends={ends:?}");
        }
        if ends.is_empty() {
            return Ok(());
        }
        if self
            .loop_call_text_ends
            .borrow_mut()
            .insert(call, (prior_len, ends))
            .is_some()
        {
            return Err(freeze("loop-call-text-ends/duplicate"));
        }
        Ok(())
    }


    /// Apply the recorded Text carrier Ends to the same return order that
    /// validators reconstruct from the original sources.
    pub(in crate::mir::normal_callable_semantic_package) fn adopt_return_text_ends_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
        order: &mut RootHomeCleanupOrderV1,
    ) -> Result<(), String> {
        let recorded = self.loop_return_text_ends.borrow();
        if let Some((prior, ends)) = recorded.get(&(owner, exit.clone())) {
            order.insert_text_carrier_ends(prior, ends)?;
        }
        let Some(completion) = self.completion_for_owner(owner) else {
            return Ok(());
        };
        let Some(flow) = completion.cleanup().root_flow() else {
            return Ok(());
        };
        let site = match exit.explicit_site() {
            Some(site) => site.node().clone(),
            None => match completion.implicit_body_end() {
                Some((body, _)) => body.root(),
                None => return Ok(()),
            },
        };
        for end in flow.branch_text_ends_at_v1(&site).iter().rev() {
            let prior: Vec<_> = end.older.iter().map(|home| home.binding()).collect();
            let origin = RootHomeReleaseOriginV1 {
                subject: RootHomeReleaseSubjectV1::TextCarrier(end.source.binding()),
                exit: exit.clone(),
                operation: self.lexical_text_end_operation_v1(end)?,
            };
            order.insert_text_carrier_ends(&prior, &[origin])?;
        }
        Ok(())
    }

    /// Project source-owned responsibilities; the optional override retains
    /// loop carrier cleanup, which is not an expression Home transfer.
    pub(crate) fn expression_home_unwind_at_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        current: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        override_unwind: Option<&[HomeCleanupActionV1]>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        if current
            .iter()
            .any(|home| !frame.prior_homes().contains(home))
        {
            return Err(freeze("borrowed-actual/source-identity"));
        }
        if let Some(original) = override_unwind {
            let mut projected = original.to_vec();
            for home in frame
                .prior_homes()
                .iter()
                .filter(|home| !current.contains(home))
            {
                for operation in self.prior_home_unwind_for(std::slice::from_ref(home))? {
                    let mut positions =
                        projected
                            .iter()
                            .enumerate()
                            .filter_map(|(index, candidate)| {
                                (candidate == &operation).then_some(index)
                            });
                    let position = positions
                        .next()
                        .ok_or_else(|| freeze("borrowed-actual/source-identity"))?;
                    if positions.next().is_some() {
                        return Err(freeze("borrowed-actual/source-identity"));
                    }
                    projected.remove(position);
                }
            }
            return Ok(projected);
        }
        let mut unwind = self.prior_home_unwind_for(current)?;
        use crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1 as Root;
        if let Root::CallArgument { call, .. } = frame.source().root() {
            let site = OwnedExprSiteV1::new(frame.source().owner(), call.site().clone());
            self.with_loop_call_text_ends_at_state_v1(
                &site,
                frame.prior_homes(),
                current,
                &mut unwind,
            )?;
        } else {
            self.with_lexical_text_ends_at_state_v1(
                frame.source().owner(),
                frame.source().root().statement().node(),
                current,
                &mut unwind,
            )?;
        }
        Ok(unwind)
    }

}
