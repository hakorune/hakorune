//! Retain the installed End of a selected external Home for the shared selector.
use super::{insert_free_v1, OrdinaryNewClaimLedgerV1};
use super::local_commit::{physical_boundary::FinishedBindings, BodyFaultPath, FaultOrderV1};
use crate::mir::instruction::{InvokeOperation, PluginInvokeV1};
use crate::mir::plugin_source_calls::PluginSourceCallV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, SourceExprSiteV1,
};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};

#[cfg(test)]
#[path = "external_home_calls_tests.rs"]
mod tests;

#[derive(Debug)]
pub(super) struct ExternalCallEmissionV1 {
    value: ValueId,
    bindings: Vec<(BasicBlockId, MirInstruction)>,
}

pub(super) fn validate_external_call_fault_paths(
    ledger: &OrdinaryNewClaimLedgerV1,
    owner: FunctionOwnerIdV1,
    function: &MirFunction,
    projection: Option<&FinishedBindings>,
) -> Result<(), String> {
    let emissions = ledger.external_call_emissions.borrow();
    let mut owned = emissions.iter().filter(|(site, _)| site.owner() == owner).peekable();
    if owned.peek().is_none() { return Ok(()); }
    let path = BodyFaultPath::projected(ledger, function, owner, projection)?;
    // Each source call is its own execution: no two rows may claim one Invoke.
    let mut claimed = std::collections::BTreeSet::new();
    for (site, emission) in owned {
        let (source, homes) = ledger.plugin_call_v1(owner, site.site())
            .ok_or("[freeze:contract][plugin/foreign-emission]")?;
        let mut rows = emission.bindings.iter().filter(|(_, row)| matches!(row,
            MirInstruction::Invoke { operation: InvokeOperation::PluginInvoke(call), .. }
                if call.declaration == source.declaration
                    && call.config == source.config && call.registry == source.registry));
        let call = rows.next().ok_or("[freeze:contract][plugin/missing-emission]")?;
        if rows.next().is_some() || !claimed.insert(call.0) {
            return Err("[freeze:contract][plugin/duplicate-emission]".into());
        }
        let mut expected = FaultOrderV1::locals(ledger.prior_home_unwind_for(homes)?);
        if source.owns_fault_cleanup() {
            expected = FaultOrderV1::owned(expected.actions().to_vec(), &FaultOrderV1::locals(Vec::new()), &[]);
        }
        path.validate_recorded_invoke(function, projection, call, &expected)?;
    }
    Ok(())
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn plugin_call_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
    ) -> Option<&(PluginSourceCallV1, Vec<LiveHomeV1>)> {
        self.completion_for_owner(owner)?
            .cleanup()
            .root_flow()?
            .plugin_calls
            .get(site)
    }

    pub(in crate::mir) fn install_external_home_v1(
        &self,
        site: OwnedExprSiteV1,
        source: &PluginSourceCallV1,
        value: ValueId,
    ) -> Result<(), String> {
        let end = PluginInvokeV1 {
            config: source.config.clone(),
            registry: source.registry.clone(),
            declaration: source.fini.clone(),
            receiver: Some(value),
        };
        if !end.has_checked_signature() || site.owner() != source.binding.owner() {
            return Err("[freeze:contract][plugin/home-end-signature]".into());
        }
        let mut homes = self.external_home_ends.borrow_mut();
        insert_free_v1(&mut homes, source.binding, (site, end), || "[freeze:contract][plugin/duplicate-home]".into())
    }

    pub(in crate::mir) fn record_external_call_v1(
        &self,
        site: OwnedExprSiteV1,
        value: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        if self
            .external_call_emissions
            .borrow_mut()
            .insert(site, ExternalCallEmissionV1 { value, bindings })
            .is_some()
        {
            return Err("[freeze:contract][plugin/duplicate-emission]".into());
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn external_write_result_v1(
        &self,
        site: &OwnedExprSiteV1,
        binding: BindingRefV1,
        value: ValueId,
    ) -> bool {
        self.plugin_call_v1(site.owner(), site.site()).is_some_and(|(call, _)| {
            call.write.as_ref().is_some_and(|write| write.binding == binding && write.target.is_some())
        }) && self.external_call_emissions.borrow().get(site).is_some_and(|row| row.value == value)
    }

    pub(in crate::mir) fn external_scalar_v1(&self, site: &OwnedExprSiteV1) -> Option<ValueId> {
        let (source, _) = self.plugin_call_v1(site.owner(), site.site())?;
        source.receiver_site.as_ref()?;
        self.external_call_emissions
            .borrow()
            .get(site)
            .map(|row| row.value)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn external_call_bindings_v1(
        &self,
        owner: FunctionOwnerIdV1,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let expected = self
            .completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())
            .map(|flow| &flow.plugin_calls);
        let recorded = self.external_call_emissions.borrow();
        let mut matched = 0;
        for (site, emission) in recorded.iter().filter(|(site, _)| site.owner() == owner) {
            if !expected.is_some_and(|rows| rows.contains_key(site.site())) {
                return Err("[freeze:contract][plugin/foreign-emission]".into());
            }
            for binding in &emission.bindings {
                if !bindings.contains(binding) {
                    bindings.push(binding.clone());
                }
            }
            matched += 1;
        }
        if matched != expected.map_or(0, |rows| rows.len()) {
            return Err("[freeze:contract][plugin/missing-emission]".into());
        }
        Ok(())
    }

    pub(in crate::mir) fn external_home_initializer_matches_v1(
        &self,
        site: &OwnedExprSiteV1,
        binding: BindingRefV1,
        value: ValueId,
    ) -> bool {
        self.external_home_ends
            .borrow()
            .get(&binding)
            .is_some_and(|(birth, end)| birth == site && end.receiver == Some(value))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn installed_external_home_end_v1(
        &self,
        home: &LiveHomeV1,
    ) -> Option<(BindingRefV1, InvokeOperation)> {
        let LiveHomeV1::Stable(binding) = home else {
            return None;
        };
        self.external_home_ends
            .borrow()
            .get(binding)
            .map(|(_, end)| (*binding, InvokeOperation::PluginInvoke(end.clone())))
    }
}
