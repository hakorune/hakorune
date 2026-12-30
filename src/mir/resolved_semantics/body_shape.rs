//! Neutral, AST-free body-shape inventory issued beside one resolved owner.
//!
//! The shadow rows in this module are construction-local.  They may borrow no
//! AST after the shadow traversal finishes.  The sealed inventory is deliberately
//! weaker than a body Facts product: it records source shape and resolver-owned
//! lexical identity, but it does not classify Query/Home/ABI behavior.

use std::collections::{BTreeMap, BTreeSet};

use super::assignment_source::ResolvedAssignmentSourceV1;
use super::ids::{BindingRefV1, FunctionOwnerIdV1};
use super::owner_root_profile::SemanticOwnerRootProfileV1;
use super::records::ResolvedLexicalRefV1;
use super::source_site::{
    SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1, SourceStmtSiteV1,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BodyStatementShapeV1 {
    SequenceItem {
        site: SourceStmtSiteV1,
        reachable: bool,
    },
    Return {
        site: SourceStmtSiteV1,
        reachable: bool,
        value: Option<SourceExprSiteV1>,
    },
    Print {
        site: SourceStmtSiteV1,
        reachable: bool,
        value: SourceExprSiteV1,
    },
}

impl BodyStatementShapeV1 {
    pub(crate) fn site(&self) -> &SourceStmtSiteV1 {
        match self {
            Self::SequenceItem { site, .. } | Self::Return { site, .. } | Self::Print { site, .. } => site,
        }
    }
    fn is_reachable(&self) -> bool {
        match self {
            Self::SequenceItem { reachable, .. }
            | Self::Return { reachable, .. }
            | Self::Print { reachable, .. } => *reachable,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BodyExpressionShapeV1 {
    MapLiteral {
        site: SourceExprSiteV1,
        keys: Box<[Box<str>]>,
    },
    ArrayLiteral {
        site: SourceExprSiteV1,
        element_count: u32,
    },
    Variable {
        site: SourceExprSiteV1,
        resolved: ResolvedLexicalRefV1,
    },
    /// Bare receiver name proven absent from the lexical environment.
    /// Source-call routing may later bind it as a qualified static owner.
    QualifiedReceiver {
        site: SourceExprSiteV1,
        source_name: Box<str>,
    },
    Me {
        site: SourceExprSiteV1,
        receiver: BodyMeReceiverV1,
    },
    FieldAccess {
        site: SourceExprSiteV1,
        object: SourceExprSiteV1,
        field: Box<str>,
    },
    MethodCall {
        site: SourceExprSiteV1,
        object: SourceExprSiteV1,
        method: Box<str>,
        arity: u32,
    },
    BlockExpr {
        site: SourceExprSiteV1,
    },
    Other {
        site: SourceExprSiteV1,
        kind: Box<str>,
    },
}

impl BodyExpressionShapeV1 {
    /// The exact source expression site this shape row claims.
    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        match self {
            Self::MapLiteral { site, .. }
            | Self::ArrayLiteral { site, .. }
            | Self::Variable { site, .. }
            | Self::QualifiedReceiver { site, .. }
            | Self::Me { site, .. }
            | Self::FieldAccess { site, .. }
            | Self::MethodCall { site, .. }
            | Self::BlockExpr { site }
            | Self::Other { site, .. } => site,
        }
    }
}

/// Resolver-owned meaning of one `me` expression.
///
/// Static-box current-owner syntax has no lexical receiver binding. Keeping
/// that case explicit prevents the neutral body inventory from fabricating a
/// `BindingRefV1` merely to satisfy instance-only consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyMeReceiverV1 {
    Lexical(BindingRefV1),
    StaticCurrentOwner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BodyEffectKindV1 {
    Write,
    Allocation,
    Call,
    Await,
    NonLocalControl,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BodyEffectShapeV1 {
    pub(crate) site: SourceExprSiteV1,
    pub(crate) kind: BodyEffectKindV1,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BodyShapeRelationV1 {
    pub(crate) parent: SourceNodeSiteV1,
    pub(crate) role: SourcePathSegmentV1,
    pub(crate) child: SourceExprSiteV1,
}

impl BodyShapeRelationV1 {
    pub(crate) fn parent(&self) -> &SourceNodeSiteV1 {
        &self.parent
    }

    pub(crate) fn role(&self) -> &SourcePathSegmentV1 {
        &self.role
    }

    pub(crate) fn child(&self) -> &SourceExprSiteV1 {
        &self.child
    }
}

#[derive(Debug, Default, Clone)]
pub(crate) struct ShadowBodyShapeDraftV0 {
    pub(crate) statements: BTreeMap<SourceStmtSiteV1, ShadowStatementShapeV0>,
    pub(crate) expressions: BTreeMap<SourceExprSiteV1, ShadowExpressionShapeV0>,
    pub(crate) effects: BTreeSet<(SourceExprSiteV1, BodyEffectKindV1)>,
    pub(crate) relations: Vec<BodyShapeRelationV0>,
    pub(crate) assignment_sources: BTreeMap<SourceStmtSiteV1, ResolvedAssignmentSourceV1>,
}

impl ShadowBodyShapeDraftV0 {
    /// Records the shared `BindingAssignmentTarget` row for one assignment
    /// target site — used by AST-carried `Variable` targets and name-only
    /// grouped targets so both keep a single shape vocabulary.
    pub(crate) fn record_binding_assignment_target(&mut self, site: SourceExprSiteV1) {
        self.expressions.insert(
            site.clone(),
            ShadowExpressionShapeV0::Other {
                site,
                kind: "BindingAssignmentTarget".into(),
            },
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShadowStatementShapeV0 {
    SequenceItem {
        site: SourceStmtSiteV1,
        reachable: bool,
    },
    Return {
        site: SourceStmtSiteV1,
        reachable: bool,
        value: Option<SourceExprSiteV1>,
    },
    Print {
        site: SourceStmtSiteV1,
        reachable: bool,
        value: SourceExprSiteV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShadowExpressionShapeV0 {
    MapLiteral {
        site: SourceExprSiteV1,
        keys: Box<[Box<str>]>,
    },
    ArrayLiteral {
        site: SourceExprSiteV1,
        element_count: usize,
    },
    Variable {
        site: SourceExprSiteV1,
        source_name: Box<str>,
    },
    Me {
        site: SourceExprSiteV1,
    },
    FieldAccess {
        site: SourceExprSiteV1,
        object: SourceExprSiteV1,
        field: Box<str>,
    },
    MethodCall {
        site: SourceExprSiteV1,
        object: SourceExprSiteV1,
        method: Box<str>,
        arity: usize,
    },
    BlockExpr {
        site: SourceExprSiteV1,
    },
    Other {
        site: SourceExprSiteV1,
        kind: Box<str>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BodyShapeRelationV0 {
    pub(crate) parent: SourceNodeSiteV1,
    pub(crate) role: SourcePathSegmentV1,
    pub(crate) child: SourceExprSiteV1,
}

#[derive(Debug)]
pub(crate) struct VerifiedResolvedBodyShapeInventoryV1 {
    owner: FunctionOwnerIdV1,
    body_root: SourcePathSegmentV1,
    statements: Box<[BodyStatementShapeV1]>,
    expressions: Box<[BodyExpressionShapeV1]>,
    effects: Box<[BodyEffectShapeV1]>,
    relations: Box<[BodyShapeRelationV1]>,
    assignment_sources: Box<[ResolvedAssignmentSourceV1]>,
}

/// One ordered source argument belonging to an exact resolved MethodCall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedMethodCallArgumentSourceV1 {
    ordinal: u32,
    site: SourceExprSiteV1,
    entry_read: Option<(BindingRefV1, Option<BindingRefV1>)>,
    no_normal_flow: bool,
}

impl ResolvedMethodCallArgumentSourceV1 {
    pub(crate) const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    /// The exact lexical read and its reaching entry, if it has one.
    pub(crate) const fn entry_read(&self) -> Option<(BindingRefV1, Option<BindingRefV1>)> {
        self.entry_read
    }

    pub(crate) const fn read_has_no_normal_flow(&self) -> bool {
        self.no_normal_flow
    }
}

/// Reusable AST-free source relation for one ordinary MethodCall expression.
///
/// This relation deliberately owns no dispatch family, target, ABI, effect,
/// Home, Recipe, or physical value classification.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedResolvedMethodCallSourceV1 {
    owner: FunctionOwnerIdV1,
    site: SourceExprSiteV1,
    receiver_site: SourceExprSiteV1,
    receiver: ResolvedMethodCallReceiverSourceV1,
    qualified_receiver_identity: Option<ResolvedQualifiedReceiverIdentityV1>,
    arguments: Box<[ResolvedMethodCallArgumentSourceV1]>,
    result_site: SourceExprSiteV1,
    selector: Box<str>,
    arity: u32,
}

/// Resolver-sealed source disposition of one method receiver.
///
/// This is not a dispatch decision. It records only whether the exact
/// receiver expression is lexical, proven outside the lexical environment,
/// current-owner syntax, or another expression shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedMethodCallReceiverSourceV1 {
    Lexical(ResolvedLexicalRefV1),
    QualifiedUnbound,
    CurrentOwner,
    Other,
}

/// Exact source spelling retained for a receiver proven outside the lexical
/// environment. This is passive identity only; it is not an alias resolution
/// or target fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedQualifiedReceiverIdentityV1 {
    source_name: Box<str>,
}

impl ResolvedQualifiedReceiverIdentityV1 {
    fn new(source_name: Box<str>) -> Self {
        Self { source_name }
    }

    pub(crate) fn source_name(&self) -> &str {
        &self.source_name
    }
}

impl VerifiedResolvedMethodCallSourceV1 {
    /// The call was written `a[i]`; its receiver child is the index target.
    /// Only an Array or a Map answers it, never a user Box's `get`.
    pub(crate) fn is_index_read_v1(&self) -> bool {
        matches!(self.receiver_site.node().segments().last(), Some(SourcePathSegmentV1::Target))
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) const fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.receiver_site
    }

    pub(crate) const fn receiver(&self) -> ResolvedMethodCallReceiverSourceV1 {
        self.receiver
    }

    pub(crate) fn qualified_receiver_identity(
        &self,
    ) -> Option<&ResolvedQualifiedReceiverIdentityV1> {
        self.qualified_receiver_identity.as_ref()
    }

    pub(crate) fn arguments(&self) -> &[ResolvedMethodCallArgumentSourceV1] {
        &self.arguments
    }

    pub(crate) const fn result_site(&self) -> &SourceExprSiteV1 {
        &self.result_site
    }

    pub(crate) fn selector(&self) -> &str {
        &self.selector
    }

    pub(crate) const fn arity(&self) -> u32 {
        self.arity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolvedMethodCallSourceIssueV1 {
    MissingReceiverRelation(SourceExprSiteV1),
    DuplicateReceiverRelation(SourceExprSiteV1),
    ReceiverSourceMismatch(SourceExprSiteV1),
    MissingQualifiedReceiverIdentity(SourceExprSiteV1),
    UnexpectedQualifiedReceiverIdentity(SourceExprSiteV1),
    MissingArgumentRelation {
        site: SourceExprSiteV1,
        ordinal: u32,
    },
    DuplicateArgumentRelation {
        site: SourceExprSiteV1,
        ordinal: u32,
    },
    ArgumentSourceMismatch {
        site: SourceExprSiteV1,
        ordinal: u32,
    },
    UnexpectedArgumentRelation {
        site: SourceExprSiteV1,
        ordinal: u32,
    },
    ChildOutsideExpressionInventory(SourceExprSiteV1),
    DuplicateCallSite(SourceExprSiteV1),
}


impl VerifiedResolvedBodyShapeInventoryV1 {
    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) const fn body_root(&self) -> &SourcePathSegmentV1 {
        &self.body_root
    }

    pub(crate) fn statements(&self) -> &[BodyStatementShapeV1] {
        &self.statements
    }

    /// Access to a physical source slot is expected only where its enclosing
    /// statement is reached by the original control flow.
    pub(crate) fn reaches_source_site_v1(&self, site: &SourceNodeSiteV1) -> bool {
        let segments = site.segments();
        for length in (1..=segments.len()).rev() {
            if let Ok(index) = self.statements.binary_search_by(|row|
                row.site().node().segments().cmp(&segments[..length])) {
                return self.statements[index].is_reachable();
            }
        }
        true
    }

    /// Original Return values, including conditional exits. Descendant calls
    /// inside a returned expression are not themselves Return values.
    pub(crate) fn return_value_sites(&self) -> impl Iterator<Item = &SourceExprSiteV1> {
        self.statements.iter().filter_map(|statement| match statement {
            BodyStatementShapeV1::Return { value: Some(value), .. } => Some(value),
            _ => None,
        })
    }

    pub(crate) fn expressions(&self) -> &[BodyExpressionShapeV1] {
        &self.expressions
    }

    /// Borrows the sealed body-shape row for one exact expression site.
    pub(crate) fn expression_shape(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&BodyExpressionShapeV1> {
        self.expressions
            .iter()
            .find(|expression| expression.site() == site)
    }

    pub(crate) fn effects(&self) -> &[BodyEffectShapeV1] {
        &self.effects
    }

    pub(crate) fn relations(&self) -> &[BodyShapeRelationV1] {
        &self.relations
    }

    pub(crate) fn assignment_sources(&self) -> &[ResolvedAssignmentSourceV1] {
        &self.assignment_sources
    }

    /// Re-issue, before publication, the neutral rows that the
    /// declaration-aware owner names as the builtin empty Map construction as
    /// the empty `MapLiteral` row `%{}` has. A `MapLiteral` row therefore means
    /// either `%{...}` or a resolved builtin `new MapBox()` with no arguments.
    /// This layer knows neither declarations nor class names: it rewrites only
    /// `Other` rows at sites `is_construction` accepts. Its one caller is the
    /// declaration-aware issuer (`callable_semantic_batch/builtin_map_construction.rs`),
    /// which projects the original source `new` of the same owner for each site
    /// first (no arguments, no field initializers, resolved to the builtin Map).
    /// After the rewrite the Map relation invariants are checked again on the
    /// new rows, so a rewritten row that has source children is refused.
    pub(in crate::mir) fn with_empty_map_constructions_v1(
        mut self,
        mut is_construction: impl FnMut(&SourceExprSiteV1) -> bool,
    ) -> Result<Self, &'static str> {
        let mut rewritten = false;
        for row in self.expressions.iter_mut() {
            let BodyExpressionShapeV1::Other { site, .. } = row else {
                continue;
            };
            if is_construction(site) {
                let site = site.clone();
                *row = BodyExpressionShapeV1::MapLiteral {
                    site,
                    keys: Box::default(),
                };
                rewritten = true;
            }
        }
        if rewritten {
            seal::validate_map_relations(&self.expressions, &self.relations)?;
        }
        Ok(self)
    }
}

pub(crate) fn issue_resolved_method_call_sources_v1(
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    flow: Option<&super::source_value_flow::VerifiedSourceValueFlowV1>,
) -> Result<
    BTreeMap<SourceExprSiteV1, VerifiedResolvedMethodCallSourceV1>,
    ResolvedMethodCallSourceIssueV1,
> {
    issue_resolved_method_call_sources_from_rows_v1(
        shape.owner(),
        shape.expressions(),
        shape.relations(),
        flow,
    )
}

fn issue_resolved_method_call_sources_from_rows_v1(
    owner: FunctionOwnerIdV1,
    expressions: &[BodyExpressionShapeV1],
    relations: &[BodyShapeRelationV1],
    flow: Option<&super::source_value_flow::VerifiedSourceValueFlowV1>,
) -> Result<
    BTreeMap<SourceExprSiteV1, VerifiedResolvedMethodCallSourceV1>,
    ResolvedMethodCallSourceIssueV1,
> {
    let expression_sites = expressions
        .iter()
        .map(expression_shape_site)
        .collect::<BTreeSet<_>>();
    let mut issued = BTreeMap::new();

    for expression in expressions {
        let BodyExpressionShapeV1::MethodCall {
            site,
            object,
            method,
            arity,
        } = expression
        else {
            continue;
        };

        let receiver_rows = relations
            .iter()
            // A call written `a.get(i)` has a receiver; `a[i]` has its index target.
            .filter(|row| row.parent == *site.node()
                && matches!(row.role, SourcePathSegmentV1::Receiver | SourcePathSegmentV1::Target))
            .collect::<Vec<_>>();
        let receiver = match receiver_rows.as_slice() {
            [] => {
                return Err(ResolvedMethodCallSourceIssueV1::MissingReceiverRelation(
                    site.clone(),
                ))
            }
            [row] => row.child.clone(),
            _ => {
                return Err(ResolvedMethodCallSourceIssueV1::DuplicateReceiverRelation(
                    site.clone(),
                ))
            }
        };
        if receiver != *object {
            return Err(ResolvedMethodCallSourceIssueV1::ReceiverSourceMismatch(
                site.clone(),
            ));
        }
        if !expression_sites.contains(&receiver) {
            return Err(ResolvedMethodCallSourceIssueV1::ChildOutsideExpressionInventory(receiver));
        }
        let (receiver_source, qualified_receiver_identity) = expressions
            .iter()
            .find(|expression| expression_shape_site(expression) == receiver)
            .map(|expression| match expression {
                BodyExpressionShapeV1::Variable { resolved, .. } => {
                    (ResolvedMethodCallReceiverSourceV1::Lexical(*resolved), None)
                }
                BodyExpressionShapeV1::QualifiedReceiver { source_name, .. } => (
                    ResolvedMethodCallReceiverSourceV1::QualifiedUnbound,
                    Some(ResolvedQualifiedReceiverIdentityV1::new(
                        source_name.clone(),
                    )),
                ),
                BodyExpressionShapeV1::Me {
                    receiver: BodyMeReceiverV1::Lexical(receiver),
                    ..
                } => (
                    ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(
                        *receiver,
                    )),
                    None,
                ),
                BodyExpressionShapeV1::Me {
                    receiver: BodyMeReceiverV1::StaticCurrentOwner,
                    ..
                } => (ResolvedMethodCallReceiverSourceV1::CurrentOwner, None),
                _ => (ResolvedMethodCallReceiverSourceV1::Other, None),
            })
            .ok_or_else(|| {
                ResolvedMethodCallSourceIssueV1::ChildOutsideExpressionInventory(receiver.clone())
            })?;
        let qualified_receiver_identity = match (receiver_source, qualified_receiver_identity) {
            (ResolvedMethodCallReceiverSourceV1::QualifiedUnbound, Some(identity)) => {
                Some(identity)
            }
            (ResolvedMethodCallReceiverSourceV1::QualifiedUnbound, None) => {
                return Err(
                    ResolvedMethodCallSourceIssueV1::MissingQualifiedReceiverIdentity(site.clone()),
                )
            }
            (_, Some(_)) => {
                return Err(
                    ResolvedMethodCallSourceIssueV1::UnexpectedQualifiedReceiverIdentity(
                        site.clone(),
                    ),
                )
            }
            (_, None) => None,
        };

        let argument_rows = relations
            .iter()
            .filter_map(|row| {
                (row.parent == *site.node())
                    .then_some(&row.role)
                    .and_then(|role| match role {
                        SourcePathSegmentV1::Argument(ordinal) => Some((*ordinal, &row.child)),
                        _ => None,
                    })
            })
            .collect::<Vec<_>>();
        for (ordinal, _) in &argument_rows {
            if *ordinal >= *arity {
                return Err(
                    ResolvedMethodCallSourceIssueV1::UnexpectedArgumentRelation {
                        site: site.clone(),
                        ordinal: *ordinal,
                    },
                );
            }
        }

        let mut arguments = Vec::with_capacity(*arity as usize);
        for ordinal in 0..*arity {
            let rows = argument_rows
                .iter()
                .filter(|(actual, _)| *actual == ordinal)
                .collect::<Vec<_>>();
            let argument_site = match rows.as_slice() {
                [] => {
                    return Err(ResolvedMethodCallSourceIssueV1::MissingArgumentRelation {
                        site: site.clone(),
                        ordinal,
                    })
                }
                [(_, child)] => (*child).clone(),
                _ => {
                    return Err(ResolvedMethodCallSourceIssueV1::DuplicateArgumentRelation {
                        site: site.clone(),
                        ordinal,
                    })
                }
            };
            let expected = super::source_site::SourcePathV1::from_node(site.node())
                .child(SourcePathSegmentV1::Argument(ordinal))
                .expr();
            if argument_site != expected {
                return Err(ResolvedMethodCallSourceIssueV1::ArgumentSourceMismatch {
                    site: site.clone(),
                    ordinal,
                });
            }
            if !expression_sites.contains(&argument_site) {
                return Err(
                    ResolvedMethodCallSourceIssueV1::ChildOutsideExpressionInventory(argument_site),
                );
            }
            arguments.push(ResolvedMethodCallArgumentSourceV1 {
                ordinal,
                entry_read: flow.and_then(|flow| flow.read_entry_origin(&argument_site)),
                no_normal_flow: flow.is_some_and(|flow| flow.read_has_no_normal_flow(&argument_site)),
                site: argument_site,
            });
        }

        let relation = VerifiedResolvedMethodCallSourceV1 {
            owner,
            site: site.clone(),
            receiver_site: receiver,
            receiver: receiver_source,
            qualified_receiver_identity,
            arguments: arguments.into_boxed_slice(),
            result_site: site.clone(),
            selector: method.clone(),
            arity: *arity,
        };
        if issued.insert(site.clone(), relation).is_some() {
            return Err(ResolvedMethodCallSourceIssueV1::DuplicateCallSite(
                site.clone(),
            ));
        }
    }

    Ok(issued)
}

#[cfg(test)]
pub(crate) fn issue_resolved_method_call_sources_with_relations_for_test(
    shape: &VerifiedResolvedBodyShapeInventoryV1,
    relations: &[BodyShapeRelationV1],
) -> Result<
    BTreeMap<SourceExprSiteV1, VerifiedResolvedMethodCallSourceV1>,
    ResolvedMethodCallSourceIssueV1,
> {
    issue_resolved_method_call_sources_from_rows_v1(shape.owner(), shape.expressions(), relations, None)
}

fn expression_shape_site(expression: &BodyExpressionShapeV1) -> SourceExprSiteV1 {
    expression.site().clone()
}

fn seal_shadow_body_shape_relations(
    rows: Vec<BodyShapeRelationV0>,
) -> Result<Box<[BodyShapeRelationV1]>, &'static str> {
    let mut exact_relations = BTreeSet::new();
    for relation in rows {
        if !exact_relations.insert(relation) {
            return Err("duplicate body-shape source relation");
        }
    }
    Ok(exact_relations
        .into_iter()
        .map(|row| BodyShapeRelationV1 {
            parent: row.parent,
            role: row.role,
            child: row.child,
        })
        .collect::<Vec<_>>()
        .into_boxed_slice())
}

#[cfg(test)]
pub(crate) fn duplicate_shadow_body_shape_relation_rejects_for_test(
    row: &BodyShapeRelationV1,
) -> bool {
    let row = BodyShapeRelationV0 {
        parent: row.parent.clone(),
        role: row.role.clone(),
        child: row.child.clone(),
    };
    seal_shadow_body_shape_relations(vec![row.clone(), row]).is_err()
}

#[path = "body_shape_seal.rs"]
mod seal;

#[cfg(test)]
#[path = "body_shape_map_reissue_tests.rs"]
mod map_reissue_tests;
pub(crate) use seal::seal_shadow_body_shape;
