//! One package-owned answer to a callee's result kind.
//!
//! Source solvers contribute evidence; route-specific input and ownership
//! checks grant execution separately. Missing evidence is never a negative kind.
use super::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1;
use super::ordinary_new_coseal::lexical_instance_call::{BorrowedResultCohortV1, PreparedBorrowedFormalIngressV1};
use super::ordinary_new_coseal::result_class_claim::{OrdinaryNewResultClassClaimsV1, OrdinaryNewResultClassV1};
use super::selected_mapping::VerifiedSelectedCallableBatchMapV1;
use crate::mir::builder::{CanonicalSameModuleCallableKeyV1 as Key, SelectedNormalCallableKeyV1};
use crate::mir::callable_result_representation::{
    NormalCarrierResultPlanV1, NormalIntegerBranchesV1,
    VerifiedCallableResultDispositionV1 as StaticEvidence,
};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1 as Class;
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
use crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1;
use std::{cell::{OnceCell, RefCell}, collections::{BTreeMap, BTreeSet}, rc::Rc};

/// A checked result's value alternatives. The claimant retains its original call,
/// argument premises, and the Return witnesses that qualify this projection.
pub(super) enum CallResultSumSourceV1<'a> {
    Representation {
        representation: crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1,
        returns_only_null: bool,
    },
    OwningReturns(&'a [Rc<super::ordinary_new_coseal::result_class_claim::ResultOriginWitnessV1>]),
}

impl CallResultSumSourceV1<'_> {
    pub(super) fn original_call_sum_alternatives_v1(self) -> Option<BTreeSet<SourceValueAlternativeV1>> {
        use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Rep;
        use super::ordinary_new_coseal::result_class_claim::ResultValueOriginV1 as Origin;
        use SourceValueAlternativeV1 as Value;
        match self {
            Self::Representation { representation, returns_only_null } => Some(match representation {
                Rep::ExactString => BTreeSet::from([Value::Text]),
                Rep::ExactI64 => BTreeSet::from([Value::SignedI64]),
                Rep::ExactBool => BTreeSet::from([Value::Bool]),
                Rep::ExactNominalBox { box_name, nullable: false } =>
                    BTreeSet::from([Value::Object(box_name.into())]),
                Rep::ExactNominalBox { nullable: true, .. } if returns_only_null =>
                    BTreeSet::from([Value::Null]),
                Rep::ExactNominalBox { box_name, nullable: true } => nullable_nominal_alternatives_v1(&box_name),
                Rep::OwnedDynamicCarrier | Rep::NullableText => return None,
            }),
            Self::OwningReturns(roots) => roots.iter().map(|root| match root.origin() {
                Origin::Fresh(class) => Some(Value::Object(class.clone())),
                Origin::Null => Some(Value::Null),
                _ => None,
            }).collect(),
        }
    }
}

pub(super) fn nullable_nominal_alternatives_v1(class: &str) -> BTreeSet<SourceValueAlternativeV1> {
    BTreeSet::from([SourceValueAlternativeV1::Object(class.into()), SourceValueAlternativeV1::Null])
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ResultSourceEvidenceV1 {
    pub(super) class: Class,
    pub(super) nominal_box: Option<Box<str>>,
}

impl std::fmt::Debug for ResultSourceEvidenceV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.nominal_box {
            Some(name) => write!(f, "{:?}({name:?})", self.class),
            None => self.class.fmt(f),
        }
    }
}

impl ResultSourceEvidenceV1 {
    fn scalar(class: Class) -> Self {
        Self { class, nominal_box: None }
    }

    fn nominal(class: Class, name: Box<str>) -> Self {
        Self { class, nominal_box: Some(name) }
    }

