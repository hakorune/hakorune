//! Thin Builder adapter over the installed semantic-package port.
//!
//! Selection, exact source pairing, and exactly-once consumption stay in the
//! package. This adapter owns the selected Dynamic handoff into the canonical
//! unpublished emitter and the ordinary scoped raw lineage used for
//! compatibility lowering.

use std::{cell::RefCell, rc::Rc};

use crate::ast::{ASTNode, BoxMethodInventoryV1, DeclarationAttrs, ParamDecl};
use crate::mir::resolved_semantics::{BodyChildRoleV1, ExprChildRoleV1, SourceNodeSiteV1};
use crate::mir::{MirBuilder, ValueId};

use super::callable_declaration_catalog::{
    SameModuleCallableNamespaceV1, SelectedNormalCallableKeyV1,
};
use super::main_expansion::VerifiedMainStaticChildV1;
use super::map_read_physical_consumer::MapReadPhysicalConsumerV1;
use super::module_lifecycle::RootCallableCapturePortV1;
use super::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use super::normal_cataloged_box_method_admission::NormalCatalogedBoxMethodDraftAdmissionV1;
use super::normal_instance_constructor_demand_loan::InstanceConstructorDemandConsumptionV1;
use super::normal_instance_constructor_semantic_scope::with_constructor_semantic_scope;
use super::pinned_text_invocation_binding::PinnedTextCompileInvocationBindingRefV1;
use super::raw_invocation_source_transport::RawSourceTransportPortV1;
use super::raw_structured_child_scope::PreparedRawChildSourceV1;
use super::recursive_child_lowering::{
    RawBoxMethodChildPortV1, RawFunctionHeaderLookupPortV1, RawInvocationChildPortV1,
    RecursiveChildLoweringPortV1,
};
use crate::mir::normal_callable_semantic_package::{
    NormalCallableSemanticPackageInstallIssueV1, NormalCallableSemanticPackagePortV1,
    ResolvedCallablePhysicalSignatureLoanV1, SelectedCallableLoweringInputRefV1,
};

#[path = "normal_callable_semantic_loan_port/cataloged_instance_scope.rs"]
mod cataloged_instance_scope;
#[path = "normal_callable_semantic_loan_port/main_root.rs"]
mod main_root;
#[path = "normal_callable_semantic_loan_port/source_scope.rs"]
mod source_scope;
use source_scope::with_selected_source_scope;

pub(super) struct NormalCallableSemanticPackagePortAdapterV1<
    'package,
    'loan,
    'port,
    'collector,
    'target,
> {
    inner: &'loan mut RawInvocationChildPortV1<'port, 'collector>,
    package: NormalCallableSemanticPackagePortV1<'package>,
    target_binding: Option<PinnedTextCompileInvocationBindingRefV1<'target>>,
    constructor_demand: InstanceConstructorDemandConsumptionV1,
    map_read_consumer: Option<Rc<RefCell<MapReadPhysicalConsumerV1>>>,
    qualified_main_relation: Option<
        crate::mir::normal_callable_semantic_package::VerifiedQualifiedReceiverCatalogRelationV1,
    >,
}

impl<'package, 'loan, 'port, 'collector, 'target>
    NormalCallableSemanticPackagePortAdapterV1<'package, 'loan, 'port, 'collector, 'target>
{
    pub(super) fn new(
        inner: &'loan mut RawInvocationChildPortV1<'port, 'collector>,
        package: NormalCallableSemanticPackagePortV1<'package>,
        target_binding: Option<PinnedTextCompileInvocationBindingRefV1<'target>>,
        constructor_manifest: Option<super::normal_instance_constructor_admission::VerifiedInstanceConstructorPhysicalDemandManifestV1>,
    ) -> Result<Self, String> {
        let map_read_consumer = {
            let facts = package.map_read_facts_snapshot();
            if facts.is_empty() {
                None
            } else {
                let consumer = Rc::new(RefCell::new(MapReadPhysicalConsumerV1::new(facts)));
                inner.install_map_read_consumer(Rc::clone(&consumer))?;
                Some(consumer)
            }
        };
        Ok(Self {
            inner,
            package,
            target_binding,
            constructor_demand: InstanceConstructorDemandConsumptionV1::new(constructor_manifest),
            map_read_consumer,
            qualified_main_relation: None,
        })
    }

    pub(super) fn install_app_main_qualified_receiver_relation(&mut self) -> Result<(), String> {
        self.qualified_main_relation = self
            .package
            .take_app_main_qualified_receiver_catalog()
            .map_err(|error| {
                format!("[freeze:contract][mir/main-qualified-static-target/{error}]")
            })?;
        Ok(())
    }

    pub(super) fn complete(mut self) -> Result<(), String> {
        if let Some(consumer) = self.map_read_consumer.take() {
            consumer.borrow().finish()?;
            self.inner.clear_map_read_consumer();
        }
        self.constructor_demand
            .complete()
            .map_err(|error| error.to_string())?;
        if let Some(relation) = self.qualified_main_relation.as_ref() {
            relation.finish_empty().map_err(|error| error.to_string())?;
        }
        self.package.complete().map_err(package_issue)
    }
}

