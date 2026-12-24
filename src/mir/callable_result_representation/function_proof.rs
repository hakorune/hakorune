use std::collections::{BTreeMap, BTreeSet};

use crate::ast::ASTNode;
use crate::mir::builder::{
    CanonicalSameModuleCallableKeyV1, VerifiedSameModuleCallableDeclarationV1,
};
use crate::mir::exact_trivial_scalar_abi::{DeclaredResultKindV1, ExactTrivialScalarAbiV1};
use crate::mir::resolved_control_flow::DeclaredFunctionResultContractV1;
use crate::mir::resolved_semantics::{
    BodyChildRoleV1, ExprChildRoleV1, SourceBindingSiteV1, SourceNodeSiteV1, SourcePathV1,
};
use crate::mir::source_call_target::VerifiedSourceStaticCallTargetCatalogV1;

use super::call_row::CallableResultCallRowsV1;
use super::expression_environment::ExpressionEnvironmentV1;
use super::expression_proof::{
    ExpressionProofContextV1, ExpressionProofV1, I64ExpressionFactV1,
};
use super::normal_return::NormalResultV1;
use super::requirements::{union_requirements, RequirementSetV1};
use crate::mir::resolved_semantics::SourceStmtSiteV1;

struct ReturnProofV1 {
    site: SourceStmtSiteV1,
    proof: ExpressionProofV1,
    explicit_null: bool,
    direct_text: bool,
}
use super::{
    CallableResultCatalogErrorV1, CallableResultUnavailableReasonV1,
    VerifiedCallableResultDispositionV1,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FunctionProofOutcomeV1 {
    Exact(RequirementSetV1),
    ExactNominalBox(String, bool, RequirementSetV1),
    ExactString,
    NullableText(super::NullableTextExitsV1),
    ExactBool(RequirementSetV1),
    Unavailable(CallableResultUnavailableReasonV1),
    PendingDependency,
}

pub(super) struct FunctionProofProductV1<'targets> {
    pub(super) outcome: FunctionProofOutcomeV1,
    pub(super) source_value_class: Option<super::CallableSourceValueClassV1>,
    pub(super) normal_abi: Option<NormalResultV1>,
    pub(super) normal_integer_branches: super::NormalIntegerBranchesV1,
    pub(super) call_rows: CallableResultCallRowsV1<'targets>,
}

#[derive(Debug)]
struct FlowV1 {
    fallthrough: Option<ExpressionEnvironmentV1>,
    breaks: Vec<ExpressionEnvironmentV1>,
    continues: Vec<ExpressionEnvironmentV1>,
}

impl FlowV1 {
    fn fallthrough(environment: ExpressionEnvironmentV1) -> Self {
        Self {
            fallthrough: Some(environment),
            breaks: Vec::new(),
            continues: Vec::new(),
        }
    }
}

/// R1: a declaration names its result kind before any body is proved.
pub(super) fn declares_bool_result(declaration: &VerifiedSameModuleCallableDeclarationV1) -> bool {
    matches!(
        declaration
            .return_type_name()
            .and_then(DeclaredResultKindV1::classify),
        Some(DeclaredResultKindV1::Scalar(ExactTrivialScalarAbiV1::Bool))
    )
}

