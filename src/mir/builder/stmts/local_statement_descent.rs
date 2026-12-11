//! Disconnected associated-input boundary for Local initializers.
//!
//! This box owns only one borrowed Local syntax observation, the existing
//! declaration preflight, ordered initializer demand, and one completion
//! through the existing from-values owner. Typed-array and record construction
//! remain behind explicit hooks so a later located port can require exact
//! inactive-subtree proof before using those direct legacy routes.

use crate::ast::ASTNode;
use crate::mir::builder::raw_structured_child_scope::{
    PreparedRawChildSourceV1, RawStructuredChildScopePortV1,
};
use crate::mir::resolved_semantics::{
    ExprChildRoleV1, ResolvedInitializerRelationV1, SourceBindingSiteV1, SourceNodeSiteV1,
};
use crate::mir::{MirBuilder, ValueId};
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use super::super::ordinary_new_admission::selected::initializer_expression::PendingInitializerExpressionV1;

use super::super::recursive_child_lowering::{
    drive_legacy_expression_v1, RawAstChildLoweringPortV1, RecursiveChildLoweringPortV1,
};
use super::variable_stmt::{
    observe_preflighted_local_statement, preflight_exact_numeric_local_initializers,
};

pub(in crate::mir::builder) struct RawLegacyLocalInputV1 {
    statement: ASTNode,
    initializer_observer: Option<LocalInitializerObservationSinkV1>,
    annotation_source: LocalAnnotationSourceV1,
    selected_initializers: Vec<PendingInitializerExpressionV1>,
}

// This is an input provenance choice, not a second semantic issuer.
enum LocalAnnotationSourceV1 {
    RawCompatibility,
    Script {
        relation: ResolvedInitializerRelationV1,
        array_recipe: Option<
            super::super::collection_literals::array_emission::control::ArrayLocalEmissionInput,
        >,
    },
}

#[derive(Debug, Clone)]
pub(in crate::mir::builder) struct LocalInitializerObservationV1 {
    pub(in crate::mir::builder) ordinal: u32,
    pub(in crate::mir::builder) source: PreparedRawChildSourceV1,
    pub(in crate::mir::builder) value: ValueId,
    pub(in crate::mir::builder) array:
        Option<super::super::collection_literals::array_emission::ArrayLiteralEmission>,
}

pub(in crate::mir::builder) type LocalInitializerObservationSinkV1 =
    Rc<RefCell<Vec<LocalInitializerObservationV1>>>;

impl RawLegacyLocalInputV1 {
    pub(in crate::mir::builder) const fn new(statement: ASTNode) -> Self {
        Self {
            statement,
            initializer_observer: None,
            annotation_source: LocalAnnotationSourceV1::RawCompatibility,
            selected_initializers: Vec::new(),
        }
    }

    pub(in crate::mir::builder) fn from_script_relation(
        statement: ASTNode,
        relation: ResolvedInitializerRelationV1,
        active_site: &SourceNodeSiteV1,
        initializer_source: Option<&PreparedRawChildSourceV1>,
        array_recipe: Option<
            super::super::collection_literals::array_emission::control::ArrayLocalEmissionInput,
        >,
    ) -> Result<Self, String> {
        let drift = || "[freeze:contract][script-lexical/local-source-drift]".to_owned();
        let SourceBindingSiteV1::Local {
            statement: declared_site,
            ordinal: 0,
        } = relation.declaration_site()
        else {
            return Err(drift());
        };
        let ASTNode::Local {
            variables,
            initial_values,
            declared_type_names,
            ..
        } = &statement
        else {
            return Err(drift());
        };
        if declared_site.node() != active_site
            || variables.len() != 1
            || initial_values.len() != 1
            || declared_type_names.len() > 1
            || declared_type_names.first().and_then(Option::as_deref)
                != relation.declared_type_name()
            || initial_values[0].is_some() != relation.initializer_site().is_some()
        {
            return Err(drift());
        }
        match (relation.initializer_site(), initializer_source) {
            (None, None) => {}
            (Some(site), Some(PreparedRawChildSourceV1::Exact(context)))
                if context.site() == Some(site.node()) => {}
            _ => return Err(drift()),
        }
        Ok(Self {
            annotation_source: LocalAnnotationSourceV1::Script { relation, array_recipe },
            ..Self::new(statement)
        })
    }

