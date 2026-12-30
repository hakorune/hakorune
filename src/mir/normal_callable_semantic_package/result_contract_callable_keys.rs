//! Correspondence from completed source declarations to callable consumers.
use super::*;

use crate::mir::resolved_semantics::home_new_prefix::{
    TerminalReturnedSourceV1, TerminalValueReturnV1,
};

pub(super) fn complete_value_exits_v1(
    completion: &VerifiedFunctionCompletionV1,
    relations: &BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
    mut valid: impl FnMut(&TerminalValueReturnV1) -> bool,
) -> bool {
    complete_exits_v1(completion, relations, |row| {
        matches!(row, TerminalRelationV1::Value(value) if valid(value))
    })
}

fn complete_exits_v1(
    completion: &VerifiedFunctionCompletionV1,
    relations: &BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
    mut valid: impl FnMut(&TerminalRelationV1) -> bool,
) -> bool {
    let exits = completion.explicit_sites();
    let unique: std::collections::BTreeSet<_> = exits.iter().collect();
    completion.returns_value()
        && completion.implicit_body_end().is_none()
        && !exits.is_empty()
        && unique.len() == exits.len() && relations.len() == exits.len()
        && exits.iter().all(|site| {
            relations.get(site).is_some_and(|row| {
                row.owner() == completion.owner() && row.return_site() == site && valid(row)
            })
        })
}

/// What every exit of an owned Dynamic carrier result proves. The two facts
/// are separate authorities: handing a call's carrier on is not a value range.
#[derive(Debug, Clone, Copy)]
pub(in crate::mir::normal_callable_semantic_package) struct CarrierExitsV1 {
    /// Each exit hands on a call's carrier through its exact source loan.
    pub(super) forwards: bool,
    /// Each exit acquires a value within Text, I64, Bool or null.
    pub(super) finite: bool,
}

/// The one walk of a carrier result's exits. `None`: not an owned carrier.
pub(in crate::mir::normal_callable_semantic_package) fn owned_carrier_exits_v1(
    completion: &VerifiedFunctionCompletionV1,
    relations: &BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
) -> Option<CarrierExitsV1> {
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1;
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;
    if completion.function_exit_contract().declared_result() != &DeclaredFunctionResultContractV1::Unannotated {
        return None;
    }
    let mut exits = CarrierExitsV1 { forwards: true, finite: true };
    complete_value_exits_v1(completion, relations, |value| {
        let TerminalReturnedSourceV1::DynamicExpression { source, .. } = value.returned() else {
            return false;
        };
        use crate::mir::callable_result_representation::NormalReturnValueV1 as Normal;
        let class = match source.scalar_carrier_return_v1() {
            Some(Normal::I64) => ExpressionValueClassV1::I64,
            Some(Normal::Bool) => ExpressionValueClassV1::Bool,
            Some(Normal::Null) => ExpressionValueClassV1::Null,
            Some(_) => return false,
            None => ExpressionValueClassV1::Dynamic,
        };
        exits.forwards &= class == ExpressionValueClassV1::Dynamic
            && source.calls().iter().any(|call| {
                call.site().owner() == value.owner()
                    && call.site().site() == value.value_site()
                    && (matches!(call.result_source(), Some(LocalCallResultSourceV1::Ordinary(loan))
                        if loan.is_completed_static_carrier_v1())
                        || (call.dynamic_invocation_source_v1().is_some()
                            && call.dynamic_invocation_result_lifecycle_v1().is_some()))
            });
        exits.finite &= source.materializes_dynamic_root_v1();
        expression_return_source_v1(value, source, class)
    })
    .then_some(exits)
}

pub(in crate::mir::normal_callable_semantic_package) fn return_site_class(
    relation: &TerminalRelationV1,
) -> Option<Class> {
    match relation {
        TerminalRelationV1::Call(row) => Some(scalar_source_class(row.scalar_kind())),
        TerminalRelationV1::Value(row) => match row.returned() {
            TerminalReturnedSourceV1::Construction(_) => Some(Class::Handle),
            TerminalReturnedSourceV1::Home { binding, acquisition }
                if binding.owner() == row.owner() && acquisition.owner() == row.owner() =>
                    Some(Class::Handle),
            TerminalReturnedSourceV1::MapLiteral(_) | TerminalReturnedSourceV1::MapLocal(_) => {
                Some(Class::Map)
            }
            _ => None,
        },
        _ => relation.scalar_class().map(scalar_source_class),
    }
}

fn scalar_source_class(kind: crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind) -> Class {
    use crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind;
    match kind {
        SourceScalarKind::Integer => Class::I64,
        SourceScalarKind::Bool => Class::Bool,
    }
}