fn package_issue(error: NormalCallableSemanticPackageInstallIssueV1) -> String {
    format!("[freeze:contract][mir/callable-semantic-package/port] {error:?}")
}

fn validate_selected_cataloged_input(
    input: &crate::mir::normal_callable_semantic_package::SelectedCatalogedCallableLoweringInputV1<
        '_,
    >,
) -> Result<(), String> {
    input.with_selected_and_admission(|selected, admitted| {
        let expected = SelectedNormalCallableKeyV1::Cataloged(admitted.source_key().clone());
        if selected.selected_key() == &expected {
            Ok(())
        } else {
            Err(package_issue(
                NormalCallableSemanticPackageInstallIssueV1::CatalogedAdmissionMismatch,
            ))
        }
    })
}

fn validate_selected_signature_loan(
    input: &crate::mir::normal_callable_semantic_package::SelectedCatalogedCallableLoweringInputV1<
        '_,
    >,
    signature: &ResolvedCallablePhysicalSignatureLoanV1<'_>,
) -> Result<(), String> {
    input.with_selected_and_admission(|selected, admission| {
        validate_selected_signature_loan_parts(selected, admission, signature)
    })
}

fn validate_selected_signature_loan_parts(
    selected: &SelectedCallableLoweringInputRefV1<'_>,
    admission: &NormalCatalogedBoxMethodDraftAdmissionV1,
    signature: &ResolvedCallablePhysicalSignatureLoanV1<'_>,
) -> Result<(), String> {
    let key = admission.source_key();
    let expected_receiver_lane_count = match key.namespace() {
        SameModuleCallableNamespaceV1::FreeFunction => 0,
        SameModuleCallableNamespaceV1::StaticBoxMethod => 0,
        SameModuleCallableNamespaceV1::InstanceBoxMethod
        | SameModuleCallableNamespaceV1::BirthConstructor => 1,
    };
    if signature.owner() != selected.source().owner()
        || !signature
            .identity()
            .same_as(selected.source_identity().identity())
        || signature.source_logical_arity() != key.arity()
        || signature.receiver_lane_count() != expected_receiver_lane_count
    {
        return Err(package_issue(
            NormalCallableSemanticPackageInstallIssueV1::PhysicalSignatureMismatch,
        ));
    }
    Ok(())
}