    pub(in crate::mir::builder) const fn statement(&self) -> &ASTNode {
        &self.statement
    }

    pub(in crate::mir::builder) fn observe_into(
        mut self,
        sink: LocalInitializerObservationSinkV1,
    ) -> Self {
        self.initializer_observer = Some(sink);
        self
    }

    fn observe_initializer(
        &self,
        ordinal: usize,
        source: PreparedRawChildSourceV1,
        value: ValueId,
        array: Option<super::super::collection_literals::array_emission::ArrayLiteralEmission>,
    ) -> Result<(), String> {
        let Some(observer) = self.initializer_observer.as_ref() else {
            return Ok(());
        };
        let ordinal = u32::try_from(ordinal).map_err(|_| {
            "[freeze:contract][local-descent/initializer-ordinal-overflow]".to_owned()
        })?;
        observer.borrow_mut().push(LocalInitializerObservationV1 {
            ordinal,
            source,
            value,
            array,
        });
        Ok(())
    }
}

pub(in crate::mir::builder) struct LocalStatementSyntaxViewV1<'input> {
    variables: &'input [String],
    initial_values: &'input [Option<Box<ASTNode>>],
    declared_type_names: Cow<'input, [Option<String>]>,
}

impl<'input> LocalStatementSyntaxViewV1<'input> {
    pub(in crate::mir::builder) const fn new(
        variables: &'input [String],
        initial_values: &'input [Option<Box<ASTNode>>],
        declared_type_names: &'input [Option<String>],
    ) -> Self {
        Self {
            variables,
            initial_values,
            declared_type_names: Cow::Borrowed(declared_type_names),
        }
    }

    pub(in crate::mir::builder) const fn variables(&self) -> &'input [String] {
        self.variables
    }

    pub(in crate::mir::builder) const fn initial_values(&self) -> &'input [Option<Box<ASTNode>>] {
        self.initial_values
    }

    pub(in crate::mir::builder) fn declared_type_names(&self) -> &[Option<String>] {
        &self.declared_type_names
    }
}

pub(in crate::mir::builder) trait LocalStatementDescentPortV1:
    RecursiveChildLoweringPortV1
{
    type LocalInput;

    fn local_syntax<'input>(
        &self,
        input: &'input Self::LocalInput,
    ) -> Result<LocalStatementSyntaxViewV1<'input>, String>;

    fn lower_ordinary_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
    ) -> Result<ValueId, String>;

    fn take_checked_initializers(&mut self, _input: &mut Self::LocalInput) -> Vec<PendingInitializerExpressionV1> { Vec::new() }

    fn lower_typed_array_literal_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
    ) -> Result<(ValueId, String), String>;

    fn lower_record_constructor_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
        class: &str,
    ) -> Result<ValueId, String>;
}

