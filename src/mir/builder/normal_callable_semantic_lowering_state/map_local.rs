//! Exact initializer/alias correspondence for opaque local placement.
use super::*;
use crate::mir::builder::stmts::variable_stmt::LocalValuePlacement;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::{OwnedExprSiteV1, ResolvedInitializerRelationV1};

#[derive(Debug, Clone)]
pub(super) struct LocalInitializerSourceV1 {
    pub(super) relation: ResolvedInitializerRelationV1,
    pub(super) alias: Option<BindingRefV1>,
}

impl CallableSemanticLoweringState {
    pub(in crate::mir::builder) fn expression_initializer(
        &self,
        site: &SourceNodeSiteV1,
    ) -> Result<ResolvedInitializerRelationV1, String> {
        let mut rows = self
            .initializers
            .values().map(|source| &source.relation)
            .filter(|row| row.initializer_site().is_some_and(|s| s.node() == site));
        let row = rows
            .next()
            .ok_or_else(|| freeze("expression-initializer-missing"))?;
        if rows.next().is_some() {
            return Err(freeze("expression-initializer-duplicate"));
        }
        Ok(row.clone())
    }
    pub(in crate::mir::builder) fn declaration_initializer_v1(
        &self, binding: BindingRefV1,
    ) -> Result<ResolvedInitializerRelationV1, String> {
        let mut rows = self.initializers.values().map(|source| &source.relation)
            .filter(|row| row.binding() == binding);
        let (Some(row), None) = (rows.next(), rows.next()) else {
            return Err(freeze("expression-initializer-destination"));
        };
        Ok(row.clone())
    }
    pub(in crate::mir::builder) fn local_placement(
        &self,
        statement: &SourceNodeSiteV1,
        ordinal: usize,
        value: ValueId,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<LocalValuePlacement, String> {
        let relation = self.local_initializer(statement, ordinal)?;
        let binding = relation.binding();
        let Some(site) = relation.initializer_site() else {
            return Ok(LocalValuePlacement::Copy);
        };
        self.local_write_placement_v1(binding, site, relation.declared_type_name(), value, ledger)
    }

    pub(in crate::mir::builder) fn local_write_placement_v1(
        &self,
        binding: BindingRefV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
        annotation: Option<&str>,
        value: ValueId,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<LocalValuePlacement, String> {
        let owned = OwnedExprSiteV1::new(self.owner, site.clone());
        if ledger.plugin_call_v1(self.owner, site).is_some_and(|(call, _)| call.receiver_site.is_none()) {
            if !ledger.external_home_initializer_matches_v1(&owned, binding, value) {
                return Err(freeze("placement-external-result-drift"));
            }
            return Ok(LocalValuePlacement::ReuseInitializer);
        }
        let reuse = if ledger.has_owned_array_construction(&owned) {
            if !ledger.owned_array_initializer_matches(&owned, binding, value) {
                return Err(freeze("placement-owned-array-result-drift"));
            }
            true
        } else if ledger.has_map_source(&owned) {
            if !ledger.map_initializer_matches(&owned, binding, value) {
                return Err(freeze("placement-map-result-drift"));
            }
            true
        } else if ledger.handle_call_source(&owned).is_some()
            || ledger.nullable_call_source(&owned).is_some()
            || ledger.mixed_call_source_v1(&owned).is_some()
        {
            // Install the same sealed received result without a Copy.
            // Its source contract retains definite, nullable or conditional
            // ownership; local placement grants no additional Home.
            if !ledger.call_received_initializer_matches(&owned, binding, value) {
                return Err(format!("{} site={owned:?} binding={binding:?} value={value:?}",
                    freeze("placement-handle-result-drift")));
            }
            true
        } else if let Some(reference) = self.variables.get(site.node()) {
            if !self.consumed_variables.contains(site.node())
                || self.values.get(reference) != Some(&value)
            {
                return Err(freeze("placement-alias-unconsumed-or-value-drift"));
            }
            self.opaque_alias_origin(*reference, value, ledger)?
        } else {
            false
        };
        if reuse {
            validate_map_local_annotation(annotation)?;
            Ok(LocalValuePlacement::ReuseInitializer)
        } else {
            Ok(LocalValuePlacement::Copy)
        }
    }
    // The statement/ordinal is a locator only; the retained binding remains
    // authoritative. Registration already rejects duplicate declaration keys.
    pub(super) fn local_initializer(
        &self,
        statement: &SourceNodeSiteV1,
        ordinal: usize,
    ) -> Result<&ResolvedInitializerRelationV1, String> {
        let binding = self
            .locals
            .get(statement)
            .and_then(|rows| rows.get(ordinal))
            .ok_or_else(|| freeze("placement-local-missing"))?;
        let declaration = SourceBindingSiteV1::Local {
            statement: crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(
                statement.clone(),
            ),
            ordinal: u32::try_from(ordinal).map_err(|_| freeze("placement-local-ordinal"))?,
        };
        let relation = self
            .initializers
            .get(&declaration).map(|source| &source.relation)
            .ok_or_else(|| freeze("placement-initializer-missing"))?;
        if relation.binding() != *binding {
            return Err(freeze("placement-initializer-binding-drift"));
        }
        Ok(relation)
    }
    fn opaque_alias_origin(
        &self,
        mut binding: BindingRefV1,
        value: ValueId,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<bool, String> {
        let mut seen = BTreeSet::new();
        loop {
            if !seen.insert(binding) {
                return Err(freeze("placement-alias-cycle"));
            }
            if self.values.get(&binding) != Some(&value) {
                return Ok(false);
            }
            if ledger.permits_installed_opaque_alias_v1(binding, value)? {
                return Ok(true);
            }
            let mut rows = self
                .initializers
                .values().map(|source| &source.relation)
                .filter(|row| row.binding() == binding);
            let Some(row) = rows.next() else {
                return Ok(false);
            };
            if rows.next().is_some() {
                return Err(freeze("placement-alias-duplicate"));
            }
            let Some(site) = row.initializer_site() else {
                return Ok(false);
            };
            let Some(next) = self.variables.get(site.node()) else {
                return Ok(false);
            };
            if !self.consumed_variables.contains(site.node()) {
                return Err(freeze("placement-alias-unconsumed"));
            }
            binding = *next;
        }
    }
}

pub(super) fn retain_initializers(
    input: ResolvedOwnerLoweringInputV1<'_>,
    locals: &BTreeMap<SourceNodeSiteV1, Box<[BindingRefV1]>>,
) -> Result<
    BTreeMap<crate::mir::resolved_semantics::SourceBindingSiteV1, LocalInitializerSourceV1>,
    String,
> {
    let mut result = BTreeMap::new();
    for row in input.core().expression_source().initializers() {
        if let crate::mir::resolved_semantics::SourceBindingSiteV1::Local { statement, ordinal } =
            row.declaration_site()
        {
            if !input.reaches_source_site_v1(statement.node()) {
                continue;
            }
            if locals
                .get(statement.node())
                .and_then(|rows| rows.get(*ordinal as usize))
                != Some(&row.binding())
            {
                return Err(freeze("initializer-declaration-drift"));
            }
            let alias = row.initializer_site().and_then(|site| {
                let producer = crate::mir::resolved_value_profile::expression_children::value_site_v1(input, site);
                match input.core().variable_ref(&producer)? {
                    crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding) => Some(binding),
                    _ => None,
                }
            });
            let source = LocalInitializerSourceV1 { relation: row.clone(), alias };
            if result
                .insert(row.declaration_site().clone(), source)
                .is_some()
            {
                return Err(freeze("initializer-declaration-duplicate"));
            }
        }
    }
    Ok(result)
}

/// Shared Local annotation policy for source preflight and physical placement.
pub(in crate::mir) fn validate_map_local_annotation(
    annotation: Option<&str>,
) -> Result<(), String> {
    if crate::mir::type_contracts::local_slot::is_exact_numeric_local_type(annotation)
        || annotation
            .map(hakorune_runtime::typed_array_contract_spec::parse_annotation)
            .transpose()?
            .flatten()
            .is_some()
    {
        return Err(freeze("placement-map-annotation"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "map_local_tests.rs"]
mod tests;
