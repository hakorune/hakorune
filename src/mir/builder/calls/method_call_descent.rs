//! Behavior-neutral associated-input MethodCall child boundary.
//!
//! This module owns only the syntax/input port and the reusable receiver and
//! argument descent primitives. Route selection, special syntax preflight,
//! emission, effects, result publication, location, and ledger policy remain
//! outside this box. The port is stack-scoped and is never stored in Builder.

use crate::ast::ASTNode;
use crate::mir::{MirBuilder, ValueId};

use super::super::raw_structured_child_scope::PreparedRawChildSourceV1;
use super::super::recursive_child_lowering::DirectCallDispositionPortV1;
use super::super::recursive_child_lowering::{
    drive_legacy_expression_v1, drive_legacy_statement_v1, RawAstChildLoweringPortV1,
};
use super::call_argument_descent::{
    drive_call_arguments_v1, drive_call_arguments_with_expected_sites_v1, lower_call_argument_v1,
    CallArgumentDescentPortV1,
};
use crate::mir::resolved_semantics::SourceExprSiteV1;

pub(in crate::mir::builder) struct MethodCallSyntaxViewV1<'input> {
    receiver: &'input ASTNode,
    method: &'input str,
    arguments: &'input [ASTNode],
}

impl<'input> MethodCallSyntaxViewV1<'input> {
    pub(in crate::mir::builder) const fn new(
        receiver: &'input ASTNode,
        method: &'input str,
        arguments: &'input [ASTNode],
    ) -> Self {
        Self {
            receiver,
            method,
            arguments,
        }
    }

    pub(in crate::mir::builder) const fn receiver(&self) -> &'input ASTNode {
        self.receiver
    }

    pub(in crate::mir::builder) const fn method(&self) -> &'input str {
        self.method
    }

    pub(in crate::mir::builder) const fn arguments(&self) -> &'input [ASTNode] {
        self.arguments
    }
}

pub(in crate::mir::builder) enum CatalogHelperChildV1 {
    Statement(ASTNode),
    Expression(ASTNode),
}

pub(in crate::mir::builder) trait MethodCallDescentPortV1:
    CallArgumentDescentPortV1
{
    type MethodCallInput;

    fn method_call_syntax<'input>(
        &self,
        input: &'input Self::MethodCallInput,
    ) -> Result<MethodCallSyntaxViewV1<'input>, String>;

    fn receiver_expression_input(
        &self,
        input: &Self::MethodCallInput,
    ) -> Result<Self::ExpressionInput, String>;

    fn with_receiver_expression_source_v1<R>(
        &mut self,
        _input: &Self::MethodCallInput,
        execute: impl FnOnce(&mut Self) -> R,
    ) -> R {
        execute(self)
    }

    fn call_arguments_input<'input>(
        &self,
        input: &'input Self::MethodCallInput,
    ) -> Result<&'input Self::ArgumentsInput, String>;

    fn lower_catalog_helper_child(
        &mut self,
        _builder: &mut MirBuilder,
        _child: CatalogHelperChildV1,
    ) -> Result<ValueId, String> {
        Err("[method-call-descent/catalog-helper-child-unsupported]".to_string())
    }
}

pub(in crate::mir::builder) fn lower_method_call_argument_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::MethodCallInput,
    index: usize,
) -> Result<ValueId, String>
where
    Port: MethodCallDescentPortV1,
{
    let arguments = port.call_arguments_input(input)?;
    lower_call_argument_v1(builder, port, arguments, index)
}

pub(in crate::mir::builder) fn lower_method_call_receiver_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::MethodCallInput,
) -> Result<ValueId, String>
where
    Port: MethodCallDescentPortV1,
{
    let receiver = port.receiver_expression_input(input)?;
    port.with_receiver_expression_source_v1(input, |port| {
        drive_legacy_expression_v1(builder, port, receiver)
    })
}

pub(in crate::mir::builder) fn lower_method_call_arguments_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::MethodCallInput,
) -> Result<Vec<ValueId>, String>
where
    Port: MethodCallDescentPortV1,
{
    let arguments = port.call_arguments_input(input)?;
    drive_call_arguments_v1(builder, port, arguments)
}