impl CallableResultContractRefV1<'_> {
    pub(super) fn issue_result_class_v1(
        &self,
        scalar_results: Option<&BorrowedResultCohortV1>,
        source: Option<(&OrdinaryNewResultClassClaimsV1, &CanonicalSameModuleCallableKeyV1)>,
        body: &crate::mir::resolved_semantics::VerifiedResolvedBodyShapeInventoryV1,
        carrier: Option<CarrierExitsV1>,
    ) -> Option<Class> {
        if self.result.is_none()
            && scalar_results.and_then(|results| results.original_return_source_v1(&self.owner).ok().flatten())
                .is_some_and(|original| original.matches_unit_completion_v1(self.completion))
        {
            return Some(Class::Unit);
        }
        if self.proves_complete_text_result_v1() {
            return Some(Class::Text);
        }
        if self.proves_nullable_text_result_v1() {
            return Some(Class::Dynamic);
        }
        if carrier.is_some() {
            return Some(Class::OwnedDynamic);
        }
        let mut result = None;
        if complete_exits_v1(self.completion, self.terminal_relations, |exit| {
            let Some(kind) = return_site_class(exit) else { return false; };
            *result.get_or_insert(kind) == kind
        }) {
            return result;
        }
        if self.proves_nullable_object_result_v1(source, body) {
            return Some(Class::Nullable);
        }
        // A prefix may prevent retaining a lifecycle relation for an exit.
        // The complete source proof still applies if every retained row agrees.
        let i64_kind = Class::I64;
        (self.completion.returns_value()
            && (self.result == Some(ExactTrivialScalarAbiV1::I64)
                || self.is_unannotated_result_v1() && scalar_results.is_some_and(|results|
                    results.proves_i64_completion_v1(self.completion)))
            && self.terminal_relations.values().all(|exit| return_site_class(exit) == Some(i64_kind)))
            .then_some(i64_kind)
    }

    fn proves_nullable_object_result_v1(
        &self,
        source: Option<(&OrdinaryNewResultClassClaimsV1, &CanonicalSameModuleCallableKeyV1)>,
        body: &crate::mir::resolved_semantics::VerifiedResolvedBodyShapeInventoryV1,
    ) -> bool {
        use crate::mir::resolved_semantics::BodyStatementShapeV1;
        let Some((facts, key)) = source else { return false; };
        if !matches!(facts.get(key), Some(OrdinaryNewResultClassV1::NullableObject(_))) {
            return false;
        }
        let Some(origins) = facts.outcomes(key) else { return false; };
        let statements = self.completion.explicit_sites();
        self.result.is_none()
            && self.completion.owner() == self.owner
            && self.completion.returns_value()
            && self.completion.implicit_body_end().is_none()
            && !statements.is_empty()
            && statements.len() == origins.len()
            && statements.iter().all(|site| {
                body.statements().iter().any(|row| {
                    matches!(row, BodyStatementShapeV1::Return { site: statement, value: Some(value), .. }
                        if statement == site
                            && origins.iter().filter(|origin| origin.site().owner() == self.owner
                                && origin.site().site() == value).count() == 1)
                })
            })
    }

    /// Dynamic provider admission uses every original Normal exit, including
    /// source-unannotated methods. The witness proves a transport, not a type.
    pub(crate) fn has_complete_i64_result_v1(&self) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind;
        self.declared_result_agrees_with_i64_source()
            && self.completion.owner() == self.owner
            && complete_exits_v1(self.completion, self.terminal_relations, |row| {
                row.scalar_class() == Some(SourceScalarKind::Integer)
            })
    }
}

impl VerifiedCallableResultContractCohortV1 {
    pub(crate) fn declared_instance_keys_v1(&self) -> &[CanonicalSameModuleCallableKeyV1] {
        self.completed_context
            .as_ref()
            .map_or(&[], |(selected, _)| selected.declared_instance_keys())
    }

    pub(crate) fn dynamic_dispatch_parameters_v1(
        &self,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<Vec<u32>> {
        let (selected, parameters) = self.completed_context.as_ref()?;
        let selected_key = SelectedNormalCallableKeyV1::Cataloged(key.clone());
        let batch_slot = selected.batch_slot(&selected_key)?;
        let declaration = parameters
            .iter()
            .find(|parameter| parameter.batch_slot == batch_slot)?;
        declaration
            .parameters
            .iter()
            .map(|parameter| parameter.dynamic_dispatch_wire_kind_v1())
            .collect()
    }

    /// Resolve an already-selected catalog key to its invocation-local owner.
    /// This is a correspondence lookup for physical caller attribution; it
    /// does not issue or reconstruct a source key.
    pub(crate) fn owner_for_canonical_key(
        &self,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<FunctionOwnerIdV1> {
        let (selected, _) = self.completed_context.as_ref()?;
        let selected_key = SelectedNormalCallableKeyV1::Cataloged(key.clone());
        let batch_slot = selected.batch_slot(&selected_key)?;
        self.row(batch_slot).map(|row| row.owner())
    }
}

/// Before completion, the direct-call lane needs an original Map literal at
/// every return. A later verified Map result may also return a Map local.
pub(in crate::mir::normal_callable_semantic_package) fn has_map_literal_exits_v1(
    batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
) -> bool {
    use crate::mir::resolved_semantics::BodyExpressionShapeV1;

    let mut declarations = batch
        .declarations()
        .filter(|declaration| declaration.owner() == owner);
    let Some(declaration) = declarations.next() else {
        return false;
    };
    if declarations.next().is_some() {
        return false;
    }
    let body = declaration.body_shape();
    if !body
        .expressions()
        .iter()
        .any(|expression| matches!(expression, BodyExpressionShapeV1::MapLiteral { .. }))
    {
        return false;
    }
    batch
        .with_lowering_input(declaration.batch_slot(), |input| {
            let Some(shape) = input.body_shape() else {
                return false;
            };
            let Some(value_sites) =
                crate::mir::normal_callable_semantic_package::ordinary_new_coseal::verified_value_return_sites(input, shape)
            else {
                return false;
            };
            !value_sites.is_empty()
                && value_sites.iter().all(|site| {
                    matches!(
                        body.expression_shape(site),
                        Some(BodyExpressionShapeV1::MapLiteral { .. })
                    )
                })
        })
        .unwrap_or(false)
}