impl<Port> LocalStatementDescentPortV1 for Port
where
    Port: RawAstChildLoweringPortV1,
{
    type LocalInput = RawLegacyLocalInputV1;

    fn local_syntax<'input>(
        &self,
        input: &'input Self::LocalInput,
    ) -> Result<LocalStatementSyntaxViewV1<'input>, String> {
        let ASTNode::Local {
            variables,
            initial_values,
            declared_type_names,
            ..
        } = input.statement()
        else {
            return Err("[freeze:contract][local-descent/raw-input-requires-local]".to_owned());
        };
        let mut syntax =
            LocalStatementSyntaxViewV1::new(variables, initial_values, declared_type_names);
        if let LocalAnnotationSourceV1::Script { relation, .. } = &input.annotation_source {
            syntax.declared_type_names =
                Cow::Owned(vec![relation.declared_type_name().map(str::to_owned)]);
        }
        Ok(syntax)
    }

    fn take_checked_initializers(&mut self, input: &mut Self::LocalInput) -> Vec<PendingInitializerExpressionV1> {
        std::mem::take(&mut input.selected_initializers)
    }

    fn lower_ordinary_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
    ) -> Result<ValueId, String> {
        let index = local_initializer_index(index)?;
        let source = self.prepare_expression_child_source_v1(
            input.statement(),
            ExprChildRoleV1::LocalInitializer(index),
        )?;
        let observation_source = source.clone();
        if let Some(emission) = self.lower_checked_local_initializer_v1(builder, &source, input.statement(), index)? {
            let value = emission.value();
            take_initializer(input, index as usize)?;
            input.observe_initializer(index as usize, observation_source, value, None)?;
            input.selected_initializers.push(emission);
            return Ok(value);
        }
        let initializer = take_initializer(input, index as usize)?;
        let mut scoped = RawStructuredChildScopePortV1::new(self, vec![source], Vec::new());
        let value = drive_legacy_expression_v1(builder, &mut scoped, initializer)?;
        scoped.complete_exact_demands_v1()?;
        input.observe_initializer(index as usize, observation_source, value, None)?;
        Ok(value)
    }

    fn lower_typed_array_literal_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
    ) -> Result<(ValueId, String), String> {
        let initializer = initializer_at(input.statement(), index)?;
        let ASTNode::ArrayLiteral { elements, .. } = initializer else {
            return Err("[freeze:contract][raw-local/typed-array-shape-drift]".to_owned());
        };
        let initializer_source = self.prepare_expression_child_source_v1(
            input.statement(),
            ExprChildRoleV1::LocalInitializer(local_initializer_index(index)?),
        )?;
        let observation_source = initializer_source.clone();
        let sources = prepare_nested_expression_sources(
            &initializer_source,
            initializer,
            elements.len(),
            ExprChildRoleV1::ArrayElement,
        )?;
        let ASTNode::ArrayLiteral { elements, .. } = take_initializer(input, index)? else {
            unreachable!("typed-array shape checked before taking initializer")
        };
        let mut scoped = RawStructuredChildScopePortV1::new(self, sources, Vec::new());
        let array_recipe = match &mut input.annotation_source {
            LocalAnnotationSourceV1::RawCompatibility => None,
            LocalAnnotationSourceV1::Script {
                relation,
                array_recipe,
            } => {
                let recipe = array_recipe.take().ok_or_else(|| {
                    "[freeze:contract][script-array/selected-recipe-missing]".to_owned()
                })?;
                if recipe.recipe.relation() != relation {
                    return Err("[freeze:contract][script-array/selected-recipe-drift]".into());
                }
                Some(recipe)
            }
        };
        let (value, contract, emission) = match array_recipe {
            Some(input) => {
                let (value, contract, emission) =
                    super::super::collection_literals::array_emission::control::emit_literal(
                        builder,
                        &mut scoped,
                        elements,
                        input,
                    )?;
                (value, contract, Some(emission))
            }
            None => {
                let (value, contract) =
                    builder.build_typed_array_literal_with_port_v1(&mut scoped, elements)?;
                (value, contract, None)
            }
        };
        scoped.complete_exact_demands_v1()?;
        input.observe_initializer(index, observation_source, value, emission)?;
        Ok((value, contract))
    }

    fn lower_record_constructor_initializer(
        &mut self,
        builder: &mut MirBuilder,
        input: &mut Self::LocalInput,
        index: usize,
        class: &str,
    ) -> Result<ValueId, String> {
        let initializer = initializer_at(input.statement(), index)?;
        let ASTNode::New { arguments, .. } = initializer else {
            return Err("[freeze:contract][raw-local/record-shape-drift]".to_owned());
        };
        let initializer_source = self.prepare_expression_child_source_v1(
            input.statement(),
            ExprChildRoleV1::LocalInitializer(local_initializer_index(index)?),
        )?;
        let observation_source = initializer_source.clone();
        let sources = prepare_nested_expression_sources(
            &initializer_source,
            initializer,
            arguments.len(),
            ExprChildRoleV1::CallArgument,
        )?;
        let ASTNode::New { arguments, .. } = take_initializer(input, index)? else {
            unreachable!("record shape checked before taking initializer")
        };
        let mut scoped = RawStructuredChildScopePortV1::new(self, sources, Vec::new());
        let value = builder.build_record_constructor_value_with_port_v1(
            &mut scoped,
            class.to_string(),
            arguments,
        )?;
        scoped.complete_exact_demands_v1()?;
        input.observe_initializer(index, observation_source, value, None)?;
        Ok(value)
    }
}

