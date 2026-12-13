use std::{cell::Cell, collections::BTreeMap};

use crate::mir::builder::CanonicalSameModuleCallableKeyV1;
use crate::mir::core_method_result_kind::{
    lookup_core_method_result_row_v2, CoreMethodResultKindV1,
};
use crate::mir::resolved_semantics::SourceExprSiteV1;
use crate::mir::source_call_target::{
    VerifiedSourceStaticCallTargetCatalogV1, VerifiedSourceStaticCallTargetV1,
};
use crate::mir::source_core_receiver::SourceCoreReceiverFactV1;

use super::call_row::VerifiedCallableResultCallSiteV1;
use super::call_substitution::{scalar_requirements, substitute_required_arguments};
use super::expression_proof::I64ExpressionFactV1;
use super::{
    CallableResultCatalogErrorV1, CallableResultUnavailableReasonV1,
    VerifiedCallableResultDispositionV1, VerifiedCallableResultRepresentationV1,
};

#[derive(Clone, Copy, Default)]
pub(super) struct StaticResultDependenciesV1 {
    pub(super) pending: bool,
    pub(super) unavailable: bool,
}

/// Compose one caller's exact source call sites and observe unresolved results.
pub(super) struct CallProofContextV1<'target, 'catalog, 'rows> {
    caller: &'catalog CanonicalSameModuleCallableKeyV1,
    targets: &'target VerifiedSourceStaticCallTargetCatalogV1<'catalog>,
    result_rows:
        &'rows BTreeMap<CanonicalSameModuleCallableKeyV1, VerifiedCallableResultDispositionV1>,
    source_value_classes: &'rows BTreeMap<CanonicalSameModuleCallableKeyV1, super::CallableSourceValueClassV1>,
    static_dependencies: Cell<StaticResultDependenciesV1>,
}

impl<'target, 'catalog, 'rows> CallProofContextV1<'target, 'catalog, 'rows> {
    pub(super) const fn new(
        caller: &'catalog CanonicalSameModuleCallableKeyV1,
        targets: &'target VerifiedSourceStaticCallTargetCatalogV1<'catalog>,
        result_rows: &'rows BTreeMap<
            CanonicalSameModuleCallableKeyV1,
            VerifiedCallableResultDispositionV1,
        >,
        source_value_classes: &'rows BTreeMap<CanonicalSameModuleCallableKeyV1, super::CallableSourceValueClassV1>,
    ) -> Self {
        Self {
            caller,
            targets,
            result_rows,
            source_value_classes,
            static_dependencies: Cell::new(StaticResultDependenciesV1 {
                pending: false,
                unavailable: false,
            }),
        }
    }

    pub(super) fn prove_method_call(
        &self,
        site: SourceExprSiteV1,
        method: &str,
        arguments: &[I64ExpressionFactV1],
        receiver_fact: Option<SourceCoreReceiverFactV1>,
        receiver_pending: bool,
    ) -> Result<CallProofOutcomeV1<'target>, CallableResultCatalogErrorV1> {
        if let Some(source_target) = self.source_target(&site) {
            let target = source_target.target();
            let disposition = self.result_rows.get(target);
            let mut dependencies = self.static_dependencies.get();
            dependencies.unavailable |= target == self.caller
                || matches!(
                    disposition,
                    Some(VerifiedCallableResultDispositionV1::Unavailable(_))
                );
            dependencies.pending |= disposition.is_none();
            self.static_dependencies.set(dependencies);
            let Some(disposition) = disposition else {
                return Ok(CallProofOutcomeV1 {
                    fact: match self.source_value_classes.get(target) {
                        Some(class) => I64ExpressionFactV1::PendingDependency.with_source_value_class(class.clone()),
                        None => I64ExpressionFactV1::PendingDependency,
                    },
                    row: None,
                });
            };
            return Ok(match disposition {
                VerifiedCallableResultDispositionV1::ExactI64 {
                    required_i64_arguments,
                }
                | VerifiedCallableResultDispositionV1::ExactBool {
                    required_i64_arguments,
                } => {
                    // R12/R13: one scalar call composition; only the result kind differs.
                    let representation = disposition
                        .representation()
                        .expect("a scalar disposition has a representation");
                    let fact = substitute_required_arguments(required_i64_arguments, arguments);
                    let fact = match (&representation, fact) {
                        (
                            VerifiedCallableResultRepresentationV1::ExactBool,
                            I64ExpressionFactV1::Exact(requirements),
                        ) => I64ExpressionFactV1::ExactBool(requirements),
                        (_, fact) => fact,
                    };
                    let row = scalar_requirements(&fact).map(|requirements| {
                        VerifiedCallableResultCallSiteV1::same_module_static(
                            source_target,
                            representation,
                            required_i64_arguments.clone(),
                            requirements
                                .iter()
                                .copied()
                                .collect::<Vec<_>>()
                                .into_boxed_slice(),
                        )
                    });
                    CallProofOutcomeV1 { fact, row }
                }
                VerifiedCallableResultDispositionV1::ExactString => CallProofOutcomeV1 {
                    fact: I64ExpressionFactV1::ExactString,
                    row: Some(VerifiedCallableResultCallSiteV1::same_module_static(
                        source_target,
                        VerifiedCallableResultRepresentationV1::ExactString,
                        Box::new([]),
                        Box::new([]),
                    )),
                },
                VerifiedCallableResultDispositionV1::NullableText(_) => CallProofOutcomeV1 {
                    // The result can travel as a carrier. It proves neither
                    // exact Text nor literal null at the caller's own exit.
                    fact: I64ExpressionFactV1::Unknown(
                        CallableResultUnavailableReasonV1::StaticCallResultUnavailable,
                    ),
                    row: Some(VerifiedCallableResultCallSiteV1::same_module_static(
                        source_target,
                        VerifiedCallableResultRepresentationV1::NullableText,
                        Box::new([]),
                        Box::new([]),
                    )),
                },
                VerifiedCallableResultDispositionV1::ExactNominalBox { box_name, nullable, required_i64_arguments } => {
                    use super::CallableSourceValueClassV1 as Value;
                    let value = match self.source_value_classes.get(target) {
                        Some(Value::Null) if *nullable => Value::Null,
                        _ if *nullable => Value::NullableNominalBox(box_name.clone()),
                        _ => Value::NominalBox(box_name.clone()),
                    };
                    match substitute_required_arguments(required_i64_arguments, arguments) {
                        I64ExpressionFactV1::Exact(requirements) => CallProofOutcomeV1 {
                            row: Some(VerifiedCallableResultCallSiteV1::same_module_static(
                                source_target,
                                VerifiedCallableResultRepresentationV1::ExactNominalBox {
                                    box_name: box_name.clone(),
                                    nullable: *nullable,
                                },
                                required_i64_arguments.clone(),
                                requirements.iter().copied().collect::<Vec<_>>().into_boxed_slice(),
                            )),
                            fact: {
                                let fact = I64ExpressionFactV1::ExactNominalBox(box_name.clone(), requirements);
                                if *nullable { fact.with_source_value_class(value) } else { fact }
                            },
                        },
                        fact => CallProofOutcomeV1 { fact: fact.with_source_value_class(value), row: None },
                    }
                }
                VerifiedCallableResultDispositionV1::Unavailable(reason) => {
                    let fact = if *reason == CallableResultUnavailableReasonV1::RecursiveDependency
                    {
                        I64ExpressionFactV1::Unknown(
                            CallableResultUnavailableReasonV1::RecursiveDependency,
                        )
                    } else {
                        I64ExpressionFactV1::Unknown(
                            CallableResultUnavailableReasonV1::StaticCallResultUnavailable,
                        )
                    };
                    let fact = match self.source_value_classes.get(target) {
                        Some(class) => fact.with_source_value_class(class.clone()),
                        None => fact,
                    };
                    CallProofOutcomeV1 { fact, row: None }
                }
            });
        }

