//! Mandatory lifecycle source membership from the canonical Home flow.
use super::*;
use crate::mir::resolved_semantics::SourcePathSegmentV1;

fn containing_loop(path: &[SourcePathSegmentV1]) -> Option<&[SourcePathSegmentV1]> {
    use SourcePathSegmentV1 as Segment;
    let boundary = path.iter().rposition(|step| {
        matches!(step, Segment::LoopCondition | Segment::LoopBodyRoot | Segment::LoopBody(_))
    })?;
    Some(&path[..boundary])
}

/// Original source membership of one lifecycle prefix, before any physical
/// observations exist. A Print remains mandatory even with no calls or owners.
#[derive(Debug, Clone)]
pub(crate) enum LifecyclePrefixSourceV1 {
    Loop {
        site: OwnedExprSiteV1,
        product: std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
    },
    FieldMapInstall {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<MapFieldInstallV1>,
    },
    StoredMapGet {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<MapFieldGetLocalV1>,
    },
    Call {
        site: OwnedExprSiteV1,
        statement: SourceStmtSiteV1,
        requires_local_route: bool,
    },
    FieldTextAppend {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<super::CheckedFieldArrayTextAppendV1>,
    },
    FieldArrayAppend {
        site: OwnedExprSiteV1,
        observation: super::NamedArrayHomeObservationV1,
    },
    OwnedArrayAppend {
        site: OwnedExprSiteV1,
        statement: SourceStmtSiteV1,
        holder: crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
        candidate: OwnedExprSiteV1,
    },
    BoolCondition {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<CheckedBoolConditionFrameV1>,
    },
    BindingRebind {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<CheckedBindingRebindFrameV1>,
    },
    InitializerExpression {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<CheckedInitializerExpressionFrameV1>,
    },
    SharedInitializer {
        site: OwnedExprSiteV1,
        source: std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
    },
    PrintExpression {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<CheckedPrintExpressionFrameV1>,
    },
    BorrowedFieldWrite {
        site: OwnedExprSiteV1,
        frame: std::rc::Rc<CheckedFieldWriteFrameV1>,
    },
}
impl LifecyclePrefixSourceV1 {
    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        match self {
            Self::FieldMapInstall { site, .. }
            | Self::StoredMapGet { site, .. }
            | Self::Loop { site, .. }
            | Self::BindingRebind { site, .. }
            | Self::InitializerExpression { site, .. }
            | Self::SharedInitializer { site, .. }
            | Self::BorrowedFieldWrite { site, .. }
            | Self::Call { site, .. }
            | Self::FieldArrayAppend { site, .. }
            | Self::FieldTextAppend { site, .. }
            | Self::BoolCondition { site, .. }
            | Self::PrintExpression { site, .. }
            | Self::OwnedArrayAppend { site, .. } => site,
        }
    }
    pub(crate) fn statement(&self) -> &SourceStmtSiteV1 {
        match self {
            Self::FieldMapInstall { frame, .. } => frame.statement(),
            Self::StoredMapGet { frame, .. } => frame.statement(),
            Self::Loop { product, .. } => product.source.source.site(),
            Self::Call { statement, .. } | Self::OwnedArrayAppend { statement, .. } => statement,
            Self::FieldArrayAppend { observation: super::NamedArrayHomeObservationV1::FieldIntegerAppend { evaluation, .. }, .. } =>
                evaluation.source().root().statement(),
            Self::FieldArrayAppend { .. } => unreachable!("checked field append"),
            Self::FieldTextAppend { frame, .. } => frame.statement(),
            Self::BindingRebind { frame, .. } => frame.source().root().statement(),
            Self::InitializerExpression { frame, .. } => frame.source().root().statement(),
            Self::SharedInitializer { source, .. } => source.root().statement(),
            Self::PrintExpression { frame, .. } => frame.source().root().statement(),
            Self::BoolCondition { frame, .. } => frame.source().root().statement(),
            Self::BorrowedFieldWrite { frame, .. } => frame.source().root().statement(),
        }
    }
    fn loop_owner(&self) -> Option<&[SourcePathSegmentV1]> {
        let node = match self {
            Self::Loop { .. } => self.statement().node(),
            _ => self.site().site().node(),
        };
        containing_loop(node.segments())
    }

    pub(crate) fn direct_children<'a>(
        prefixes: impl Iterator<Item = &'a Self> + 'a,
        loop_site: Option<&'a SourceStmtSiteV1>,
    ) -> impl Iterator<Item = &'a Self> + 'a {
        let requested = loop_site.map(|site| site.node().segments());
        prefixes.filter(move |prefix| prefix.loop_owner() == requested)
    }

    pub(crate) fn covered_by(&self, exit: &RootHomeExitV1) -> bool {
        match self {
            Self::Call { site, .. } => exit.covered_calls().contains(site),
            Self::FieldMapInstall { .. }
            | Self::StoredMapGet { .. }
            | Self::Loop { .. }
            | Self::BindingRebind { .. }
            | Self::InitializerExpression { .. }
            | Self::SharedInitializer { .. }
            | Self::BorrowedFieldWrite { .. }
            | Self::FieldArrayAppend { .. }
            | Self::FieldTextAppend { .. }
            | Self::BoolCondition { .. }
            | Self::PrintExpression { .. }
            | Self::OwnedArrayAppend { .. } => exit.covers_statement(self.statement()),
        }
    }
}