    fn from_static(row: &StaticEvidence) -> Option<Self> {
        match row {
            StaticEvidence::ExactI64 { .. } => Some(ResultSourceEvidenceV1::scalar(Class::I64)),
            StaticEvidence::ExactBool { .. } => Some(ResultSourceEvidenceV1::scalar(Class::Bool)),
            StaticEvidence::ExactString => Some(ResultSourceEvidenceV1::scalar(Class::Text)),
            StaticEvidence::ExactNominalBox { box_name, nullable, .. } => Some(if *nullable { Self::nominal(Class::Nullable, box_name.clone().into()) } else { Self::nominal(Class::Handle, box_name.clone().into()) }),
            StaticEvidence::Unavailable(_) | StaticEvidence::NullableText(_) => None,
        }
    }
    fn from_source_value_class(class: &crate::mir::callable_result_representation::CallableSourceValueClassV1) -> Option<Self> {
        use crate::mir::callable_result_representation::CallableSourceValueClassV1 as Source;
        match class {
            Source::NominalBox(class) => Some(Self::nominal(Class::Handle, class.clone().into())),
            Source::NullableNominalBox(class) => Some(Self::nominal(Class::Nullable, class.clone().into())),
            Source::Null => None,
            Source::Map => Some(ResultSourceEvidenceV1::scalar(Class::Map)),
        }
    }
    fn from_object(row: &OrdinaryNewResultClassV1) -> Option<Self> {
        match row {
            OrdinaryNewResultClassV1::Object(class) => Some(Self::nominal(Class::Handle, class.clone())),
            OrdinaryNewResultClassV1::NullableObject(class) => Some(Self::nominal(Class::Nullable, class.clone())),
            OrdinaryNewResultClassV1::NullableForwarded { .. } => None,
        }
    }
}

/// Input proof availability is independent of the callee's result class.
/// In particular, Unavailable is not a negative object-class fact.
#[derive(Debug, Clone, Copy)]
pub(super) enum StaticInputRequirementsV1<'a> {
    Verified(&'a [u32]),
    Unavailable,
    NoStaticEvidence,
}
impl<'a> StaticInputRequirementsV1<'a> {
    pub(super) fn verified(self) -> Option<&'a [u32]> {
        match self {
            Self::Verified(requirements) => Some(requirements),
            Self::Unavailable | Self::NoStaticEvidence => None,
        }
    }
}

#[derive(Debug, Default)]
struct ResultRowV1 {
    kind: Option<ResultSourceEvidenceV1>,
    source_i64: bool,
    normal_i64: bool,
    direct_nullable: bool,
    construction_owner: Option<crate::mir::resolved_semantics::FunctionOwnerIdV1>,
}
impl ResultRowV1 {
    fn corroborate(&mut self, key: &Key, evidence: Option<ResultSourceEvidenceV1>) -> Result<(), String> {
        let Some(evidence) = evidence else { return Ok(()); };
        match self.kind.as_ref() {
            Some(kind) if kind != &evidence => Err(format!(
                "[freeze:contract][callee-result-kind/conflict]: callee={key:?} first={kind:?} next={evidence:?}")),
            Some(_) => Ok(()),
            None => { self.kind = Some(evidence); Ok(()) }
        }
    }
}