        // A local receiver whose source call is not solved yet may later
        // acquire String evidence. Do not seal a permanent rejection early.
        if receiver_fact.is_none() && receiver_pending {
            return Ok(CallProofOutcomeV1 {
                fact: I64ExpressionFactV1::PendingDependency,
                row: None,
            });
        }
        self.prove_core_string_method(receiver_fact, method, arguments)
    }

    pub(super) fn static_dependencies_v1(&self) -> StaticResultDependenciesV1 {
        self.static_dependencies.get()
    }

    fn source_target(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&'target VerifiedSourceStaticCallTargetV1> {
        self.targets.target(self.caller, site)
    }

    fn prove_core_string_method(
        &self,
        receiver_fact: Option<SourceCoreReceiverFactV1>,
        method: &str,
        arguments: &[I64ExpressionFactV1],
    ) -> Result<CallProofOutcomeV1<'target>, CallableResultCatalogErrorV1> {
        let Some(receiver_fact) = receiver_fact else {
            return Ok(CallProofOutcomeV1::unavailable_target());
        };
        let arity = u32::try_from(arguments.len()).map_err(|_| {
            CallableResultCatalogErrorV1::CallArityOverflow {
                caller: self.caller.clone(),
                arity: arguments.len(),
            }
        })?;
        let Some(contract) = lookup_core_method_result_row_v2("StringBox", method, arity) else {
            return Ok(CallProofOutcomeV1::unavailable_target());
        };
        Ok(match contract.result_kind {
            CoreMethodResultKindV1::I64Value => CallProofOutcomeV1 {
                fact: I64ExpressionFactV1::exact_empty(),
                row: Some(VerifiedCallableResultCallSiteV1::core_string_method(
                    receiver_fact,
                    contract,
                )),
            },
            CoreMethodResultKindV1::StringValue => CallProofOutcomeV1 {
                fact: I64ExpressionFactV1::ExactString,
                row: Some(VerifiedCallableResultCallSiteV1::core_string_method(
                    receiver_fact,
                    contract,
                )),
            },
            CoreMethodResultKindV1::BoolValue | CoreMethodResultKindV1::NoValue => {
                CallProofOutcomeV1 {
                    fact: I64ExpressionFactV1::KnownNonI64,
                    row: None,
                }
            }
            CoreMethodResultKindV1::Dynamic => CallProofOutcomeV1 {
                fact: I64ExpressionFactV1::Unknown(
                    CallableResultUnavailableReasonV1::CoreMethodResultUnavailable,
                ),
                row: None,
            },
        })
    }
}

pub(super) struct CallProofOutcomeV1<'target> {
    pub(super) fact: I64ExpressionFactV1,
    pub(super) row: Option<VerifiedCallableResultCallSiteV1<'target>>,
}

impl CallProofOutcomeV1<'_> {
    fn unavailable_target() -> Self {
        Self {
            fact: I64ExpressionFactV1::Unknown(
                CallableResultUnavailableReasonV1::StaticCallTargetAuthorityUnavailable,
            ),
            row: None,
        }
    }
}