pub(super) fn prove_function<'targets, 'catalog>(
    declaration: &'catalog VerifiedSameModuleCallableDeclarationV1,
    targets: &'targets VerifiedSourceStaticCallTargetCatalogV1<'catalog>,
    result_rows: &BTreeMap<CanonicalSameModuleCallableKeyV1, VerifiedCallableResultDispositionV1>,
    source_value_classes: &BTreeMap<
        CanonicalSameModuleCallableKeyV1,
        super::CallableSourceValueClassV1,
    >,
) -> Result<FunctionProofProductV1<'targets>, CallableResultCatalogErrorV1> {
    let key = declaration.key();
    // R1/R2: the declaration fixes the signature first. A declared `i64` keeps its early exit; a
    // declared `Bool` is proved against its body below and must come out `ExactBool`.
    use crate::mir::exact_trivial_scalar_abi::DeclaredResultKindV1 as Declared;
    let declared = match declaration.return_type_name().map(Declared::classify) {
        Some(Some(Declared::Scalar(ExactTrivialScalarAbiV1::I64))) => {
            return Ok(FunctionProofProductV1 {
                outcome: FunctionProofOutcomeV1::Exact(BTreeSet::new()),
                source_value_class: None,
                normal_abi: None,
                normal_integer_branches: BTreeMap::new(),
                call_rows: BTreeMap::new(),
            });
        }
        // A name outside the scalar and text table can only be a box: the body proof must then
        // return exactly that box (O3); the header resolves whether the name is a declared box.
        Some(None) => Some(Declared::OwnedObject),
        Some(Some(kind)) => Some(kind),
        None => None,
    };
    let declared_nominal = declaration
        .return_type_name()
        .and_then(Declared::nominal_reference);
    let body_coverage = body_proof_coverage(declaration.body());
    if body_coverage.grouped_assignment {
        return Ok(FunctionProofProductV1 {
            outcome: FunctionProofOutcomeV1::Unavailable(
                CallableResultUnavailableReasonV1::UnsupportedExpressionKind,
            ),
            source_value_class: None,
            normal_abi: None,
            normal_integer_branches: BTreeMap::new(),
            call_rows: BTreeMap::new(),
        });
    }

    let mut context = ExpressionProofContextV1::new(
        key,
        declaration,
        targets,
        result_rows,
        source_value_classes,
    )?;
    let mut returns = Vec::new();
    let mut fatal = None;
    let mut normal_integer_branches = BTreeMap::new();
    let paths = root_body_paths(declaration.body().len());
    let flow = analyze_statements(
        &mut context,
        declaration.body(),
        &paths,
        None,
        0,
        &mut returns,
        &mut normal_integer_branches,
        &mut fatal,
    )?;
    // One return proof contributes two independent facts. No second AST walk.
    let normal_abi = if declared.is_none()
        && !body_coverage.unmodeled_expression_flow
        && fatal.is_none()
        && flow.fallthrough.is_none()
    {
        let exits = returns
            .iter()
            .map(|row| (row.site.clone(), if row.direct_text {
                super::NormalReturnValueV1::TextLiteral
            } else { row.proof.normal_kind() }))
            .collect::<Vec<_>>();
        super::normal_return::combine_exits_v1(&exits)
    } else {
        None
    };
    let mut source_value_class = if fatal.is_none() && flow.fallthrough.is_none() {
        returns
            .iter()
            .try_fold(
                None,
                |current: Option<super::CallableSourceValueClassV1>, fact| {
                    let next = fact.proof.admission.source_value_class()?;
                    Some(Some(match current {
                        Some(current) => current.join(&next)?,
                        None => next,
                    }))
                },
            )
            .flatten()
    } else {
        None
    };
    let outcome = if let Some(reason) = fatal {
        FunctionProofOutcomeV1::Unavailable(reason)
    } else if flow.fallthrough.is_some() {
        FunctionProofOutcomeV1::Unavailable(CallableResultUnavailableReasonV1::MissingReturn)
    } else {
        let nullable_text = declared.is_none()
            && declaration.return_type_name().is_none()
            && key.namespace() == crate::mir::builder::SameModuleCallableNamespaceV1::StaticBoxMethod
            && !body_coverage.unmodeled_expression_flow;
        summarize_returns(&returns, nullable_text, context.call_proof.static_dependencies_v1())
    };
    use super::CallableSourceValueClassV1 as SourceClass;
    use CallableResultUnavailableReasonV1::{DeclaredResultDisagrees, KnownNonI64Return};
    use FunctionProofOutcomeV1::*;
    let exits = match &outcome {
        ExactNominalBox(class, nullable, _) => Some(Some((class.as_str(), *nullable))),
        Unavailable(KnownNonI64Return) if source_value_class == Some(SourceClass::Null) => {
            Some(None)
        }
        _ => None,
    };
    let published =
        declared_nominal
            .as_ref()
            .zip(exits)
            .and_then(|((name, allows_null), exits)| {
                DeclaredFunctionResultContractV1::match_object_result((name, *allows_null), exits)
            });
    // A nullable declared result can name a class even when no Normal
    // exit produces an object. Keep that value fact separate from the type.
    if let Some((class, true)) = published {
        if source_value_class != Some(SourceClass::Null) {
            source_value_class = Some(SourceClass::NullableNominalBox(class.into()));
        }
    }
    let outcome = match (outcome, declared, published) {
        (
            ExactNominalBox(class, _, requirements),
            Some(Declared::OwnedObject),
            Some((_, nullable)),
        ) => ExactNominalBox(class, nullable, requirements),
        (Unavailable(KnownNonI64Return), _, Some((name, true))) => {
            ExactNominalBox(name.into(), true, BTreeSet::new())
        }
        (outcome @ (Unavailable(_) | PendingDependency), _, _) | (outcome, None, _) => outcome,
        (outcome @ ExactBool(_), Some(Declared::Scalar(ExactTrivialScalarAbiV1::Bool)), _)
        | (outcome @ ExactString, Some(Declared::OwnedText), _) => outcome,
        _ => Unavailable(DeclaredResultDisagrees),
    };
    Ok(FunctionProofProductV1 {
        outcome,
        source_value_class,
        normal_abi,
        normal_integer_branches: if body_coverage.unmodeled_expression_flow {
            BTreeMap::new()
        } else {
            normal_integer_branches
        },
        call_rows: context.into_call_rows(),
    })
}