impl RootHomeFlow {
    /// An exit can claim direct effects in its enclosing regions. An enclosing
    /// Loop is still open when its own Return is claimed.
    pub(crate) fn executed_prefixes_v1<'a>(
        &self,
        prefixes: impl Iterator<Item = &'a LifecyclePrefixSourceV1>,
        exit: &RootHomeExitKeyV1,
    ) -> Option<Vec<LifecyclePrefixSourceV1>> {
        let row = self.exit_row_v1(exit)?.ok()?;
        let path = exit.explicit_site().map(|site| site.node().segments());
        Some(prefixes.filter(|prefix| {
            prefix.loop_owner().is_none_or(|parent| {
                path.is_some_and(|path| path.len() > parent.len() && path.starts_with(parent))
            }) && !matches!(prefix, LifecyclePrefixSourceV1::Loop { .. } if
                path.is_some_and(|path| {
                    let site = prefix.statement().node().segments();
                    path.len() > site.len() && path.starts_with(site)
                }))
                && prefix.covered_by(row)
        }).cloned().collect())
    }

    /// Loops seal their own initializers, including effects on closed body
    /// paths. At the root an initializer still needs an available exit.
    pub(crate) fn issues_initializer_v1(
        &self,
        frame: &std::rc::Rc<CheckedInitializerExpressionFrameV1>,
    ) -> bool {
        if let Some(parent) = containing_loop(frame.source().root().statement().node().segments()) {
            if self.expression_plans.iter().filter_map(HomeExpressionPlanV1::loop_recipe_v2)
                .any(|product| product.source.source.site().node().segments() == parent)
            {
                return true;
            }
        }
        let group = LifecyclePrefixSourceV1::InitializerExpression {
            site: OwnedExprSiteV1::new(frame.source().owner(), frame.source().nodes()[0].site().clone()),
            frame: std::rc::Rc::clone(frame),
        };
        self.exits.keys().any(|exit| {
            self.executed_prefixes_v1(std::iter::once(&group), exit)
                .is_some_and(|executed| !executed.is_empty())
        })
    }
    pub(crate) fn initializer_scalar_call_dependency_v1(&self, site: &OwnedExprSiteV1) -> bool {
        self.initializer_scalar_call_dependencies.contains(site)
    }

    pub(in crate::mir::resolved_semantics) fn initializer_scalar_call_dependencies_v1(
        plans: &[HomeExpressionPlanV1],
    ) -> BTreeSet<OwnedExprSiteV1> {
        plans.iter()
            .filter_map(|plan| {
                plan.initializer_frame().map(|frame| frame.evaluation())
                    .or_else(|| plan.rebind_frame().map(|frame| frame.evaluation()))
            })
            .flat_map(|evaluation| evaluation.references().values())
            .filter_map(|reference| {
                let super::CheckedExpressionReferenceV1::Scalar(read) = reference else {
                    return None;
                };
                match read.original_read()?.producer() {
                    super::CurrentScalarProducerV1::Call(call) => Some(call.site().clone()),
                    _ => None,
                }
            })
            .collect()
    }

    pub(crate) fn lifecycle_prefixes(
        &self,
        routed: &[OwnedExprSiteV1],
    ) -> Result<Vec<LifecyclePrefixSourceV1>, &'static str> {
        let expression_calls = self.expression_plans.iter()
            .filter_map(HomeExpressionPlanV1::evaluation)
            .flat_map(|evaluation| evaluation.calls().iter().map(|call| call.site().clone()))
            .collect();
        let flat = self.lifecycle_effects_v1(|site| routed.contains(site), &expression_calls)?;
        Ok(LifecyclePrefixSourceV1::direct_children(flat.iter(), None).cloned().collect())
    }

    pub(crate) fn lifecycle_effects_v1(
        &self,
        is_local_route: impl Fn(&OwnedExprSiteV1) -> bool,
        expression_calls: &BTreeSet<OwnedExprSiteV1>,
    ) -> Result<Vec<LifecyclePrefixSourceV1>, &'static str> {
        let append_calls: BTreeSet<_> = self.named_arrays.iter().flat_map(|row| {
            row.append_call_v1().into_iter().chain(match row {
                NamedArrayHomeObservationV1::Append { candidate, .. } => Some(candidate),
                _ => None,
            })
        }).collect();
        let frames: Vec<_> = self
            .expression_plans
            .iter()
            .filter_map(HomeExpressionPlanV1::print_frame)
            .collect();
        let initializers: Vec<_> = self
            .expression_plans
            .iter()
            .filter_map(HomeExpressionPlanV1::initializer_frame)
            .collect();
        let rebinds: Vec<_> = self
            .expression_plans
            .iter()
            .filter_map(HomeExpressionPlanV1::rebind_frame)
            .collect();
        let conditions: Vec<_> = self
            .expression_plans
            .iter()
            .filter_map(HomeExpressionPlanV1::condition_frame)
            .collect();
        let mut prefixes: Vec<_> = self
            .local_calls
            .iter()
            .filter_map(|call| {
                if !matches!(
                    call.result(),
                    super::LocalCallResultClassV1::Unit
                        | super::LocalCallResultClassV1::I64
                        | super::LocalCallResultClassV1::Bool
                        | super::LocalCallResultClassV1::Handle
                        | super::LocalCallResultClassV1::Nullable
                        | super::LocalCallResultClassV1::BorrowedNullable
                        | super::LocalCallResultClassV1::MixedObject
                ) || expression_calls.contains(call.site()) || append_calls.contains(call.site()) {
                    return None;
                }
                // A Loop child or scalar dependency owes its packet independently
                // of the statement-level Invoke route.
                let requires_local_route = containing_loop(call.site().site().node().segments()).is_none()
                    && !self.initializer_scalar_call_dependency_v1(call.site());
                (!requires_local_route || is_local_route(call.site())).then(|| LifecyclePrefixSourceV1::Call {
                    site: call.site().clone(),
                    statement: call.statement().clone(),
                    requires_local_route,
                })
            })
            .collect();
        if prefixes
            .windows(2)
            .any(|pair| pair[0].statement() > pair[1].statement())
            || frames.windows(2).any(|pair| {
                pair[0].source().root().statement() > pair[1].source().root().statement()
            })
            || conditions.windows(2).any(|pair| {
                pair[0].source().root().statement() > pair[1].source().root().statement()
            })
        {
            return Err("lifecycle-prefix/source-order");
        }
        prefixes.extend(
            frames
                .into_iter()
                .map(|frame| LifecyclePrefixSourceV1::PrintExpression {
                    site: OwnedExprSiteV1::new(
                        frame.source().owner(),
                        frame.source().nodes()[0].site().clone(),
                    ),
                    frame: std::rc::Rc::clone(frame),
                }),
        );
        prefixes.extend(initializers.into_iter().map(|frame| {
            LifecyclePrefixSourceV1::InitializerExpression {
                site: OwnedExprSiteV1::new(
                    frame.source().owner(),
                    frame.source().nodes()[0].site().clone(),
                ),
                frame: std::rc::Rc::clone(frame),
            }
        }));
        prefixes.extend(
            self.expression_plans
                .iter()
                    .filter_map(HomeExpressionPlanV1::shared_initializer_source_v1)
                .map(|source| LifecyclePrefixSourceV1::SharedInitializer {
                    site: OwnedExprSiteV1::new(source.owner(), source.nodes()[0].site().clone()),
                    source: std::rc::Rc::clone(source),
                }),
        );
        prefixes.extend(
            rebinds
                .into_iter()
                .map(|frame| LifecyclePrefixSourceV1::BindingRebind {
                    site: OwnedExprSiteV1::new(
                        frame.source().owner(),
                        frame.source().nodes()[0].site().clone(),
                    ),
                    frame: std::rc::Rc::clone(frame),
                }),
        );
        prefixes.extend(conditions.into_iter().map(|frame| {
            LifecyclePrefixSourceV1::BoolCondition {
                site: OwnedExprSiteV1::new(
                    frame.source().owner(),
                    frame.source().nodes()[0].site().clone(),
                ),
                frame: std::rc::Rc::clone(frame),
            }
        }));
        let writes: Vec<_> = self
            .expression_plans
            .iter()
            .filter_map(HomeExpressionPlanV1::field_write_frame)
            .collect();
        if writes
            .windows(2)
            .any(|pair| pair[0].source().root().statement() > pair[1].source().root().statement())
        {
            return Err("lifecycle-prefix/source-order");
        }
        prefixes.extend(writes.into_iter().map(|frame| {
            LifecyclePrefixSourceV1::BorrowedFieldWrite {
                site: OwnedExprSiteV1::new(
                    frame.source().owner(),
                    frame.source().nodes()[0].site().clone(),
                ),
                frame: std::rc::Rc::clone(frame),
            }
        }));
        for observation in &self.named_arrays {
            if let super::NamedArrayHomeObservationV1::Append {
                source,
                call,
                candidate,
                availability,
                ..
            } = observation
            {
                availability
                    .as_ref()
                    .map_err(|_| "lifecycle-prefix/array-append-unavailable")?;
                prefixes.push(LifecyclePrefixSourceV1::OwnedArrayAppend {
                    site: call.clone(),
                    statement: SourceStmtSiteV1::from_node(call.site().node().clone()),
                    holder: source.clone(),
                    candidate: candidate.clone(),
                });
            }
        }
        for observation in self.named_arrays() {
            match observation {
                NamedArrayHomeObservationV1::FieldTextAppend(frame) => {
                    prefixes.push(LifecyclePrefixSourceV1::FieldTextAppend {
                        site: frame.source().call().clone(),
                        frame: std::rc::Rc::clone(frame),
                    });
                }
                NamedArrayHomeObservationV1::FieldIntegerAppend { call, .. } => {
                    prefixes.push(LifecyclePrefixSourceV1::FieldArrayAppend {
                        site: call.clone(),
                        observation: observation.clone(),
                    });
                }
                _ => {}
            }
        }
        prefixes.extend(
            self.expression_plans.iter()
                .filter_map(HomeExpressionPlanV1::loop_recipe_v2)
                .map(|product| LifecyclePrefixSourceV1::Loop {
                    site: OwnedExprSiteV1::new(
                        product.source.source.owner(),
                        product.source.condition.source().nodes()[0].site().clone(),
                    ),
                    product: std::rc::Rc::clone(product),
                }),
        );
        for observation in &self.maps {
            if let MapHomeObservation::FieldInstall(frame) = observation {
                prefixes.push(LifecyclePrefixSourceV1::FieldMapInstall {
                    site: frame.site().clone(),
                    frame: std::rc::Rc::clone(frame),
                });
            }
            if let MapHomeObservation::FieldGet(frame) = observation {
                prefixes.push(LifecyclePrefixSourceV1::StoredMapGet {
                    site: frame.site().clone(),
                    frame: std::rc::Rc::clone(frame),
                });
            }
        }
        // Preserve call postorder within each statement, sorting only by enclosing
        // statement. Sorting by expression path would put outer calls first.
        prefixes.sort_by(|a, b| a.statement().cmp(b.statement()));
        let mut sites = BTreeSet::new();
        if prefixes.iter().any(|prefix| !sites.insert((prefix.loop_owner(), prefix.site()))) {
            return Err("lifecycle-prefix/source-duplicate");
        }
        Ok(prefixes)
    }
}