fn take_initializer(input: &mut RawLegacyLocalInputV1, index: usize) -> Result<ASTNode, String> {
    let ASTNode::Local { initial_values, .. } = &mut input.statement else {
        return Err("[freeze:contract][local-descent/input-requires-local]".to_owned());
    };
    initial_values
        .get_mut(index)
        .and_then(Option::take)
        .map(|value| *value)
        .ok_or_else(|| format!("[local-statement-descent/raw-initializer-missing] index={index}"))
}

fn initializer_at(statement: &ASTNode, index: usize) -> Result<&ASTNode, String> {
    let ASTNode::Local { initial_values, .. } = statement else {
        return Err("[freeze:contract][local-descent/input-requires-local]".to_owned());
    };
    initial_values
        .get(index)
        .and_then(Option::as_deref)
        .ok_or_else(|| format!("[local-statement-descent/raw-initializer-missing] index={index}"))
}

fn local_initializer_index(index: usize) -> Result<u32, String> {
    u32::try_from(index)
        .map_err(|_| "[freeze:contract][raw-local/initializer-index-overflow]".to_owned())
}

fn prepare_nested_expression_sources(
    initializer_source: &crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    initializer: &ASTNode,
    len: usize,
    role: impl Fn(u32) -> ExprChildRoleV1,
) -> Result<Vec<crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1>, String>
{
    (0..len)
        .map(|index| {
            let index = u32::try_from(index).map_err(|_| {
                "[freeze:contract][raw-local/nested-child-index-overflow]".to_owned()
            })?;
            initializer_source.expression_child(initializer, role(index))
        })
        .collect()
}

pub(in crate::mir::builder) fn drive_local_statement_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: Port::LocalInput,
) -> Result<ValueId, String>
where
    Port: LocalStatementDescentPortV1,
{
    drive_local_statement_with_placement_v1(builder, port, input, |_, _| {
        Ok(super::variable_stmt::LocalValuePlacement::Copy)
    })
    .map(|receipt| receipt.result)
}

pub(in crate::mir::builder) struct CompletedLocalStatementV1 {
    result: ValueId,
    bindings: Box<[CompletedLocalBindingV1]>,
    selected_initializers: Vec<PendingInitializerExpressionV1>,
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::mir::builder) struct CompletedLocalBindingV1 {
    ordinal: u32,
    initializer: ValueId,
    local: ValueId,
    materialization: Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
}

impl CompletedLocalBindingV1 {
    pub(in crate::mir::builder) const fn new(
        ordinal: u32,
        initializer: ValueId,
        local: ValueId,
    ) -> Self {
        Self {
            ordinal,
            initializer,
            local,
            materialization: None,
        }
    }

    pub(in crate::mir::builder) const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub(in crate::mir::builder) const fn initializer(&self) -> ValueId {
        self.initializer
    }

    pub(in crate::mir::builder) const fn local(&self) -> ValueId {
        self.local
    }

    pub(in crate::mir::builder) fn with_materialization(
        mut self,
        materialization: Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
    ) -> Result<Self, String> {
        if materialization.as_ref().is_some_and(|(_, instruction)| {
            local_initializer_operands(instruction) != Some((self.initializer, self.local))
        }) {
            return Err("[freeze:contract][local-descent/materialization-receipt-drift]".into());
        }
        self.materialization = materialization;
        Ok(self)
    }

    pub(in crate::mir::builder) fn materialization(
        &self,
    ) -> Option<&(crate::mir::BasicBlockId, crate::mir::MirInstruction)> {
        self.materialization.as_ref()
    }

    pub(in crate::mir::builder) fn copy(
        &self,
    ) -> Option<&(crate::mir::BasicBlockId, crate::mir::MirInstruction)> {
        self.materialization()
            .filter(|(_, instruction)| matches!(instruction, crate::mir::MirInstruction::Copy { .. }))
    }
}

/// A checked numeric initialization relates the input and the newly defined
/// value just like a Copy, while retaining the original slot write instruction.
pub(in crate::mir::builder) fn local_initializer_operands(
    instruction: &crate::mir::MirInstruction,
) -> Option<(ValueId, ValueId)> {
    match instruction {
        crate::mir::MirInstruction::Copy { src, dst }
        | crate::mir::MirInstruction::LocalContractWrite {
            src,
            dst,
            write_kind: crate::mir::function::LocalContractWriteKind::Init,
            ..
        } => Some((*src, *dst)),
        _ => None,
    }
}