#[derive(Default)]
struct BodyProofCoverageV1 {
    grouped_assignment: bool,
    unmodeled_expression_flow: bool,
}

fn body_proof_coverage(body: &[ASTNode]) -> BodyProofCoverageV1 {
    let mut coverage = BodyProofCoverageV1::default();
    let mut worklist: Vec<_> = body.iter().collect();
    while let Some(node) = worklist.pop() {
        match node {
            ASTNode::GroupedAssignmentExpr { .. } => {
                coverage.grouped_assignment = true;
                break;
            }
            // These can rebind a reaching value or leave through an exit
            // outside the statements visited by the existing function proof.
            ASTNode::BlockExpr { prelude_stmts, .. } if !prelude_stmts.is_empty() => {
                coverage.unmodeled_expression_flow = true;
            }
            ASTNode::QMarkPropagate { .. } => coverage.unmodeled_expression_flow = true,
            _ => {}
        }
        node.for_each_child(&mut |child| worklist.push(child));
    }
    coverage
}

fn analyze_statements(
    context: &mut ExpressionProofContextV1<'_, '_, '_>,
    statements: &[ASTNode],
    paths: &[SourcePathV1],
    body_scope: Option<&SourceNodeSiteV1>,
    loop_depth: usize,
    returns: &mut Vec<ReturnProofV1>,
    normal_integer_branches: &mut super::NormalIntegerBranchesV1,
    fatal: &mut Option<CallableResultUnavailableReasonV1>,
) -> Result<FlowV1, CallableResultCatalogErrorV1> {
    debug_assert_eq!(statements.len(), paths.len());
    let mut flow = FlowV1::fallthrough(context.environment().clone());
    for (statement, path) in statements.iter().zip(paths) {
        let Some(environment) = flow.fallthrough.take() else {
            break;
        };
        context.replace_environment(environment);
        match statement {
            ASTNode::Local {
                variables,
                initial_values,
                ..
            } => {
                if variables.len() != initial_values.len() {
                    *fatal = Some(CallableResultUnavailableReasonV1::UnsupportedStatementKind);
                    break;
                }
                for (index, (name, initial)) in variables.iter().zip(initial_values).enumerate() {
                    let ordinal = index as u32;
                    let declaration = SourceBindingSiteV1::Local { statement: path.stmt(), ordinal };
                    let Some(binding) = context.declaration_binding(name, declaration) else {
                        *fatal = Some(CallableResultUnavailableReasonV1::UnboundLocal);
                        break;
                    };
                    if context.contains_binding(&binding) {
                        *fatal = Some(CallableResultUnavailableReasonV1::DuplicateLocal);
                        break;
                    }
                    let (fact, receiver_fact) = match initial {
                        Some(initial) => {
                            let initializer = expr_child_path(statement, path, ExprChildRoleV1::LocalInitializer(ordinal));
                            let receiver = context.core_receiver_fact(initial, &initializer);
                            (context.prove_expression(initial, &initializer)?, receiver)
                        }
                        None => (I64ExpressionFactV1::Unknown(
                            CallableResultUnavailableReasonV1::UnknownExpression,
                        ).into(), None),
                    };
                    context.publish_binding(binding, fact, receiver_fact);
                }
                flow.fallthrough = Some(context.environment().clone());
            }
            ASTNode::Assignment { target, value, .. } => {
                let ASTNode::Variable { name, .. } = target.as_ref() else {
                    *fatal = Some(CallableResultUnavailableReasonV1::UnsupportedAssignmentTarget);
                    break;
                };
                let target = expr_child_path(statement, path, ExprChildRoleV1::AssignmentTarget);
                let Some(binding) = context.assignment_binding(name, &target.expr())
                    .filter(|binding| context.contains_binding(binding))
                else {
                    *fatal = Some(CallableResultUnavailableReasonV1::UnboundLocal);
                    break;
                };
                let value_path = expr_child_path(statement, path, ExprChildRoleV1::AssignmentValue);
                let receiver_fact = context.core_receiver_fact(value, &value_path);
                let fact = context.prove_expression(value, &value_path)?;
                context.publish_binding(binding, fact, receiver_fact);
                flow.fallthrough = Some(context.environment().clone());
            }
            ASTNode::Return {
                value: Some(value), ..
            } => returns.push(ReturnProofV1 {
                site: path.stmt(),
                explicit_null: matches!(
                    value.as_ref(),
                    ASTNode::Literal { value: crate::ast::LiteralValue::Null, .. }
                ),
                direct_text: matches!(
                    value.as_ref(),
                    ASTNode::Literal { value: crate::ast::LiteralValue::String(_), .. }
                ),
                proof: context.prove_expression(
                    value,
                    &expr_child_path(statement, path, ExprChildRoleV1::ReturnValue),
                )?,
            }),
            ASTNode::Return { value: None, .. } => {
                returns.push(ReturnProofV1 {
                    site: path.stmt(),
                    explicit_null: false,
                    direct_text: false,
                    proof: I64ExpressionFactV1::Unknown(
                        CallableResultUnavailableReasonV1::NoValueReturn,
                    )
                    .into(),
                });
            }
            ASTNode::Program { statements, .. } => {
                let role = BodyChildRoleV1::ProgramBody;
                let scope = body_scope_site(statement, path, role);
                if scope.as_ref().and_then(|site| context.scope_bindings(site)).is_none() {
                    *fatal = Some(CallableResultUnavailableReasonV1::UnsupportedStatementKind);
                    break;
                }
                let paths = body_child_paths(statement, path, role, statements.len());
                let child = analyze_statements(
                    context, statements, &paths, scope.as_ref(), loop_depth, returns,
                    normal_integer_branches, fatal,
                )?;
                flow.fallthrough = child.fallthrough;
                flow.breaks.extend(child.breaks);
                flow.continues.extend(child.continues);
            }
            ASTNode::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                let condition_path = expr_child_path(statement, path, ExprChildRoleV1::IfCondition);
                let condition_proof = context.prove_expression(condition, &condition_path)?;
                let (on_true, on_false) = context.condition_environments(condition_proof);
                if loop_depth == 0 {
                    let branches = [
                        on_true.normal_integer_comparisons_v1(),
                        on_false.normal_integer_comparisons_v1(),
                    ];
                    // The outer If consumes its completed condition. A
                    // comparison on a short-circuit RHS does not by itself
                    // supply an SSA value across that condition's merge.
                    let common = branches[0]
                        .iter()
                        .filter(|fact| branches[1].contains(fact))
                        .cloned()
                        .collect::<Vec<_>>();
                    if !common.is_empty() {
                        normal_integer_branches.insert(path.stmt(), common);
                    }
                }
                context.replace_environment(on_true);
                let then_paths =
                    body_child_paths(statement, path, BodyChildRoleV1::IfThen, then_body.len());
                let then_flow = analyze_statements(
                    context,
                    then_body,
                    &then_paths,
                    body_scope_site(statement, path, BodyChildRoleV1::IfThen).as_ref(),
                    loop_depth,
                    returns,
                    normal_integer_branches,
                    fatal,
                )?;
                let else_flow = if let Some(else_body) = else_body {
                    context.replace_environment(on_false);
                    let else_paths =
                        body_child_paths(statement, path, BodyChildRoleV1::IfElse, else_body.len());
                    analyze_statements(
                        context,
                        else_body,
                        &else_paths,
                        body_scope_site(statement, path, BodyChildRoleV1::IfElse).as_ref(),
                        loop_depth,
                        returns,
                        normal_integer_branches,
                        fatal,
                    )?
                } else {
                    FlowV1::fallthrough(on_false)
                };
                flow.fallthrough =
                    merge_optional_environments(then_flow.fallthrough, else_flow.fallthrough);
                flow.breaks.extend(then_flow.breaks);
                flow.breaks.extend(else_flow.breaks);
                flow.continues.extend(then_flow.continues);
                flow.continues.extend(else_flow.continues);
            }
            ASTNode::Loop {
                condition, body, ..
            } => {
                if loop_depth != 0 {
                    *fatal = Some(CallableResultUnavailableReasonV1::NestedLoopUnsupported);
                    break;
                }
                let before_condition = context.environment().clone();
                let _ = context.prove_expression(
                    condition,
                    &expr_child_path(statement, path, ExprChildRoleV1::LoopCondition),
                )?;
                // The existing loop analysis joins backedges without reevaluating
                // the condition. Keep its entry facts until that reach is modeled.
                context.replace_environment(before_condition);
                let body_paths =
                    body_child_paths(statement, path, BodyChildRoleV1::LoopBody, body.len());
                let loop_flow = analyze_loop(
                    context,
                    body,
                    &body_paths,
                    body_scope_site(statement, path, BodyChildRoleV1::LoopBody).as_ref(),
                    returns,
                    normal_integer_branches,
                    fatal,
                )?;
                flow.fallthrough = loop_flow.fallthrough;
            }
            ASTNode::Break { .. } if loop_depth != 0 => {
                flow.breaks.push(context.environment().clone());
            }
            ASTNode::Continue { .. } if loop_depth != 0 => {
                flow.continues.push(context.environment().clone());
            }
            ASTNode::Print { expression, .. } => {
                let value = expr_child_path(statement, path, ExprChildRoleV1::PrintValue);
                let _ = context.prove_expression(expression, &value)?;
                flow.fallthrough = Some(context.environment().clone());
            }
            ASTNode::FunctionCall { .. }
            | ASTNode::MethodCall { .. }
            | ASTNode::GroupedAssignmentExpr { .. } => {
                let _ = context.prove_expression(statement, path)?;
                flow.fallthrough = Some(context.environment().clone());
            }
            _ => {
                *fatal = Some(CallableResultUnavailableReasonV1::UnsupportedStatementKind);
                break;
            }
        }
        if fatal.is_some() {
            break;
        }
    }
    if let Some(declarations) = body_scope.and_then(|site| context.scope_bindings(site)) {
        for environment in flow.fallthrough.iter_mut().chain(&mut flow.breaks).chain(&mut flow.continues) {
            environment.discard_scope(declarations);
        }
    }
    Ok(flow)
}

