use super::super::super::super::physical_boundary::FinishedBindings;
use super::*;

impl RootLifecyclePrefixBindingGroupV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_recorded(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        self.validate_recorded_in_context(
            CallValidationContextV1::Lowering(ledger),
            function,
            finishing,
        )
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_recorded_in_context(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        self.validate_group_v2(context, function, finishing, true)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_group_v2(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
        validate_children: bool,
    ) -> Result<(), String> {
        let coordinates = if self.projected { finishing } else { None };
        // The original list is checked before the affine move. Finalized
        // consumes its independent path proof and checks new rebound lists.
        let check_record = |validate: &dyn Fn() -> Result<(), String>| {
            if self.projected || !context.is_finalized() {
                validate()
            } else {
                Ok(())
            }
        };
        if let Some(home) = self.text_residence_v1() {
            context
                .ledger()
                .validate_text_residence_home_v1(&home, context)?;
        } else if let Some(home) = self.dynamic_carrier_residence_v1() {
            context.ledger().validate_dynamic_carrier_residence_home_v1(&home, context)?;
        }
        match &self.proof {
            PrefixPhysicalProofV1::SharedInitializer(packet) => {
                packet.validate_shared_v1(context.ledger(), function, finishing)
            }
            PrefixPhysicalProofV1::Loop(packet) => packet.validate_completion_v2(
                context,
                function,
                self.bindings(),
                coordinates,
                finishing,
                validate_children,
            ),
            PrefixPhysicalProofV1::EvaluatedBinding(EvaluatedBindingProjectionV1::Rebind(
                packet,
            )) => {
                if self.projected {
                    packet.validate_recorded(&self.bindings, coordinates)?;
                }
                packet
                    .validate_paths(context, function, finishing)
                    .map(drop)
            }
            PrefixPhysicalProofV1::EvaluatedBinding(EvaluatedBindingProjectionV1::Initializer(
                packet,
            )) => {
                if self.projected {
                    packet.validate_recorded(&self.bindings, coordinates)?;
                }
                packet
                    .validate_paths(context, function, finishing)
                    .map(drop)
            }
            PrefixPhysicalProofV1::BorrowedFieldWrite(packet) => {
                check_record(&|| packet.validate_recorded(&self.bindings, coordinates))?;
                packet.validate_paths(context, function, finishing)
            }
            PrefixPhysicalProofV1::Call(Some(packet)) => {
                check_record(&|| packet.validate_recorded_projected(&self.bindings, coordinates))?;
                packet
                    .validate_expression_arguments_with_cancellation_v1(
                        context,
                        function,
                        finishing,
                        &self.bindings,
                        coordinates,
                        None,
                        None,
                        &[],
                    )
                    .map(drop)
            }
            PrefixPhysicalProofV1::Call(None) => Ok(()),
            PrefixPhysicalProofV1::FieldMapInstall(packet) => {
                check_record(&|| packet.validate_recorded(&self.bindings, coordinates))?;
                packet.validate_paths(context, function, finishing)
            }
            PrefixPhysicalProofV1::StoredMapGet(packet) => {
                check_record(&|| packet.validate_recorded(&self.bindings, coordinates))?;
                packet.validate_paths(context, function, finishing)
            }
            PrefixPhysicalProofV1::DirectScalar(packet) => {
                packet.validate(context, function, finishing, &self.bindings, coordinates)
            }
            PrefixPhysicalProofV1::BoolCondition(packet) => {
                packet.validate_recorded(&self.bindings, context, function, coordinates, finishing)
            }
            PrefixPhysicalProofV1::PrintExpression(packet) => {
                check_record(&|| packet.validate_recorded(&self.bindings, coordinates))?;
                packet
                    .validate_paths_in_context(context, function, finishing)
                    .map(drop)
            }
            PrefixPhysicalProofV1::FieldArrayAppend(packet) => {
                check_record(&|| packet.validate_recorded(self.bindings(), coordinates))?;
                packet.validate_paths(context, function, finishing)
            }
            PrefixPhysicalProofV1::OwnedArrayAppend(packet) => {
                check_record(&|| packet.validate_recorded(&self.bindings, coordinates))?;
                packet.validate_paths_in_context(context, function, finishing)
            }
        }
    }
}