impl RecursiveChildLoweringPortV1
    for NormalCallableSemanticPackagePortAdapterV1<'_, '_, '_, '_, '_>
{
    fn record_draft_point(&self, point: Option<(crate::mir::BasicBlockId, usize)>) -> Result<(), String> {
        self.inner.record_draft_point(point)
    }

    fn record_statement_boundary(&self, previous: Option<SourceNodeSiteV1>, next: Option<SourceNodeSiteV1>, point: (crate::mir::BasicBlockId, usize)) -> Result<(), String> {
        self.inner.record_statement_boundary(previous, next, point)
    }

    // A covered Script root's statements arrive here under the callable
    // state, so its checked Print is the same as a declared body's.
    fn prepare_checked_bool_condition_v1(&mut self) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1>>, String> {
        self.inner.prepare_checked_bool_condition_v1()
    }
    fn lower_checked_bool_condition_v1(&mut self, builder: &mut MirBuilder,
        frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1>, condition: Self::ExpressionInput,
    ) -> Result<super::ordinary_new_admission::selected::bool_condition::LoweredBoolConditionV1, String> {
        self.inner.lower_checked_bool_condition_v1(builder, frame, condition)
    }
    fn prepare_if_state_observer_v1(&mut self, builder: &MirBuilder)
        -> Result<Option<Box<dyn super::if_form::IfFormPhysicalObserverV1>>, String> {
        self.inner.prepare_if_state_observer_v1(builder)
    }
    fn prepare_checked_print_expression_v1(&mut self) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1>>, String> {
        self.inner.prepare_checked_print_expression_v1()
    }
    fn lower_checked_print_value_v1(&mut self, builder: &mut MirBuilder,
        frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1>,
    ) -> Result<ValueId, String> {
        self.inner.lower_checked_print_value_v1(builder, frame)
    }

    type BodyInput = Vec<ASTNode>;
    type StatementInput = ASTNode;
    type ExpressionInput = ASTNode;

    fn lower_body(
        &mut self,
        builder: &mut MirBuilder,
        input: Vec<ASTNode>,
    ) -> Result<Option<ValueId>, String> {
        self.inner.lower_body(builder, input)
    }

    fn lower_body_for_effects_v1(
        &mut self, builder: &mut MirBuilder, input: Self::BodyInput,
    ) -> Result<(), String> {
        self.inner.lower_body_for_effects_v1(builder, input)
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
    ) -> Result<Option<ValueId>, String> {
        self.inner.lower_statement(builder, input)
    }

    fn lower_expression(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
    ) -> Result<ValueId, String> {
        self.inner.lower_expression(builder, input)
    }

    fn lower_me_expression_v1(&mut self, builder: &mut MirBuilder) -> Result<ValueId, String> {
        self.inner.lower_me_expression_v1(builder)
    }

    fn prepare_expression_child_source_v1(
        &self,
        parent: &ASTNode,
        role: ExprChildRoleV1,
    ) -> Result<PreparedRawChildSourceV1, String> {
        self.inner.prepare_expression_child_source_v1(parent, role)
    }

    fn prepare_body_child_source_v1(
        &self,
        parent: &ASTNode,
        role: BodyChildRoleV1,
    ) -> Result<PreparedRawChildSourceV1, String> {
        self.inner.prepare_body_child_source_v1(parent, role)
    }

    fn prepare_body_statement_source_v1(
        &self,
        statement: &ASTNode,
        index: usize,
    ) -> Result<PreparedRawChildSourceV1, String> {
        self.inner
            .prepare_body_statement_source_v1(statement, index)
    }

    fn with_prepared_child_source_v1<R>(
        &mut self,
        prepared: PreparedRawChildSourceV1,
        execute: impl FnOnce(&mut Self) -> R,
    ) -> R {
        match prepared {
            PreparedRawChildSourceV1::Preserve => execute(self),
            PreparedRawChildSourceV1::Exact(source) => {
                let parent = self.inner.active_source.replace(source);
                let result = execute(self);
                self.inner.active_source = parent;
                result
            }
        }
    }

    fn try_lower_map_read_method_call_v1(
        &mut self,
        builder: &mut MirBuilder,
        receiver: &ASTNode,
        method: &str,
        arguments: &[ASTNode],
        receiver_source: PreparedRawChildSourceV1,
    ) -> Result<Option<ValueId>, String> {
        self.inner.try_lower_map_read_method_call_v1(
            builder,
            receiver,
            method,
            arguments,
            receiver_source,
        )
    }
}

impl RawBoxMethodChildPortV1 for NormalCallableSemanticPackagePortAdapterV1<'_, '_, '_, '_, '_> {
    fn lower_static_main_box(
        &mut self,
        builder: &mut MirBuilder,
        box_name: String,
        methods: BoxMethodInventoryV1,
    ) -> Result<Option<ValueId>, String> {
        self.inner.lower_static_main_box(builder, box_name, methods)
    }

    fn lower_nested_box_method(
        &mut self,
        builder: &mut MirBuilder,
        input: super::nested_box_method_source::NestedBoxMethodLoweringInputV1,
    ) -> Result<(), String> {
        self.inner.lower_nested_box_method(builder, input)
    }
}

impl RawFunctionHeaderLookupPortV1
    for NormalCallableSemanticPackagePortAdapterV1<'_, '_, '_, '_, '_>
{
    fn with_function_headers<R>(
        &mut self,
        observe: impl for<'headers> FnOnce(
            Option<&'headers dyn super::function_signature_lookup::FunctionSignatureLookupV1>,
        ) -> R,
    ) -> R {
        self.inner.with_function_headers(observe)
    }
}

#[path = "normal_callable_semantic_loan_port/root_capture.rs"]
mod root_capture;

#[cfg(test)]
#[path = "normal_callable_semantic_loan_port/map_dependency_tests.rs"]
mod map_dependency_tests;
