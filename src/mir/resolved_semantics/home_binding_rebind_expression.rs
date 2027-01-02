//! Original Plain binding-rebind purpose over the shared expression body.
//! Qualification neither assigns a physical value nor closes a Loop Header.
use super::super::{BindingRefV1, SourceExprSiteV1, SourceStmtSiteV1};
use super::*;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    LiveHomeV1, LoopHeaderValueBasisV1, SourceLoopValueProducerV1,
};
use crate::mir::resolved_semantics::{
    ResolvedAssignmentFormV1, ResolvedAssignmentTargetV1, ResolvedLiteralSourceV1, SourceBindingSiteV1,
};
use crate::mir::resolved_semantics::SourcePathSegmentV1;
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class, expression_plan::ExpressionPlanRootV1,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};

/// A write to the binding already carried by the checked expression frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindingRebindDestinationV1 {
    declaration: Option<SourceBindingSiteV1>,
    declared_type: Option<Box<str>>,
    previous_home: Option<LiveHomeV1>,
    mode: BindingRebindModeV1,
}

/// Further evidence needed by a checked write or an existing carrier port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::resolved_semantics::home_new_prefix) enum BindingRebindModeV1 {
    Local,
    DeclaredRead(super::super::BorrowedResultReadV1),
    DynamicLocal {
        support: Option<LiveHomeV1>,
        moved: Option<Rc<CheckedInitializerExpressionFrameV1>>,
    },
    DynamicReplacement(Rc<CheckedBindingRebindFrameV1>),
    CarrierReplacement(Rc<CheckedInitializerExpressionFrameV1>),
    Loop(Rc<LoopHeaderValueBasisV1>),
}

use BindingRebindModeV1 as Mode;

enum TextLiteralRepresentation {
    Constant,
    Carrier,
    Residence,
}