/// Stack-scoped argument capability consumed by route handlers after their
/// syntax/preflight decisions. It carries no route, result, or terminal
/// authority; it only selects full ARG0 or one indexed E0 descent.
pub(in crate::mir::builder) trait MethodCallArgumentDescentV1 {
    fn lower_all(&mut self, builder: &mut MirBuilder) -> Result<Vec<ValueId>, String>;

    fn lower_index(&mut self, builder: &mut MirBuilder, index: usize) -> Result<ValueId, String>;

    fn lower_catalog_helper_child(
        &mut self,
        builder: &mut MirBuilder,
        child: CatalogHelperChildV1,
    ) -> Result<ValueId, String>;
}

pub(in crate::mir::builder) struct AssociatedMethodCallArgumentsV1<'port, 'input, Port>
where
    Port: MethodCallDescentPortV1,
{
    port: &'port mut Port,
    input: &'input Port::MethodCallInput,
}

impl<'port, 'input, Port> AssociatedMethodCallArgumentsV1<'port, 'input, Port>
where
    Port: MethodCallDescentPortV1,
{
    pub(in crate::mir::builder) const fn new(
        port: &'port mut Port,
        input: &'input Port::MethodCallInput,
    ) -> Self {
        Self { port, input }
    }

    pub(in crate::mir::builder) fn terminal_port(&mut self) -> &mut Port {
        self.port
    }

    pub(in crate::mir::builder) fn try_emit_static_execution_v1(
        &mut self, builder: &mut MirBuilder, owner: &str, method: &str, arity: usize,
    ) -> Result<Option<ValueId>, String>
    where Port: DirectCallDispositionPortV1 + super::super::static_result_publication_ingress::StaticResultPublicationIngressPortV1 {
        use super::super::static_result_publication_ingress::StaticResultPublicationIngressV1 as Ingress;
        use crate::mir::callable_result_representation::StaticCallResultPublicationTakeV1 as Publication;
        let Some(mut row) = self.port.take_optional_static_execution_row_v1()? else { return Ok(None) };
        let original = row.static_source_v1().ok_or("[freeze:contract][static-execution/origin-missing]")?;
        if original.target().owner() != owner || original.target().name() != method
            || original.target().arity() as usize != arity || row.lifecycle_emission().is_err() {
            return Err("[freeze:contract][static-execution/target-drift]".into());
        }
        let publication = self.port.take_static_result_publication_ingress_v1(
            builder.comp_ctx.callable_declaration_catalog().ok(), owner, method, arity,
        ).map_err(|error| error.to_string())?;
        let publication = match publication {
            Ingress::Selected(handoff) => Publication::Selected(handoff),
            Ingress::TargetOnly(target) => Publication::TargetOnly(target),
            Ingress::Unavailable | Ingress::NoExactStaticTarget => return Err("[freeze:contract][static-execution/publication-unavailable]".into()),
        };
        row.retain_static_publication_v1(publication)?;
        let sites = row.argument_sites().to_vec();
        let source = self.port.static_execution_argument_source_v1(&row)?;
        let arguments = self.port.call_arguments_input(self.input)?;
        let completed = drive_call_arguments_with_expected_sites_v1(builder, self.port, arguments, &sites, Some(&source))?;
        let (row, values) = completed.bind_row(row)?;
        self.port.emit_local_lifecycle_call_v1(builder, row, values)?
            .map(Some).ok_or_else(|| "[freeze:contract][static-execution/consumer-missing]".into())
    }

    pub(in crate::mir::builder) fn lower_all_observed_with_expected_sites(
        &mut self, builder: &mut MirBuilder, expected_sites: &[SourceExprSiteV1],
        original: Option<&crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>,
    ) -> Result<super::call_argument_descent::CompletedDirectCallArgumentsV1, String>
    where Port: DirectCallDispositionPortV1 {
        let arguments = self.port.call_arguments_input(self.input)?;
        drive_call_arguments_with_expected_sites_v1(builder, self.port, arguments, expected_sites, original)
    }

    pub(in crate::mir::builder) fn lower_all_with_expected_sites(
        &mut self,
        builder: &mut MirBuilder,
        expected_sites: &[SourceExprSiteV1],
    ) -> Result<Vec<ValueId>, String>
    where
        Port: DirectCallDispositionPortV1,
    {
        self.lower_all_observed_with_expected_sites(builder, expected_sites, None).map(|completed| completed.into_values())
    }
}