#[derive(Debug)]
pub(super) struct CalleeResultKindCatalogV1 {
    // Own the original rows rather than maintaining a second static index.
    static_rows: BTreeMap<Key, StaticEvidence>,
    static_value_classes: BTreeMap<Key, crate::mir::callable_result_representation::CallableSourceValueClassV1>,
    // One plan per declaration, lent to the entrance and to the body.
    normal_results: BTreeMap<Key, Rc<NormalCarrierResultPlanV1>>,
    normal_integer_branches: BTreeMap<Key, NormalIntegerBranchesV1>,
    resolved: OnceCell<BTreeMap<Key, ResultRowV1>>,
    map_literal_exits: RefCell<BTreeMap<FunctionOwnerIdV1, bool>>,
}
impl CalleeResultKindCatalogV1 {
    pub(super) fn new(
        static_rows: BTreeMap<Key, StaticEvidence>,
        static_value_classes: BTreeMap<Key, crate::mir::callable_result_representation::CallableSourceValueClassV1>,
        normal_results: BTreeMap<Key, NormalCarrierResultPlanV1>,
        normal_integer_branches: BTreeMap<Key, NormalIntegerBranchesV1>,
    ) -> Self {
        Self {
            static_rows,
            static_value_classes,
            normal_results: normal_results.into_iter().map(|(key, plan)| (key, Rc::new(plan))).collect(),
            normal_integer_branches,
            resolved: OnceCell::new(),
            map_literal_exits: RefCell::new(BTreeMap::new()),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_map_literal_exits_v1(
        &self, batch: &VerifiedResolvedCallableSemanticBatchV1, owner: FunctionOwnerIdV1,
    ) -> bool {
        *self.map_literal_exits.borrow_mut().entry(owner).or_insert_with(|| {
            super::result_contract::callable_keys::has_map_literal_exits_v1(batch, owner)
        })
    }

    pub(super) fn normal_result_abi(&self, key: &Key) -> Option<&NormalCarrierResultPlanV1> {
        self.normal_results.get(key).map(Rc::as_ref)
    }

    /// The same plan `normal_result_abi` borrows, for a holder that outlives it.
    pub(super) fn lend_normal_result_v1(&self, key: &Key) -> Option<Rc<NormalCarrierResultPlanV1>> {
        self.normal_results.get(key).map(Rc::clone)
    }

    pub(super) fn normal_integer_branches_v1(&self, key: &Key) -> Option<&NormalIntegerBranchesV1> {
        self.normal_integer_branches.get(key)
    }

    fn source_kind(&self, key: &Key) -> Option<ResultSourceEvidenceV1> {
        // Callers classify only Static results from the plan.
        match self.normal_result_abi(key).filter(|_| self.static_rows.contains_key(key)) {
            Some(_) => Some(ResultSourceEvidenceV1::scalar(Class::OwnedDynamic)),
            None => self.legacy_claim_kind(key),
        }
    }

    fn legacy_claim_kind(&self, key: &Key) -> Option<ResultSourceEvidenceV1> {
        self.static_evidence(key).and_then(ResultSourceEvidenceV1::from_static)
            .or_else(|| self.static_value_classes.get(key).and_then(ResultSourceEvidenceV1::from_source_value_class))
    }

    pub(super) fn static_evidence(&self, key: &Key) -> Option<&StaticEvidence> {
        self.static_rows.get(key)
    }
    pub(super) fn static_returns_only_null(&self, key: &Key) -> bool {
        self.static_value_classes.get(key)
            == Some(&crate::mir::callable_result_representation::CallableSourceValueClassV1::Null)
    }

    pub(super) fn static_input_requirements(&self, key: &Key) -> StaticInputRequirementsV1<'_> {
        match self.static_evidence(key) {
            Some(evidence) => evidence.normal_result_i64_requirements_v1()
                .map_or(StaticInputRequirementsV1::Unavailable, StaticInputRequirementsV1::Verified),
            None => StaticInputRequirementsV1::NoStaticEvidence,
        }
    }
    pub(super) fn kind(&self, key: &Key) -> Option<Class> {
        self.source_evidence(key).map(|evidence| evidence.class)
    }

    pub(super) fn source_evidence(&self, key: &Key) -> Option<ResultSourceEvidenceV1> {
        match self.resolved.get() {
            Some(rows) => rows.get(key)?.kind.clone(),
            None => self.source_kind(key),
        }
    }
    pub(super) fn direct_nullable(&self, key: &Key) -> bool {
        self.resolved.get().and_then(|rows| rows.get(key)).is_some_and(|row| row.direct_nullable)
    }
    pub(super) fn direct_construction(&self, key: &Key, owner: crate::mir::resolved_semantics::FunctionOwnerIdV1) -> bool {
        self.resolved.get().and_then(|rows| rows.get(key)).is_some_and(|row|
            row.construction_owner == Some(owner))
    }
    pub(super) fn normal_i64(&self, key: &Key) -> bool {
        self.resolved.get().and_then(|rows| rows.get(key)).is_some_and(|row| row.normal_i64)
    }
    pub(super) fn claim_row(&self, key: &Key) -> Option<(&[u32], Class)> {
        // Existing claim membership is an independent input/ABI restriction.
        let evidence = self.static_evidence(key)?;
        if !evidence.admits_static_claim() {
            return None;
        }
        Some((evidence.normal_result_i64_requirements_v1()?, ResultSourceEvidenceV1::from_static(evidence)?.class))
    }
    /// The preflight scalar evidence qualifies the source/input route. The
    /// completed result is the only result transported to the caller.
    pub(super) fn corroborated_invoke_result(
        &self, key: &Key, completed: Option<crate::mir::instruction::InvokeCallResultKind>,
    ) -> Result<Option<crate::mir::instruction::InvokeCallResultKind>, String> {
        use crate::mir::instruction::InvokeCallResultKind as Kind;
        let row = self.resolved.get().and_then(|rows| rows.get(key))
            .ok_or_else(|| format!("[freeze:contract][callee-result-kind/missing]: callee={key:?}"))?;
        let early = row.kind.as_ref().and_then(|evidence| evidence.class.invoke_result());
        if early == completed || completed == Some(Kind::I64) && row.source_i64 {
            return Ok(completed);
        }
        if matches!(completed, Some(Kind::OwnedString | Kind::NullableText | Kind::OwnedDynamicCarrier)) {
            if early.is_none() {
                return Ok(completed);
            }
            return Err(format!("[freeze:contract][callee-result-kind/conflict]: callee={key:?} source={early:?} completed={completed:?}"));
        }
        Ok(None)
    }

    pub(super) fn bind(
        self: &Rc<Self>, batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1, facts: &OrdinaryNewResultClassClaimsV1,
        scalar: &BorrowedResultCohortV1, ingress: &Result<PreparedBorrowedFormalIngressV1, String>,
    ) -> Result<(), String> {
        let mut rows: BTreeMap<_, _> = self.static_rows.keys().map(|key| (key.clone(), ResultRowV1 {
            kind: self.normal_result_abi(key)
                .map(|_| ResultSourceEvidenceV1::scalar(Class::OwnedDynamic))
                .or_else(|| self.static_evidence(key).and_then(ResultSourceEvidenceV1::from_static)),
            ..ResultRowV1::default()
        })).collect();
        for (key, class) in &self.static_value_classes {
            let row = rows.entry(key.clone()).or_default();
            row.corroborate(key, ResultSourceEvidenceV1::from_source_value_class(class))?;
        }
        for (key, object) in facts.iter() {
            let row = rows.entry(key.clone()).or_default();
            row.corroborate(key, ResultSourceEvidenceV1::from_object(object))?;
        }
        for declaration in batch.declarations() {
            let Some(SelectedNormalCallableKeyV1::Cataloged(key)) = selected.key_for_batch_slot(declaration.batch_slot()) else { continue; };
            let row = rows.entry(key.clone()).or_default();
            let normal = self.normal_result_abi(key);
            row.normal_i64 =
                normal.is_none() && scalar.is_normal_i64_result_v1(&declaration.owner());
            match scalar.source_result_class_v1(&declaration.owner()) {
                Some(Class::I64) if normal.is_none() => row.source_i64 = true,
                Some(Class::Bool) => row.corroborate(key, Some(ResultSourceEvidenceV1::scalar(Class::Bool)))?,
                _ => {}
            }
            if let Ok(Some(original)) = scalar.original_return_source_v1(&declaration.owner()) {
                if ingress.as_ref().is_ok_and(|ingress| original.is_text_return_v1(ingress)) {
                    row.corroborate(key, Some(ResultSourceEvidenceV1::scalar(Class::Text)))?;
                }
                if original.is_unit_candidate_v1() { row.corroborate(key, Some(ResultSourceEvidenceV1::scalar(Class::Unit)))?; }
            }
            if self.has_map_literal_exits_v1(batch, declaration.owner()) {
                row.corroborate(key, Some(ResultSourceEvidenceV1::scalar(Class::Map)))?;
            }
            match row.kind.as_ref() {
                Some(ResultSourceEvidenceV1 { class: Class::Nullable, .. }) => row.direct_nullable =
                    selected.direct_result(key, batch).is_some_and(|exits| exits.nullable),
                Some(ResultSourceEvidenceV1 { class: Class::Handle, nominal_box: Some(class) }) => {
                    if selected.direct_result(key, batch).and_then(|exits| exits.construction.as_ref()) == Some(class) {
                        row.construction_owner = batch.unique_declaration_for_owner(declaration.owner())
                            .ok().flatten().map(|row| row.owner());
                    }
                }
                _ => {}
            }
            if row.source_i64 && row.kind.as_ref().is_some_and(|kind| kind.class != Class::I64) {
                return Err(format!("[freeze:contract][callee-result-kind/conflict]: callee={key:?} source I64 vs {:?}", row.kind));
            }
        }
        self.resolved.set(rows).map_err(|_| "[freeze:contract][callee-result-kind/already-bound]".to_owned())?;
        facts.bind_result_catalog_v1(Rc::clone(self))
    }
}

impl QualifiedStaticCallClaimIndexV1 {
    pub(super) fn bind_result_kinds_v1(
        &self, batch: &VerifiedResolvedCallableSemanticBatchV1, selected: &VerifiedSelectedCallableBatchMapV1,
        facts: &OrdinaryNewResultClassClaimsV1, scalar: &BorrowedResultCohortV1,
        ingress: &Result<PreparedBorrowedFormalIngressV1, String>,
    ) -> Result<(), String> {
        self.result_catalog().bind(batch, selected, facts, scalar, ingress)
    }
}