fn analyze_loop(
    context: &mut ExpressionProofContextV1<'_, '_, '_>,
    body: &[ASTNode],
    body_paths: &[SourcePathV1],
    body_scope: Option<&SourceNodeSiteV1>,
    returns: &mut Vec<ReturnProofV1>,
    normal_integer_branches: &mut super::NormalIntegerBranchesV1,
    fatal: &mut Option<CallableResultUnavailableReasonV1>,
) -> Result<FlowV1, CallableResultCatalogErrorV1> {
    let entry = context.environment().clone();
    let mut invariant = entry.clone();
    let budget = 32usize
        .saturating_add(entry.binding_count())
        .saturating_add(body.len() * 4);
    let mut final_breaks = Vec::new();

    for _ in 0..budget {
        let call_rows_before_iteration = context.call_row_state();
        let returns_before_iteration = returns.len();
        context.replace_environment(invariant.clone());
        let body_flow = analyze_statements(
            context,
            body,
            body_paths,
            body_scope,
            1,
            returns,
            normal_integer_branches,
            fatal,
        )?;
        if fatal.is_some() {
            return Ok(FlowV1 {
                fallthrough: None,
                breaks: Vec::new(),
                continues: Vec::new(),
            });
        }
        let mut backedges = body_flow.continues.clone();
        if let Some(fallthrough) = body_flow.fallthrough {
            backedges.push(fallthrough);
        }
        let mut next = entry.clone();
        for backedge in backedges {
            next = ExpressionEnvironmentV1::merge(&next, &backedge);
        }
        final_breaks = body_flow.breaks;
        if next == invariant {
            let mut exits = vec![entry.clone(), invariant.clone()];
            exits.extend(final_breaks);
            let exit = exits
                .into_iter()
                .reduce(|left, right| ExpressionEnvironmentV1::merge(&left, &right))
                .unwrap_or(entry);
            return Ok(FlowV1::fallthrough(exit));
        }
        context.restore_call_row_state(call_rows_before_iteration);
        returns.truncate(returns_before_iteration);
        invariant = next;
    }

    *fatal = Some(CallableResultUnavailableReasonV1::LoopInvariantUnavailable);
    Ok(FlowV1 {
        fallthrough: None,
        breaks: final_breaks,
        continues: Vec::new(),
    })
}

