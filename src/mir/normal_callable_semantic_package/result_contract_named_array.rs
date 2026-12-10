//! Named Array caller correspondence for a completed package.
use super::*;

impl VerifiedCallableResultContractCohortV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn retain_named_array_emissions(
        mut self,
        rows: Box<[super::super::EmittedNamedArrayRequirementV1]>,
        ledger: &super::super::OrdinaryNewClaimLedgerV1,
    ) -> Result<Self, super::super::NormalCallableSemanticPackageInstallIssueV1> {
        for row in &rows {
            let key = SelectedNormalCallableKeyV1::Cataloged(row.caller().clone());
            let agrees = match self.completed_result(&key) {
                Some(contract) => contract.owner() == row.owner(),
                None if matches!(row, super::super::EmittedNamedArrayRequirementV1::OwnedHolder(_)) => {
                    self.corroborates_root_array_caller_v1(ledger, row.owner(), row.caller())
                        .map_err(|issue| super::super::NormalCallableSemanticPackageInstallIssueV1::CoreMethodSource(issue.into()))?
                }
                None => false,
            };
            if !agrees {
                return Err(
                    super::super::NormalCallableSemanticPackageInstallIssueV1::CoreMethodSource(
                        "named-array-completed-owner-mismatch".into(),
                    ),
                );
            }
        }
        self.named_array_emissions = rows;
        Ok(self)
    }

    /// Root correspondence borrows the original package context; it never
    /// supplies a selected-child result contract or physical completion.
    pub(in crate::mir::normal_callable_semantic_package) fn corroborates_root_array_caller_v1(
        &self, ledger: &super::super::OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1,
        caller: &CanonicalSameModuleCallableKeyV1,
    ) -> Result<bool, String> {
        let (selected, contracts) = self.completed_context.as_ref()
            .ok_or("[freeze:contract][named-array/completed-context-missing]")?;
        Ok(ledger.checked_root_array_holder_caller_v1(owner, selected, contracts)? == Some(caller))
    }

    pub(crate) fn named_array_emissions(&self) -> &[super::super::EmittedNamedArrayRequirementV1] {
        &self.named_array_emissions
    }

    pub(crate) fn take_named_array_emissions(
        &mut self,
    ) -> Box<[super::super::EmittedNamedArrayRequirementV1]> {
        std::mem::take(&mut self.named_array_emissions)
    }
}