impl<Port> MethodCallArgumentDescentV1 for AssociatedMethodCallArgumentsV1<'_, '_, Port>
where
    Port: MethodCallDescentPortV1,
{
    fn lower_all(&mut self, builder: &mut MirBuilder) -> Result<Vec<ValueId>, String> {
        lower_method_call_arguments_v1(builder, self.port, self.input)
    }

    fn lower_index(&mut self, builder: &mut MirBuilder, index: usize) -> Result<ValueId, String> {
        lower_method_call_argument_v1(builder, self.port, self.input, index)
    }

    fn lower_catalog_helper_child(
        &mut self,
        builder: &mut MirBuilder,
        child: CatalogHelperChildV1,
    ) -> Result<ValueId, String> {
        self.port.lower_catalog_helper_child(builder, child)
    }
}

pub(in crate::mir::builder) struct RawLegacyMethodCallInputV1 {
    receiver: ASTNode,
    method: String,
    arguments: Vec<ASTNode>,
    receiver_source: Option<PreparedRawChildSourceV1>,
}

impl RawLegacyMethodCallInputV1 {
    pub(in crate::mir::builder) fn with_receiver_source(
        receiver: ASTNode,
        method: String,
        arguments: Vec<ASTNode>,
        receiver_source: PreparedRawChildSourceV1,
    ) -> Self {
        Self {
            receiver,
            method,
            arguments,
            receiver_source: Some(receiver_source),
        }
    }
}

impl<Port> MethodCallDescentPortV1 for Port
where
    Port: RawAstChildLoweringPortV1,
{
    type MethodCallInput = RawLegacyMethodCallInputV1;

    fn method_call_syntax<'input>(
        &self,
        input: &'input Self::MethodCallInput,
    ) -> Result<MethodCallSyntaxViewV1<'input>, String> {
        Ok(MethodCallSyntaxViewV1::new(
            &input.receiver,
            &input.method,
            &input.arguments,
        ))
    }

    fn receiver_expression_input(
        &self,
        input: &Self::MethodCallInput,
    ) -> Result<Self::ExpressionInput, String> {
        Ok(input.receiver.clone())
    }

    fn with_receiver_expression_source_v1<R>(
        &mut self,
        input: &Self::MethodCallInput,
        execute: impl FnOnce(&mut Self) -> R,
    ) -> R {
        match input.receiver_source.clone() {
            Some(source) => self.with_prepared_child_source_v1(source, execute),
            None => execute(self),
        }
    }

    fn call_arguments_input<'input>(
        &self,
        input: &'input Self::MethodCallInput,
    ) -> Result<&'input Self::ArgumentsInput, String> {
        Ok(&input.arguments)
    }

    fn lower_catalog_helper_child(
        &mut self,
        builder: &mut MirBuilder,
        child: CatalogHelperChildV1,
    ) -> Result<ValueId, String> {
        match child {
            CatalogHelperChildV1::Statement(statement) => {
                drive_legacy_statement_v1(builder, self, statement)?
                    .ok_or("[freeze:contract][method-call/statement-value-missing]".into())
            }
            CatalogHelperChildV1::Expression(expression) => {
                drive_legacy_expression_v1(builder, self, expression)
            }
        }
    }
}

#[cfg(test)]
mod test_fixtures {
    use super::*;

    impl RawLegacyMethodCallInputV1 {
        pub(in crate::mir::builder) fn new(
            receiver: ASTNode,
            method: String,
            arguments: Vec<ASTNode>,
        ) -> Self {
            Self {
                receiver,
                method,
                arguments,
                receiver_source: None,
            }
        }
    }
}