impl BindingRebindDestinationV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn new(
        input: ResolvedOwnerLoweringInputV1<'_>,
        binding: BindingRefV1,
        mode: Mode,
        previous_home: Option<LiveHomeV1>,
    ) -> Self {
        let row = input.core().expression_source().sole_initializer(binding);
        Self {
            declaration: row.map(|row| row.declaration_site().clone()),
            declared_type: row.and_then(|row| row.declared_type_name()).map(Into::into),
            previous_home,
            mode,
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_local_without_home(&self) -> bool {
        matches!(self.mode, Mode::Local) && self.previous_home.is_none()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn retire_scope_text(
        &mut self, previous: TextResidenceAcquisitionV1,
    ) {
        self.previous_home = Some(LiveHomeV1::Text(previous));
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn matches_replaced_home_v1(
        &self, binding: BindingRefV1, homes: &[LiveHomeV1],
    ) -> bool {
        self.previous_home.as_ref().is_none_or(|previous| {
            previous.binding() == binding
                && homes.iter().filter(|home| home.binding() == binding).eq(std::iter::once(previous))
        })
    }

    /// Existing Homes remain in declaration order when this first residence is appended.
    fn admits_first_text_home_v1(
        &self, input: ResolvedOwnerLoweringInputV1<'_>, binding: BindingRefV1, homes: &[LiveHomeV1],
    ) -> bool {
        if !matches!(self.mode, Mode::Local | Mode::DynamicReplacement(_))
            || self.previous_home.as_ref().is_some_and(|home| {
                home.binding() == binding && home.value_producer_v1().is_some_and(|value| value.class() == Class::String)
            })
            || homes.is_empty()
        {
            return true;
        }
        let source = input.core().expression_source();
        // Keep the existing exception for declarations initialized by a Text literal.
        if matches!(source.sole_initializer(binding).and_then(|row| row.initializer_site())
            .and_then(|site| source.literal(site)), Some(ResolvedLiteralSourceV1::String(_)))
        {
            return true;
        }
        let Some(SourceBindingSiteV1::Local { statement, ordinal }) = &self.declaration else {
            return false;
        };
        homes.iter().filter(|home| Some(*home) != self.previous_home.as_ref()).all(|home| {
            let Some(SourceBindingSiteV1::Local { statement: other, ordinal: index }) =
                source.sole_initializer(home.binding()).map(|row| row.declaration_site())
            else {
                return false;
            };
            other.node().precedes_in_sequence(statement.node()) || other == statement && index < ordinal
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn admits_lexical_value_v1(&self, binding: BindingRefV1) -> bool {
        matches!(self.mode, Mode::Local | Mode::DynamicReplacement(_))
            && matches!(self.declaration, Some(SourceBindingSiteV1::Local { .. }))
            && self.declared_type.is_none()
            && self.previous_home.as_ref().is_none_or(|home| home.binding() == binding)
    }

    fn text_literal_representation(
        &self, binding: BindingRefV1, current_class: Class, statement: &SourceStmtSiteV1,
    ) -> TextLiteralRepresentation {
        let root_statement = SourcePathSegmentV1::root_statement(statement.node().segments())
            .map(|(_, nested)| nested.is_empty());
        // A replacement carrier keeps its representation, including when a
        // nested write must meet a carrier on the other path.
        if matches!(self.mode, Mode::DynamicReplacement(_))
            || matches!(self.mode, Mode::CarrierReplacement(_)) && root_statement == Some(false)
        {
            TextLiteralRepresentation::Carrier
        } else if self.previous_home.as_ref().is_some_and(|home|
            matches!(home, LiveHomeV1::TextBranch(_) | LiveHomeV1::LoopCarrier { .. }))
            || self.admits_lexical_value_v1(binding) && current_class != Class::String
            || self.is_local_without_home() && current_class == Class::String && root_statement == Some(true)
        {
            TextLiteralRepresentation::Constant
        } else {
            TextLiteralRepresentation::Residence
        }
    }

    fn loop_carrier(&self, class: Class) -> Option<&Rc<LoopHeaderValueBasisV1>> {
        match &self.mode {
            Mode::Loop(basis) if basis.entry_producer().class() == class => Some(basis),
            _ => None,
        }
    }
}

pub(crate) type CheckedBindingRebindFrameV1 = CheckedBindingWriteV1<BindingRebindDestinationV1>;
impl CheckedBindingRebindFrameV1 {
    pub(crate) fn declared_read_v1(&self) -> Option<&super::super::BorrowedResultReadV1> {
        match &self.destination.mode {
            Mode::DeclaredRead(read) => Some(read),
            _ => None,
        }
    }
    pub(crate) fn target(&self) -> BindingRefV1 {
        self.binding()
    }
    pub(crate) fn replaced_carrier_v1(&self) -> Option<&Rc<CheckedInitializerExpressionFrameV1>> {
        match &self.destination.mode {
            Mode::CarrierReplacement(initializer) => Some(initializer),
            _ => None,
        }
    }
    fn replaces_carrier_with_v1(&self, class: Class) -> bool {
        self.replaced_carrier_v1().is_some() && self.evaluation.root_class() == Leaf::Value(class)
    }
    pub(crate) fn is_trivial_scalar_rebind_v1(&self) -> bool {
        matches!(self.destination.mode, Mode::Local)
            && matches!(self.evaluation.root_class(), Leaf::Value(Class::I64 | Class::Bool))
            || self.replaces_carrier_with_v1(Class::I64)
    }
    /// The old Home has an End on Normal without a String replacement edge.
    pub(crate) fn ends_displaced_home_v1(&self) -> bool {
        self.replaced_carrier_v1().is_some()
            || self.previous_home_v1().is_some_and(|home| {
                home.stable_origin().is_some() || matches!(home, LiveHomeV1::DynamicRebind(_))
            })
            || self.destination.previous_home.is_some()
                && !self.is_text_residence()
                && !self.evaluation.is_text_constant_v1()
    }
    pub(crate) fn is_text_residence(&self) -> bool {
        self.evaluation.root_class() == Leaf::Value(Class::String)
            && !self.evaluation.is_text_constant_v1()
    }
    pub(crate) fn materializes_root(&self) -> bool {
        self.is_text_residence() && !self.evaluation.owns_text_result_v1()
    }
    pub(crate) fn previous_home_v1(&self) -> Option<&LiveHomeV1> {
        self.destination.previous_home.as_ref()
    }
    pub(crate) fn retired_scope_text_v1(&self) -> Option<&TextResidenceAcquisitionV1> {
        match &self.destination.previous_home {
            Some(LiveHomeV1::Text(previous)) if previous.binding() != self.target() => Some(previous),
            _ => None,
        }
    }
    pub(crate) fn text_loop_carrier_v1(&self) -> Option<&Rc<LoopHeaderValueBasisV1>> {
        self.destination.loop_carrier(Class::String)
    }
    pub(crate) fn is_dynamic_loop_carrier_v1(&self) -> bool {
        self.destination.loop_carrier(Class::Dynamic).is_some()
    }
    pub(crate) fn retains_dynamic_root_v2(&self) -> bool {
        self.is_dynamic_rebind_v1() && self.evaluation.holds_carrier_root_v1()
    }
    pub(in crate::mir::resolved_semantics) fn is_moved_dynamic_tail_v1(
        self: &Rc<Self>, target: BindingRefV1, homes: &[LiveHomeV1],
    ) -> bool {
        self.target() == target
            && self.moved_dynamic_initializer_v2().is_some()
            && homes.last() == Some(&LiveHomeV1::DynamicRebind(Rc::clone(self)))
    }

    /// A later write may end this value: a moved one still at the newest
    /// slot, or one this rebinding acquired itself.
    pub(in crate::mir::resolved_semantics) fn is_replaceable_dynamic_home_v1(
        self: &Rc<Self>, target: BindingRefV1, homes: &[LiveHomeV1],
    ) -> bool {
        self.is_moved_dynamic_tail_v1(target, homes)
            || self.target() == target && self.owns_lexical_dynamic_v2()
                && self.retains_dynamic_root_v2()
                && homes.contains(&LiveHomeV1::DynamicRebind(Rc::clone(self)))
    }

    pub(crate) fn moved_dynamic_initializer_v2(&self) -> Option<&Rc<CheckedInitializerExpressionFrameV1>> {
        match &self.destination.mode {
            Mode::DynamicLocal { moved, .. } => moved.as_ref(),
            _ => None,
        }
    }
    pub(crate) fn owns_lexical_dynamic_v2(&self) -> bool {
        self.is_lexical_dynamic_rebind_v1()
            && (self.retains_dynamic_root_v2() || self.moved_dynamic_initializer_v2().is_some())
    }
    /// A straight-line write of a Dynamic value over the initializer's carrier.
    fn replaces_carrier_with_dynamic_v1(&self) -> bool {
        self.replaces_carrier_with_v1(Class::Dynamic)
    }
    pub(crate) fn previous_dynamic_home_v2(&self) -> Option<LiveHomeV1> {
        match &self.destination.mode {
            Mode::CarrierReplacement(_) if self.replaces_carrier_with_dynamic_v1() =>
                Some(LiveHomeV1::Stable(self.target())),
            Mode::DynamicReplacement(previous) =>
                Some(LiveHomeV1::DynamicRebind(Rc::clone(previous))),
            Mode::DynamicLocal { .. } => self.previous_home_v1().cloned(),
            _ => None,
        }
    }
    pub(crate) fn is_dynamic_rebind_v1(&self) -> bool {
        self.is_dynamic_loop_carrier_v1() || self.is_lexical_dynamic_rebind_v1()
    }
    pub(crate) fn is_lexical_dynamic_rebind_v1(&self) -> bool {
        self.evaluation.root_class() == Leaf::Value(Class::Dynamic)
            && (matches!(self.destination.mode, Mode::DynamicLocal { .. } | Mode::DynamicReplacement(_))
                || self.replaces_carrier_with_dynamic_v1())
    }
    pub(crate) fn owned_dynamic_loop_carrier_v2(&self) -> Option<&Rc<LoopHeaderValueBasisV1>> {
        self.destination.loop_carrier(Class::Dynamic).filter(|_| self.retains_dynamic_root_v2())
    }
    pub(crate) fn text_acquisition_v1(self: &Rc<Self>) -> TextResidenceAcquisitionV1 {
        TextResidenceAcquisitionV1::from_rebind(Rc::clone(self))
    }
}

pub(crate) fn qualify_binding_rebind_expression_with_loop_dynamic_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    prepared: super::leaves::PreparedExpressionCallsV1,
    (mut destination, current_class): (BindingRebindDestinationV1, Class),
    scalar_can_rebind_dynamic: bool,
    static_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<super::super::StaticTextReadV1>,
    residence_reference: &mut impl FnMut(
        &SourceExprSiteV1,
    ) -> Option<(
        BindingRefV1,
        BindingRefV1,
        TextResidenceAcquisitionV1,
    )>,
    loop_text_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<super::super::LoopTextReadV1>,
    additional_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<CheckedExpressionReferenceV1>,
    scalar_reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<super::super::CurrentScalarReadV1>,
    field_request: &mut impl FnMut(&SourceExprSiteV1) -> Option<LocalFieldReadRequestV1>,
    can_install: &mut impl FnMut(&HomeExpressionPlanV1) -> bool,
    field_batch: &mut impl FnMut(
        &[LocalFieldReadRequestV1],
        super::super::LocalFieldReadDemandV1,
    ) -> Result<bool, E>,
    refusal: &mut Option<&'static str>,
) -> Result<Option<HomeExpressionPlanV1>, E> {
    if !prepared.is_binding_rebind() {
        return Ok(None);
    }
    let source = Rc::clone(prepared.source());
    let ExpressionPlanRootV1::Assignment { assignment } = source.root() else {
        return Ok(None);
    };
    macro_rules! reject_rebind {
        ($stage:expr) => {{
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[rebind-expression] statement={:?} declined gate={}", source.root().statement(), $stage);
            }
            *refusal = Some($stage);
            return Ok(None);
        }};
    }
    let Some(ResolvedAssignmentTargetV1::BindingRebind(target)) =
        input.core().assignment_target(assignment.target_site())
    else {
        return Ok(None);
    };
    if input.owner() != source.owner()
        || target.owner() != source.owner()
        || assignment.form() != ResolvedAssignmentFormV1::Plain && source.assignment_operation().is_none()
        || source
            .nodes()
            .first()
            .is_none_or(|root| root.site() != assignment.rhs_site())
        || input.body_shape().is_none_or(|shape| {
            shape
                .assignment_sources()
                .iter()
                .filter(|row| row.statement_site() == assignment.statement_site())
                .ne(std::iter::once(assignment))
        })
    {
        reject_rebind!("source-identity-or-assignment-shape");
    }
    if source.assignment_operation().is_some() && input.core().assignment_targets().any(|(site, write)| {
        write == &ResolvedAssignmentTargetV1::BindingRebind(*target)
            && site.node().segments().starts_with(assignment.rhs_site().node().segments())
    }) {
        reject_rebind!("assignment-rhs-rebind");
    }
    let prior_homes = prepared.prior_homes().to_vec();
    if !source.admits_prior_homes_v1(&prior_homes) {
        reject_rebind!("prior-homes");
    }
    if let Some(previous) = &destination.previous_home {
        if previous.binding() == *target {
            if !destination.matches_replaced_home_v1(*target, &prior_homes) {
                return Ok(None);
            }
        } else if prior_homes.iter().any(|home| home.binding() == *target)
            || prior_homes.last() != Some(previous)
        {
            return Ok(None);
        }
    } else if matches!(destination.mode, Mode::Local)
        && prior_homes.iter().any(|home| home.binding() == *target)
    {
        return Ok(None);
    }
    match &destination.mode {
        Mode::Loop(basis)
            if basis.binding() != *target
                || basis.source().owner() != source.owner()
                || current_class == Class::Dynamic && !basis.admits_dynamic_rebind_home_v2(&prior_homes) =>
        {
            return Ok(None);
        }
        Mode::DynamicReplacement(previous)
            if !previous.is_replaceable_dynamic_home_v1(*target, &prior_homes) =>
        {
            return Ok(None);
        }
        Mode::DynamicLocal { support, moved }
            if moved.is_some()
                || support.as_ref().is_some_and(|support| support.binding() == *target
                    || support.owner() != source.owner()
                    || !support.supports_dynamic_read_v1(&prior_homes))
                || prior_homes.iter().any(|home| home.binding() == *target) =>
        {
            return Ok(None)
        }
        Mode::CarrierReplacement(_)
            if prior_homes.iter().filter(|home| **home == LiveHomeV1::Stable(*target)).count() != 1
                || !SourcePathSegmentV1::root_statement(assignment.statement_site().node().segments())
                    .is_some_and(|(_, nested)| nested.iter().all(|segment| matches!(segment,
                        SourcePathSegmentV1::IfThenBody | SourcePathSegmentV1::IfThen(_)
                            | SourcePathSegmentV1::IfElseBody | SourcePathSegmentV1::IfElse(_)))) =>
        {
            reject_rebind!("carrier-replacement-outside-straight-line");
        }
        _ => {}
    }
    if !source.children_always_known_v1() {
        reject_rebind!("conditional-expression-child");
    }
    let mut references: std::collections::BTreeMap<_, _> = source
        .nodes()
        .iter()
        .enumerate()
        .filter_map(|(node, original)| {
            if !prepared.is_active_reference(node) {
                return None;
            }
            additional_reference(original.site()).map(|reference| (node, reference))
        })
        .collect();
    if let Mode::DeclaredRead(read) = &destination.mode {
        if source.nodes().len() != 1
            || read.read().site() != assignment.rhs_site()
            || prior_homes.iter().any(|home| home.binding() == *target)
            || references
                .insert(
                    0,
                    CheckedExpressionReferenceV1::NullableResult(
                        super::super::NullableResultReferenceV1::DeclaredFrom(read.clone().into()),
                    ),
                )
                .is_some()
        {
            return Ok(None);
        }
    }
    let Ok((mut evaluation, fields, _)) = super::qualification::qualify_expression_evaluation_v1(
        prepared,
        references.into_iter().collect(),
        static_reference,
        residence_reference,
        loop_text_reference,
        &mut |site| {
            scalar_reference(site).map(super::evaluation::CheckedScalarReferenceV1::Original)
        },
        field_request,
    )?
    else {
        reject_rebind!("expression-qualification");
    };
    let lexical = destination.admits_lexical_value_v1(*target);
    if let Some((operator, old)) = source.assignment_operation() {
        let lhs = evaluation.class(old);
        let rhs = evaluation.root_class();
        use super::operator_loan::CheckedExpressionOperationProofV1 as Proof;
        evaluation.assignment_proof = if lhs == Some(Leaf::Value(Class::I64)) && rhs == Leaf::Value(Class::I64) {
            match ExpressionScalarOperationLoanV1::issue_assignment_v1(&evaluation, assignment) {
                Ok(proof) => proof.map(Proof::Scalar),
                Err(reason) => reject_rebind!(reason),
            }
        } else {
            let Some(Leaf::Value(lhs)) = lhs else { reject_rebind!("expression-qualification") };
            let Leaf::Value(rhs) = rhs else { reject_rebind!("expression-qualification") };
            use crate::mir::dynamic_operator_contract::{DynamicOperatorFamilyV1, DynamicOperatorNormalResultV1};
            let Some(envelope) = (operator == crate::mir::BinaryOp::Add).then(||
                super::operations::arithmetic_envelope_v1(DynamicOperatorFamilyV1::Add, lhs, rhs)
            ).flatten().filter(|envelope| matches!(envelope.normal_result(),
                DynamicOperatorNormalResultV1::OwnedStringValue
                | DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier
            )) else { reject_rebind!("expression-qualification") };
            Some(Proof::Dynamic(Box::new([envelope])))
        };
    } else {
        match destination.text_literal_representation(*target, current_class, assignment.statement_site()) {
            TextLiteralRepresentation::Constant => { evaluation.keep_text_constant_v1(); }
            TextLiteralRepresentation::Carrier => { evaluation.carry_text_literal_v1(); }
            TextLiteralRepresentation::Residence => {}
        }
    }
    let Leaf::Value(class) = evaluation.root_class() else {
        reject_rebind!("root-class-or-transfer");
    };
    if scalar_can_rebind_dynamic && class == Class::Dynamic && destination.is_local_without_home()
        && (current_class == Class::Null || matches!(current_class, Class::I64 | Class::Bool | Class::String)
            && evaluation.owns_result_v1())
    {
        destination.mode = Mode::DynamicLocal { support: None, moved: None };
    }
    if scalar_can_rebind_dynamic && class == Class::Dynamic && lexical
        && destination.previous_home.as_ref().is_some_and(|home| home.stable_origin().is_some())
        && evaluation.holds_carrier_root_v1()
    {
        destination.mode = Mode::DynamicLocal { support: None, moved: None };
    }
    let contract_matches = match &destination.mode {
        Mode::Local if lexical => matches!(class, Class::I64 | Class::Bool | Class::F64 | Class::Null | Class::String),
        Mode::DynamicLocal { .. } => class == Class::Dynamic,
        Mode::DynamicReplacement(_) => class == Class::Dynamic || lexical && class == Class::String,
        Mode::CarrierReplacement(_) => matches!(class, Class::I64 | Class::Dynamic | Class::String),
        Mode::Local => class == current_class && !matches!(class, Class::F64 | Class::Null),
        Mode::DeclaredRead(_) | Mode::Loop(_) => class == current_class,
    };
    let text = class == Class::String;
    if evaluation.transfers_node(0) || !contract_matches {
        reject_rebind!("root-class-or-transfer");
    }
    if text && !evaluation.is_text_constant_v1()
        && !destination.admits_first_text_home_v1(input, *target, &prior_homes)
    {
        reject_rebind!(crate::mir::resolved_semantics::home_new_prefix::TEXT_ACQUISITION_OUTSIDE_DECLARATION_ORDER);
    }
    if !evaluation.holds_carrier_root_v1() {
        match &mut destination.mode {
            Mode::DynamicLocal { moved, .. } => {
                let Some(original) = lexical_dynamic_move_source_v2(input, *target, &evaluation) else {
                    reject_rebind!("owned-result-destination");
                };
                *moved = Some(Rc::clone(original));
            }
            Mode::DynamicReplacement(_) if class == Class::Dynamic => {
                reject_rebind!("owned-result-destination");
            }
            // An alias owns no result to take the replaced carrier's place.
            Mode::CarrierReplacement(_) if class == Class::Dynamic => {
                reject_rebind!("owned-result-destination");
            }
            // The same inside a loop, when the carried value is owned here:
            // from the entry, or from an earlier rebind of this iteration.
            Mode::Loop(basis)
                if basis.entry_producer().class() == Class::Dynamic
                    && (basis.owned_dynamic_entry_home_v2().is_some()
                    || prior_homes.iter().any(|home| home.binding() == *target
                        && matches!(home, LiveHomeV1::DynamicRebind(_)))) =>
            {
                reject_rebind!("owned-result-destination");
            }
            _ => {}
        }
    }
    // Rebinding a non-owning Text root keeps its original read and child
    // acquisitions; the destination decides whether an owned root is legal.
    if !text && evaluation.owns_result_v1() {
        let supported = match &destination.mode {
            Mode::DynamicLocal { .. }
            | Mode::DynamicReplacement(_)
            | Mode::CarrierReplacement(_) => true,
            Mode::Loop(basis) => match basis.entry_producer() {
                SourceLoopValueProducerV1::Dynamic(entry) => entry.invocation_home_v1()
                    .is_some_and(|support| {
                        if support == *target {
                            basis.owned_dynamic_entry_home_v2().is_some()
                                && basis.admits_dynamic_rebind_home_v2(&prior_homes)
                        } else {
                            prior_homes.contains(&LiveHomeV1::Stable(support))
                        }
                    }),
                _ => false,
            },
            _ => false,
        };
        if !supported {
            reject_rebind!("owned-result-destination");
        }
    }
    // A scalar installs nothing, so its Ends cannot wrap other temporaries.
    if matches!(destination.mode, Mode::CarrierReplacement(_))
        && class == Class::I64 && !evaluation.owned_result_nodes().is_empty()
    {
        reject_rebind!("carrier-replacement-scalar-with-temporaries");
    }
    let frame = CheckedBindingWriteV1::new(evaluation, *target, destination);
    let candidate = HomeExpressionPlanV1 {
        rebind_frame: Some(Rc::new(frame)),
        ..HomeExpressionPlanV1::for_source(Rc::clone(&source))
    };
    use ExpressionPlanInstallationRefusalV1 as Refusal;
    match ExpressionPlanInstallationV1::with_fields(candidate, &fields, can_install, field_batch)? {
        Ok(plan) => Ok(Some(plan)),
        Err(Refusal::FieldRequirements) => reject_rebind!("field-requirements"),
        Err(Refusal::Installation) => reject_rebind!("installation"),
        Err(Refusal::FieldBatch) => reject_rebind!("field-batch"),
    }
}

/// A move preserves the original acquisition and extends the holder's scope.
fn lexical_dynamic_move_source_v2<'a>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    target: BindingRefV1,
    evaluation: &'a CheckedExpressionEvaluationV1,
) -> Option<&'a Rc<CheckedInitializerExpressionFrameV1>> {
    if evaluation.source().nodes().len() != 1 {
        return None;
    }
    let original = evaluation.references().get(&0)?;
    let CheckedExpressionReferenceV1::DynamicInvocationResult(initializer) = original else {
        return None;
    };
    if !initializer.owns_dynamic_result_v1()
        || original.live_lexical_dynamic_support_v1(evaluation.prior_homes())
            != Some(LiveHomeV1::Stable(initializer.binding()))
    {
        return None;
    }
    let function = input.core();
    let from = function.binding(initializer.binding())?.owner_scope();
    let to = function.binding(target)?.owner_scope();
    (!function.scopes_until(from, to)?.is_empty()).then_some(initializer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::compiler::VerifiedResolvedSourceUnitV1;
    use crate::mir::resolved_semantics::home_new_prefix::local_flow::PrefixLocalFlow;
    use crate::mir::resolved_semantics::OwnedExprSiteV1;
    use crate::mir::resolved_value_profile::expression_plan::assignment_expression_source_plan_v1;

    #[test]
    fn production_rebind_walk_refuses_owned_unknown_and_noninteger_destinations() {
        for case in 0..7 {
            let function = crate::tests::helpers::parser::parse_fixture_method(
                "static box Fixture { probe() { local x = 0 x = x + 1 return 0 } }", "Fixture", "probe");
            let unit =
                VerifiedResolvedSourceUnitV1::resolve_function(function).unwrap();
            let input = unit.root_function_input().unwrap();
            let initializer = input
                .core()
                .expression_source()
                .initializers()
                .next()
                .unwrap();
            let binding = initializer.binding();
            let mut locals = PrefixLocalFlow::new(input);
            use super::super::super::local_flow::OrdinaryObservation as Observation;
            match case {
                0 | 1 | 6 => locals.install_observed(binding, Observation::Integer(0)),
                2 => locals.install_observed(binding, Observation::Bool(false)),
                3 => locals.install_observed(binding, Observation::Null),
                4 => locals.install_uninitialized(binding),
                5 => locals.install_observed(binding, Observation::Handle(binding)),
                _ => unreachable!(),
            }
            let mut homes =
                crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(if case == 1 {
                    vec![super::super::super::LiveHomeV1::Stable(binding)]
                } else {
                    vec![]
                });
            let body = input.source().root_body().unwrap();
            let statement = input.source().body_stmt(&body, 1).unwrap();
            let accepted = observe_rebind_fixture(
                input, &statement, &mut locals, &mut homes, case != 6,
                &mut |fields: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| {
                    assert!(fields.is_empty());
                    Ok(Some(Vec::new()))
                },
            );
            assert_eq!(accepted, case == 0, "destination case {case}");
            assert_eq!(locals.expression_plans().len(), usize::from(case == 0));
        }
    }

    fn observe_rebind_fixture<'a>(
        input: ResolvedOwnerLoweringInputV1<'a>,
        statement: &crate::mir::compiler::located::LocatedStmtV1<'a>,
        locals: &mut PrefixLocalFlow<'a>,
        homes: &mut crate::mir::resolved_semantics::home_new_prefix::HomesV1,
        known: bool,
        fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<()>,
    ) -> bool {
        use super::super::super::{HomePrefixUnavailableV1, PrefixWalkContext, PrefixWalkPath};
        let mut walk = PrefixWalkContext {
            input,
            exit_sites: &Default::default(),
            selected: &Default::default(),
            result_sites: &Default::default(),
            results: &mut Default::default(),
            exit_homes: &mut Default::default(),
            maps: &mut Vec::new(),
            local_calls: &mut Vec::new(),
            terminal_relations: &mut Default::default(),
            no_displaced_homes: &mut Vec::new(),
            argument_observations: &mut Default::default(),
            result_prefixes: &mut Default::default(),
            map_compatible: &mut |_, _| Ok(false),
            terminal_call: &mut |_| Ok(false),
            local_call_route: &mut |_| Ok(None),
            scalar_field: fields,
            borrowed_actuals: &mut |_, _| panic!("fixture must not issue calls"),
            view_use: &mut |_, _| Ok(false),
            loop_prestate: &mut |_| Ok(None),
            object_return: &mut |_| Ok(None),
        };
        super::super::super::binding_rebind::observe(
            &mut walk, statement,
            PrefixWalkPath {
                calls: &mut Default::default(),
                locals,
                homes,
                covered: &mut Vec::new(),
                selected_seen: &mut Vec::new(),
                unavailable: &mut (!known).then_some(HomePrefixUnavailableV1::SourceMismatch),
            },
            &mut Default::default(), &mut None,
        ).unwrap()
    }

    #[test]
    fn object_home_rebind_is_unavailable_without_consuming_the_prior_homes() {
        for assignment in ["x = new Page()", "x = move y"] {
            let function = crate::tests::helpers::parser::parse_fixture_method(&format!(
                "static box Fixture {{ probe() {{ local x = new Page() local y = new Page() {assignment} return 0 }} }}"
            ), "Fixture", "probe");
            let unit =
                VerifiedResolvedSourceUnitV1::resolve_function(function).unwrap();
            let input = unit.root_function_input().unwrap();
            let initializers = input
                .core()
                .expression_source()
                .initializers()
                .take(2)
                .collect::<Vec<_>>();
            let mut locals = PrefixLocalFlow::new(input);
            let mut homes =
                crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(Vec::new());
            let mut acquisitions = Vec::new();
            for initializer in initializers {
                let acquisition = OwnedExprSiteV1::new(
                    input.owner(),
                    initializer.initializer_site().unwrap().clone(),
                );
                locals.acquire_selected_home(
                    &mut homes,
                    initializer.binding(),
                    acquisition.clone(),
                    None,
                    false,
                );
                acquisitions.push((initializer.binding(), acquisition));
            }
            let before = homes.clone();
            let body = input.source().root_body().unwrap();
            let statement = input.source().body_stmt(&body, 2).unwrap();
            let accepted = observe_rebind_fixture(
                input, &statement, &mut locals, &mut homes, true,
                &mut |_: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| {
                    panic!("unsupported destination must not evaluate RHS")
                },
            );
            assert!(!accepted, "{assignment}");
            assert_eq!(homes, before);
            for (binding, acquisition) in acquisitions {
                assert_eq!(locals.home_acquisition(binding), Some(&acquisition));
            }
        }
    }

    #[test]
    fn rebind_qualification_preserves_assignment_purpose_and_atomic_source_installation() {
        for (assignment, eligible) in [
            ("x = 1", true),
            ("x = 1 + 2", true),
            ("x = x + 1", true),
            ("x = x", true),
            ("x += 1", false),
            ("p.value = 1", false),
            ("x = true", false),
            ("x = \"a\" + \"b\"", false),
            ("x = 1 == 1", false),
            ("x = p", false),
        ] {
            let function = crate::tests::helpers::parser::parse_fixture_method(&format!(
                "static box Fixture {{ probe(p) {{ local x: i64 = 0 {assignment} return x }} }}"
            ), "Fixture", "probe");
            let unit =
                VerifiedResolvedSourceUnitV1::resolve_function(function).unwrap();
            let input = unit.root_function_input().unwrap();
            let ledger = input
                .forest()
                .callable_source_ledger(input.owner())
                .unwrap();
            let row = &input.body_shape().unwrap().assignment_sources()[0];
            let source =
                assignment_expression_source_plan_v1(&ledger, input.body_shape().unwrap(), row)
                    .unwrap();
            let initializer = input
                .core()
                .expression_source()
                .initializers()
                .next()
                .unwrap();
            for (profile, known, batch_ok) in [
                (leaves::ExpressionLeafProfileV1::BindingRebind, true, false),
                (leaves::ExpressionLeafProfileV1::BindingRebind, true, true),
                (leaves::ExpressionLeafProfileV1::BindingRebind, false, true),
                (
                    leaves::ExpressionLeafProfileV1::LocalInitializer,
                    true,
                    true,
                ),
            ] {
                let mut locals = PrefixLocalFlow::new(input);
                let observed = locals
                    .observe(initializer.initializer_site().unwrap())
                    .unwrap();
                locals.install_observed(initializer.binding(), observed);
                if !known {
                    locals.install_uninitialized(initializer.binding());
                }
                let sibling = locals.clone();
                let prepared = leaves::prepare_expression_calls_v1::<()>(
                    &source,
                    profile,
                    &Default::default(),
                    &[],
                    &mut |_| panic!("no Call in fixture"),
                )
                .unwrap()
                .unwrap();
                let mut installation = None;
                let mut batches = 0;
                let plan = qualify_binding_rebind_expression_with_loop_dynamic_v1::<()>(input, prepared, (BindingRebindDestinationV1::new(input, initializer.binding(), Mode::Local, None), Class::I64),
                    locals.scalar_can_rebind_dynamic_v1(initializer.binding()),
                    &mut |_| None, &mut |_| None, &mut |_| None, &mut |_| None,
                    &mut |site| locals.current_scalar_read_v1(site, &[]),
                    &mut |_| None, &mut |plan| {
                        let mut pending = locals.expression_installation();
                        if !pending.approve(plan) { return false; }
                        installation = Some(pending); true
                    },
                    &mut |requests, demand| {
                        assert!(requests.is_empty());
                        assert!(matches!(demand, super::super::super::LocalFieldReadDemandV1::SourceExpression { plan, .. }
                            if Rc::ptr_eq(&plan, &source)));
                        batches += 1; Ok(batch_ok)
                    }, &mut None).unwrap();
                let reference = source
                    .nodes()
                    .iter()
                    .any(|node| matches!(node.source(), ExpressionNodeSourceV1::Reference(_)));
                let qualifies = eligible
                    && (known || !reference)
                    && profile == leaves::ExpressionLeafProfileV1::BindingRebind;
                assert_eq!(
                    plan.is_some(),
                    qualifies && batch_ok,
                    "{assignment}, known={known}"
                );
                assert_eq!(batches, usize::from(qualifies), "{assignment}");
                if let Some(plan) = plan {
                    let frame = Rc::clone(plan.rebind_frame().unwrap());
                    assert!(Rc::ptr_eq(frame.source(), &source));
                    assert_eq!(frame.target(), initializer.binding());
                    assert_eq!(frame.evaluation().root_class(), Leaf::Value(Class::I64));
                    assert!(frame.evaluation().owned_result_nodes().is_empty());
                    assert!(
                        plan.initializer_frame().is_none() && plan.field_write_frame().is_none()
                    );
                    assert!(plan.scalar_operations().next().is_none());
                    installation.take().unwrap().commit();
                    let installed = sibling.expression_plans();
                    assert!(Rc::ptr_eq(installed[0].rebind_frame().unwrap(), &frame));
                    let mut duplicate = sibling.expression_installation();
                    assert!(!duplicate.approve(&plan));
                } else {
                    drop(installation);
                    assert!(
                        sibling.expression_plans().is_empty(),
                        "failed batch must not publish a frame"
                    );
                }
            }
        }
    }

    #[test]
    fn source_scalar_reads_keep_rebind_producers_before_following_aliases() {
        let function = crate::tests::helpers::parser::parse_fixture_method(
            "static box Fixture { probe() { local x = 0 x = x + 1 local y = x x = x local z = x return y + z + x } }", "Fixture", "probe");
        let unit = VerifiedResolvedSourceUnitV1::resolve_function(function).unwrap();
        let input = unit.root_function_input().unwrap();
        let ledger = input
            .forest()
            .callable_source_ledger(input.owner())
            .unwrap();
        let initializers: Vec<_> = input
            .core()
            .expression_source()
            .initializers()
            .collect();
        let mut locals = PrefixLocalFlow::new(input);
        let observed = locals
            .observe(initializers[0].initializer_site().unwrap())
            .unwrap();
        locals.install_observed(initializers[0].binding(), observed);
        let mut frames = Vec::new();
        for (index, assignment) in input
            .body_shape()
            .unwrap()
            .assignment_sources()
            .iter()
            .enumerate()
        {
            let source = assignment_expression_source_plan_v1(
                &ledger,
                input.body_shape().unwrap(),
                assignment,
            )
            .unwrap();
            let prepared = leaves::prepare_expression_calls_v1::<()>(
                &source,
                leaves::ExpressionLeafProfileV1::BindingRebind,
                &Default::default(),
                &[],
                &mut |_| panic!("no Call"),
            )
            .unwrap()
            .unwrap();
            let mut installation = None;
            let plan = qualify_binding_rebind_expression_with_loop_dynamic_v1::<()>(
                input,
                prepared,
                (BindingRebindDestinationV1::new(input, initializers[0].binding(), Mode::Local, None), Class::I64),
                locals.scalar_can_rebind_dynamic_v1(initializers[0].binding()),
                &mut |_| None,
                &mut |_| None,
                &mut |_| None,
                &mut |_| None,
                &mut |site| locals.current_scalar_read_v1(site, &[]),
                &mut |_| None,
                &mut |plan| {
                    let mut pending = locals.expression_installation();
                    if !pending.approve(plan) {
                        return false;
                    }
                    installation = Some(pending);
                    true
                },
                &mut |_, _| Ok(true),
                &mut None,
            )
            .unwrap()
            .unwrap();
            let frame = Rc::clone(plan.rebind_frame().unwrap());
            if index == 1 {
                assert!(frame.evaluation().references().values().any(|read| matches!(read,
                    CheckedExpressionReferenceV1::Scalar(read) if read.original_read().is_some_and(|read|
                        matches!(read.producer(), crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1::BindingRebind(original)
                            if Rc::ptr_eq(original, &frames[0]))))));
            }
            installation.take().unwrap().commit();
            drop(installation);
            frames.push(frame);
            if index == 0 {
                let observed = locals
                    .observe(initializers[1].initializer_site().unwrap())
                    .unwrap();
                locals.install_observed(initializers[1].binding(), observed);
            }
        }
        let observed = locals
            .observe(initializers[2].initializer_site().unwrap())
            .unwrap();
        locals.install_observed(initializers[2].binding(), observed);
        let returned = input.core().variable_refs().filter(|(site, _)| {
            site.node().segments().first()
                == Some(&crate::mir::resolved_semantics::SourcePathSegmentV1::Body(
                    5,
                ))
        });
        let mut count = 0;
        for (site, _) in returned {
            let read = locals.current_scalar_read_v1(site, &[]).unwrap();
            let crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1::BindingRebind(frame) = read.producer()
                else { panic!("an assignment is not an initializer/entry") };
            let expected = if read.binding() == initializers[1].binding() {
                &frames[0]
            } else {
                &frames[1]
            };
            assert!(Rc::ptr_eq(frame, expected));
            let mut changed = locals.clone();
            changed.install_uninitialized(read.binding());
            assert!(
                changed.current_scalar_read_v1(site, &[]).is_none(),
                "a completed query cannot grant a producer after its local state changes"
            );
            assert!(
                locals.current_scalar_read_v1(site, &[]).is_some(),
                "a different path keeps its original state"
            );
            count += 1;
        }
        assert_eq!(count, 3);
    }
}