impl CompletedLocalStatementV1 {
    #[cfg(test)]
    pub(in crate::mir::builder) fn from_parts(
        result: ValueId,
        bindings: Vec<CompletedLocalBindingV1>,
    ) -> Self {
        Self {
            result,
            bindings: bindings.into_boxed_slice(),
            selected_initializers: Vec::new(),
        }
    }


    pub(in crate::mir::builder) fn take_checked_initializers(&mut self) -> Vec<PendingInitializerExpressionV1> {
        std::mem::take(&mut self.selected_initializers)
    }

    pub(in crate::mir::builder) const fn result(&self) -> ValueId {
        self.result
    }

    pub(in crate::mir::builder) fn bindings(&self) -> &[CompletedLocalBindingV1] {
        &self.bindings
    }
}

pub(in crate::mir::builder) fn drive_local_statement_with_placement_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    mut input: Port::LocalInput,
    mut placement: impl FnMut(
        usize,
        ValueId,
    ) -> Result<super::variable_stmt::LocalValuePlacement, String>,
) -> Result<CompletedLocalStatementV1, String>
where
    Port: LocalStatementDescentPortV1,
{
    let (variables, initial_values, declared_type_names) = {
        let syntax = port.local_syntax(&input)?;
        preflight_exact_numeric_local_initializers(
            syntax.variables(),
            syntax.initial_values(),
            syntax.declared_type_names(),
        )?;
        observe_preflighted_local_statement(syntax.variables(), syntax.initial_values());
        (
            syntax.variables().to_vec(),
            syntax.initial_values().to_vec(),
            syntax.declared_type_names().to_vec(),
        )
    };

    let mut evaluated_values = Vec::with_capacity(variables.len());
    let mut preclaimed_arrays = Vec::with_capacity(variables.len());
    for index in 0..variables.len() {
        let typed_spec = declared_type_names
            .get(index)
            .and_then(|value| value.as_deref())
            .map(hakorune_runtime::typed_array_contract_spec::parse_annotation)
            .transpose()?
            .flatten();
        let initializer = initial_values.get(index).and_then(|value| value.as_deref());
        let mut preclaimed = None;
        let value = match initializer {
            Some(ASTNode::ArrayLiteral { elements: _, .. }) if typed_spec.is_some() => {
                let (value, contract_id) =
                    port.lower_typed_array_literal_initializer(builder, &mut input, index)?;
                preclaimed = Some((contract_id, typed_spec.expect("guarded typed spec")));
                value
            }
            Some(ASTNode::New {
                class,
                arguments: _,
                ..
            }) if builder.is_record_constructor_class(class) => {
                let class = class.clone();
                port.lower_record_constructor_initializer(builder, &mut input, index, &class)?
            }
            Some(_) => port.lower_ordinary_initializer(builder, &mut input, index)?,
            None => crate::mir::builder::emission::constant::emit_null(builder)?,
        };
        evaluated_values.push(value);
        preclaimed_arrays.push(preclaimed);
    }

    let selected_initializers = port.take_checked_initializers(&mut input);
    let mut seen = std::collections::BTreeSet::new();
    for emission in &selected_initializers {
        if !seen.insert(emission.ordinal()) || evaluated_values.get(emission.ordinal() as usize) != Some(&emission.value()) {
            return Err("[freeze:contract][initializer-expression/local-ordinal-value]".into());
        }
    }
    let placements = evaluated_values.iter().enumerate().map(|(index, value)| {
        match selected_initializers.iter().find(|emission| emission.ordinal() as usize == index) {
            Some(emission) => emission.placement(*value), None => placement(index, *value),
        }
    }).collect::<Result<Vec<_>, _>>()?;
    let mut values = Vec::with_capacity(variables.len());
    let result = super::variable_stmt::build_local_statement_from_values_with_types_and_preclaims_with_receipt_v1(
        builder,
        variables,
        evaluated_values,
        declared_type_names,
        preclaimed_arrays,
        &mut values,
        &placements,
    )?;
    Ok(CompletedLocalStatementV1 {
        result,
        bindings: values.into_boxed_slice(),
        selected_initializers,
    })
}