fn merge_optional_environments(
    left: Option<ExpressionEnvironmentV1>,
    right: Option<ExpressionEnvironmentV1>,
) -> Option<ExpressionEnvironmentV1> {
    match (left, right) {
        (Some(left), Some(right)) => Some(ExpressionEnvironmentV1::merge(&left, &right)),
        (Some(environment), None) | (None, Some(environment)) => Some(environment),
        (None, None) => None,
    }
}

fn summarize_returns(
    exits: &[ReturnProofV1],
    nullable_text: bool,
    static_dependencies: super::call_proof::StaticResultDependenciesV1,
) -> FunctionProofOutcomeV1 {
    let returns = || exits.iter().map(|row| &row.proof.admission);
    if exits.is_empty() {
        return FunctionProofOutcomeV1::Unavailable(
            CallableResultUnavailableReasonV1::MissingReturn,
        );
    }
    if returns().any(|fact| {
        matches!(
            fact.admission_fact(),
            I64ExpressionFactV1::PendingDependency
        )
    }) {
        return FunctionProofOutcomeV1::PendingDependency;
    }

    // Null only widens an otherwise proved nominal result; it supplies no class or input proof.
    let nullable = returns().any(|fact| {
        matches!(
            fact.source_value_class(),
            Some(
                super::CallableSourceValueClassV1::Null
                    | super::CallableSourceValueClassV1::NullableNominalBox(_)
            )
        )
    });
    let returns = returns()
        .filter(|fact| {
            !(matches!(
                fact.source_value_class(),
                Some(super::CallableSourceValueClassV1::Null)
            ) && matches!(fact.admission_fact(), I64ExpressionFactV1::KnownNonI64))
        })
        .map(|fact| fact.admission_fact().clone())
        .collect::<Vec<_>>();
    if returns.is_empty() {
        return FunctionProofOutcomeV1::Unavailable(
            CallableResultUnavailableReasonV1::KnownNonI64Return,
        );
    }
    let mut requirements = BTreeSet::new();
    let mut saw_exact = false;
    let mut saw_string = false;
    let mut saw_bool = false;
    let mut saw_non_i64 = false;
    let mut exact_box: Option<String> = None;
    for fact in returns {
        match fact {
            I64ExpressionFactV1::Exact(current) => {
                if exact_box.is_some() || saw_string || saw_bool {
                    return FunctionProofOutcomeV1::Unavailable(
                        CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
                    );
                }
                saw_exact = true;
                requirements = union_requirements(&requirements, &current);
            }
            I64ExpressionFactV1::ExactNominalBox(box_name, current) => {
                if saw_exact
                    || saw_bool
                    || saw_string
                    || exact_box
                        .as_ref()
                        .is_some_and(|existing| existing != &box_name)
                {
                    return FunctionProofOutcomeV1::Unavailable(
                        CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
                    );
                }
                requirements = union_requirements(&requirements, &current);
                exact_box = Some(box_name);
            }
            I64ExpressionFactV1::ExactString => {
                if saw_exact || saw_bool || exact_box.is_some() {
                    return FunctionProofOutcomeV1::Unavailable(
                        CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
                    );
                }
                saw_string = true;
            }
            I64ExpressionFactV1::ExactBool(current) => {
                if saw_exact || saw_string || exact_box.is_some() {
                    return FunctionProofOutcomeV1::Unavailable(
                        CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
                    );
                }
                saw_bool = true;
                requirements = union_requirements(&requirements, &current);
            }
            I64ExpressionFactV1::KnownValueClass { .. } => {
                unreachable!("return admission facts are normalized")
            }
            I64ExpressionFactV1::KnownNonI64 => saw_non_i64 = true,
            I64ExpressionFactV1::Unknown(reason) => {
                return FunctionProofOutcomeV1::Unavailable(reason);
            }
            I64ExpressionFactV1::Conflict => {
                return FunctionProofOutcomeV1::Unavailable(
                    CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
                );
            }
            I64ExpressionFactV1::PendingDependency => unreachable!("handled before reduction"),
        }
    }
    if nullable && exact_box.is_none() {
        use super::NullableTextExitV1 as Exit;
        if nullable_text && saw_string && !saw_non_i64 && !static_dependencies.unavailable {
            // Each original Normal exit must be represented, including literal null.
            let proof = exits.iter().map(|exit| {
                let kind = match exit.proof.admission.admission_fact() {
                    I64ExpressionFactV1::ExactString => Exit::Text,
                    I64ExpressionFactV1::KnownNonI64 if exit.explicit_null => Exit::Null,
                    _ => return None,
                };
                Some((exit.site.clone(), kind))
            }).collect::<Option<BTreeMap<_, _>>>();
            if let Some(proof) = proof {
                if proof.len() == exits.len() {
                    return if static_dependencies.pending {
                        FunctionProofOutcomeV1::PendingDependency
                    } else {
                        FunctionProofOutcomeV1::NullableText(proof.into())
                    };
                }
            }
        }
        return FunctionProofOutcomeV1::Unavailable(
            CallableResultUnavailableReasonV1::ConflictingReturnRepresentations,
        );
    }
    if saw_non_i64 {
        return FunctionProofOutcomeV1::Unavailable(
            if saw_exact || saw_string || saw_bool || exact_box.is_some() {
                CallableResultUnavailableReasonV1::ConflictingReturnRepresentations
            } else {
                CallableResultUnavailableReasonV1::KnownNonI64Return
            },
        );
    }
    if saw_bool {
        return FunctionProofOutcomeV1::ExactBool(requirements);
    }
    if saw_string {
        return FunctionProofOutcomeV1::ExactString;
    }
    if let Some(box_name) = exact_box {
        return FunctionProofOutcomeV1::ExactNominalBox(box_name, nullable, requirements);
    }
    FunctionProofOutcomeV1::Exact(requirements)
}

fn root_body_paths(len: usize) -> Vec<SourcePathV1> {
    (0..len).map(SourcePathV1::root_body).collect()
}

fn expr_child_path(parent: &ASTNode, path: &SourcePathV1, role: ExprChildRoleV1) -> SourcePathV1 {
    path.child(
        role.segment_for(parent)
            .expect("[freeze:contract][source_path/callable_result_stmt_expr_role]"),
    )
}

fn body_scope_site(
    statement: &ASTNode,
    parent: &SourcePathV1,
    role: BodyChildRoleV1,
) -> Option<SourceNodeSiteV1> {
    Some(parent.child(role.kind_for(statement)?.root_segment()?).node())
}

fn body_child_paths(
    statement: &ASTNode,
    parent: &SourcePathV1,
    role: BodyChildRoleV1,
    len: usize,
) -> Vec<SourcePathV1> {
    let kind = role
        .kind_for(statement)
        .expect("[freeze:contract][source_path/callable_result_stmt_body_role]");
    (0..len)
        .map(|index| parent.child(kind.item_segment(index as u32)))
        .collect()
}
