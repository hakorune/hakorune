//! Original local materialization evidence travels with the existing value slot.
use super::*;
use crate::mir::builder::ssa::local::LocalSsaPhysicalRelationV1;
use crate::mir::builder::stmts::{local_initializer_operands, CompletedLocalBindingV1};
use crate::mir::{BasicBlockId, MirInstruction};

#[derive(Debug, Clone)]
enum LocalProducerPurposeV1 {
    ScalarJoin(Rc<ScalarJoinPointValueV1>),
    TextJoin(Rc<TextJoinPointValueV1>),
    BranchText(Rc<crate::mir::normal_callable_semantic_package::BranchTextPhiObservationV1>),
    BranchRead(Rc<crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1>),
    DynamicJoin(Rc<DynamicJoinPointValueV1>),
    Initializer,
    BindingRebind(
        std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
    ),
}
impl PartialEq for LocalProducerPurposeV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Initializer, Self::Initializer) => true,
            (Self::ScalarJoin(a), Self::ScalarJoin(b)) => Rc::ptr_eq(a, b),
            (Self::TextJoin(a), Self::TextJoin(b)) => Rc::ptr_eq(a, b),
            (Self::BranchText(a), Self::BranchText(b)) => Rc::ptr_eq(a, b),
            (Self::BranchRead(a), Self::BranchRead(b)) => Rc::ptr_eq(a, b),
            (Self::DynamicJoin(a), Self::DynamicJoin(b)) => Rc::ptr_eq(a, b),
            (Self::BindingRebind(a), Self::BindingRebind(b)) => std::rc::Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
/// Corroborate the same primary Phi for Header and After. A Header can
/// still be open while the backedge is written; an After is complete.
fn verify_loop_point_phi(
    relation: &LocalSsaPhysicalRelationV1,
    completed: bool,
    function: &crate::mir::MirFunction,
) -> Result<BasicBlockId, String> {
    let block = relation.identity_phi_binding_v1()?.0;
    if completed {
        relation.require_completed_v1()?;
    }
    relation.verify(function)?;
    Ok(block)
}

/// An immutable source coordinate borrows the SAME indexed physical Phi.
/// This is a value purpose, not a second loop registry or a completion grant.
#[derive(Debug, Clone)]
pub(in crate::mir) struct ScalarJoinPointValueV1 {
    source: crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1,
    relation: Rc<LocalSsaPhysicalRelationV1>,
    branch: Option<Rc<crate::mir::normal_callable_semantic_package::BranchScalarPhiObservationV1>>,
}
impl PartialEq for ScalarJoinPointValueV1 {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && Rc::ptr_eq(&self.relation, &other.relation)
    }
}
impl ScalarJoinPointValueV1 {
    pub(in crate::mir::builder) fn new(
        source: crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1,
        relation: Rc<LocalSsaPhysicalRelationV1>,
        function: &crate::mir::MirFunction,
    ) -> Result<Rc<Self>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1 as Producer;
        if !matches!(source, Producer::LoopHeader(_) | Producer::LoopAfter { .. }) {
            return Err("[freeze:contract][local-read/loop-point-source-kind]".into());
        }
        verify_loop_point_phi(&relation, matches!(source, Producer::LoopAfter { .. }), function)?;
        Ok(Rc::new(Self {
            source,
            relation,
            branch: None,
        }))
    }
    pub(in crate::mir) fn from_branch_v1(
        branch: Rc<crate::mir::normal_callable_semantic_package::BranchScalarPhiObservationV1>,
    ) -> Rc<Self> {
        Rc::new(Self { source: crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1::BranchNormal(Rc::clone(branch.source())),
            relation: Rc::clone(branch.relation()), branch: Some(branch) })
    }
    pub(in crate::mir) fn branch(
        &self,
    ) -> Option<&Rc<crate::mir::normal_callable_semantic_package::BranchScalarPhiObservationV1>>
    {
        self.branch.as_ref()
    }
    pub(in crate::mir) fn binding(&self) -> BindingRefV1 {
        use crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1 as Producer;
        match &self.source {
            Producer::LoopHeader(basis) => basis.binding(),
            Producer::LoopAfter { binding, .. } => *binding,
            Producer::BranchNormal(basis) => basis.binding(),
            _ => unreachable!("constructor checked Loop purpose"),
        }
    }
    pub(in crate::mir) fn value(&self) -> ValueId {
        self.relation.values().0
    }
    pub(in crate::mir) fn source(
        &self,
    ) -> &crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1 {
        &self.source
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &Rc<LocalSsaPhysicalRelationV1> {
        &self.relation
    }
}

/// The exact typed Text descriptor PHI associated with one source Loop
/// Header/After. Its relation is by value; no pointer borrow or Home is issued.
#[derive(Debug, Clone)]
pub(in crate::mir) struct TextJoinPointValueV1 {
    source: crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1,
    relation: Rc<LocalSsaPhysicalRelationV1>,
}
impl PartialEq for TextJoinPointValueV1 {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && Rc::ptr_eq(&self.relation, &other.relation)
    }
}
impl TextJoinPointValueV1 {
    pub(in crate::mir::builder) fn new(
        source: crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1,
        relation: Rc<LocalSsaPhysicalRelationV1>,
        function: &crate::mir::MirFunction,
    ) -> Result<Rc<Self>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1 as Producer;
        if !matches!(source, Producer::Header(_) | Producer::After { .. }) {
            return Err("[freeze:contract][local-read/text-loop-point-source-kind]".into());
        }
        verify_loop_point_phi(&relation, matches!(source, Producer::After { .. }), function)?;
        Ok(Rc::new(Self { source, relation }))
    }
    pub(in crate::mir) fn binding(&self) -> BindingRefV1 {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1 as Producer;
        match &self.source {
            Producer::Header(basis) => basis.binding(),
            Producer::After { binding, .. } => *binding,
            Producer::Static { .. } | Producer::Residence(_) | Producer::BranchNormal(_) => {
                unreachable!("constructor checked Loop purpose")
            }
        }
    }
    pub(in crate::mir) fn value(&self) -> ValueId {
        self.relation.values().0
    }
    pub(in crate::mir) fn source(
        &self,
    ) -> &crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1 {
        &self.source
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &Rc<LocalSsaPhysicalRelationV1> {
        &self.relation
    }
}

/// The exact tagged pair PHI associated with one source Loop Header/After.
/// This is a physical correspondence only; source SUM remains the class owner.
#[derive(Debug, Clone)]
pub(in crate::mir) struct DynamicJoinPointValueV1 {
    source: crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1,
    relation: Rc<LocalSsaPhysicalRelationV1>,
    ownership: Option<ValueId>,
    branch: Option<Rc<crate::mir::normal_callable_semantic_package::BranchDynamicPhiObservationV1>>,
}
impl PartialEq for DynamicJoinPointValueV1 {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && Rc::ptr_eq(&self.relation, &other.relation)
            && self.ownership == other.ownership
    }
}
impl DynamicJoinPointValueV1 {
    pub(in crate::mir::builder) fn new(
        source: crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1,
        relation: Rc<LocalSsaPhysicalRelationV1>,
        ownership: Option<&LocalSsaPhysicalRelationV1>,
        function: &crate::mir::MirFunction,
    ) -> Result<Rc<Self>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        if !matches!(source, Producer::Header(_) | Producer::After { .. }) {
            return Err("[freeze:contract][local-read/dynamic-loop-point-source-kind]".into());
        }
        let completed = matches!(source, Producer::After { .. });
        let block = verify_loop_point_phi(&relation, completed, function)?;
        let ownership = ownership.map(|flag| {
            flag.verify(function)?;
            if completed {
                flag.require_completed_v1()?;
            }
            if flag.identity_phi_binding_v1()?.0 != block || flag.values().0 == relation.values().0 {
                return Err("[freeze:contract][local-read/dynamic-loop-point-source-kind]".to_owned());
            }
            Ok(flag.values().0)
        }).transpose()?;
        Ok(Rc::new(Self { source, relation, ownership, branch: None }))
    }
    pub(in crate::mir::builder) fn from_branch_v1(
        branch: Rc<crate::mir::normal_callable_semantic_package::BranchDynamicPhiObservationV1>,
    ) -> Rc<Self> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        Rc::new(Self {
            source: Producer::BranchNormal(Rc::clone(branch.source())),
            relation: Rc::clone(branch.relation()),
            ownership: Some(branch.ownership()),
            branch: Some(branch),
        })
    }
    pub(in crate::mir) fn branch(&self) -> Option<&Rc<crate::mir::normal_callable_semantic_package::BranchDynamicPhiObservationV1>> {
        self.branch.as_ref()
    }
    pub(in crate::mir) fn ownership(&self) -> Option<ValueId> { self.ownership }
    pub(in crate::mir) fn binding(&self) -> BindingRefV1 {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as Producer;
        match &self.source {
            Producer::Header(basis) => basis.binding(),
            Producer::After { binding, .. } => *binding,
            Producer::BranchNormal(source) => source.binding(),
            Producer::Source(_) | Producer::Initializer(_) | Producer::BindingRebind(_) => {
                unreachable!("constructor checked Loop purpose")
            }
        }
    }
    pub(in crate::mir) fn value(&self) -> ValueId {
        self.relation.values().0
    }
    pub(in crate::mir) fn source(
        &self,
    ) -> &crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 {
        &self.source
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &Rc<LocalSsaPhysicalRelationV1> {
        &self.relation
    }
}

#[derive(Debug, Clone, PartialEq)]
struct LocalInitializerProofV1 {
    binding: BindingRefV1,
    value: ValueId,
    copies: Vec<(BasicBlockId, MirInstruction)>,
}

impl LocalInitializerProofV1 {
    fn from_completed(binding: BindingRefV1, row: &CompletedLocalBindingV1) -> Option<Self> {
        Self::for_write(binding, row.initializer(), row.local(), row.materialization())
    }

    fn for_write(
        binding: BindingRefV1, initializer: ValueId, value: ValueId,
        materialization: Option<&(BasicBlockId, MirInstruction)>,
    ) -> Option<Self> {
        let copies = match materialization {
            Some(step) if local_initializer_operands(&step.1) == Some((initializer, value)) => vec![step.clone()],
            None if initializer == value => Vec::new(),
            _ => return None,
        };
        Some(Self { binding, value: initializer, copies })
    }

    fn loan(
        &self,
        binding: BindingRefV1,
        result: ValueId,
    ) -> Result<(ValueId, &[(BasicBlockId, MirInstruction)]), String> {
        if self.binding != binding {
            return Err("[freeze:contract][forwarded-copy/root]".into());
        }
        let mut current = self.value;
        for (index, copy) in self.copies.iter().enumerate() {
            let Some((src, dst)) = local_initializer_operands(&copy.1) else {
                return Err("[freeze:contract][forwarded-copy/instruction]".into());
            };
            if src != current || self.copies[..index].contains(copy) {
                return Err("[freeze:contract][forwarded-copy/chain]".into());
            }
            current = dst;
        }
        if current != result {
            return Err("[freeze:contract][forwarded-copy/result]".into());
        }
        Ok((self.value, &self.copies))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::mir) struct LocalProvenanceV1 {
    purpose: LocalProducerPurposeV1,
    root: BindingRefV1,
    root_value: ValueId,
    copies: Vec<(BasicBlockId, MirInstruction)>,
    local_initializer: Option<LocalInitializerProofV1>,
}

#[path = "materialized_values/local_provenance.rs"]
mod local_provenance;

#[derive(Debug, Clone)]
struct MaterializedValueV1 {
    value: ValueId,
    provenance: Option<LocalProvenanceV1>,
}

#[derive(Debug, Clone, Default)]
pub(in crate::mir::builder) struct MaterializedValuesV1 {
    entries: BTreeMap<BindingRefV1, MaterializedValueV1>,
}

impl MaterializedValuesV1 {
    pub(super) fn get(&self, binding: &BindingRefV1) -> Option<&ValueId> {
        self.entries.get(binding).map(|entry| &entry.value)
    }

    /// Every ordinary publication/rebind invalidates the old local proof.
    pub(super) fn insert(&mut self, binding: BindingRefV1, value: ValueId) -> Option<ValueId> {
        self.entries
            .insert(
                binding,
                MaterializedValueV1 {
                    value,
                    provenance: None,
                },
            )
            .map(|entry| entry.value)
    }


    pub(super) fn common_normal_provenance<'a>(
        binding: &BindingRefV1,
        normal: impl Iterator<Item = (BasicBlockId, &'a Self)>,
        value: ValueId,
        phi: Option<&crate::mir::builder::BranchBindingPhiV1>,
    ) -> Result<Option<LocalProvenanceV1>, String> {
        let mut common: Option<LocalProvenanceV1> = None;
        for (predecessor, arm) in normal {
            let Some(entry) = arm.entries.get(binding) else { return Ok(None); };
            let Some(proof) = &entry.provenance else { return Ok(None); };
            if phi.map_or(Some(value), |phi| phi.input_value(predecessor)) != Some(entry.value) {
                return Ok(None);
            }
            match &mut common {
                None => common = Some(proof.clone()),
                Some(previous) if previous.same_producer_v1(proof) => {
                    for row in &proof.copies {
                        if !previous.copies.contains(row) {
                            previous.copies.push(row.clone());
                        }
                    }
                }
                Some(_) => return Ok(None),
            }
        }
        if let (Some(proof), Some(phi)) = (&mut common, phi) {
            let row = phi.original()?;
            if row.1.dst_value() != Some(value) {
                return Err("[freeze:contract][forwarded-copy/branch-destination]".into());
            }
            proof.copies.push(row.clone());
            if proof.loan_copies(proof.root, proof.root_value, value).is_err() {
                // The incoming values do not share the same generation.
                return Ok(None);
            }
        }
        Ok(common)
    }

    pub(super) fn provenance(&self, binding: &BindingRefV1) -> Option<LocalProvenanceV1> {
        self.entries
            .get(binding)
            .and_then(|entry| entry.provenance.clone())
    }

    pub(super) fn local_provenance(
        &self,
        source: BindingRefV1,
        row: &CompletedLocalBindingV1,
    ) -> Option<LocalProvenanceV1> {
        let entry = self.entries.get(&source)?;
        if entry.value != row.initializer() {
            return None;
        }
        let proof = entry.provenance.clone().unwrap_or(LocalProvenanceV1 {
            purpose: LocalProducerPurposeV1::Initializer,
            root: source,
            root_value: entry.value,
            copies: Vec::new(),
            local_initializer: None,
        });
        Self::append_local_materialization(proof, row)
    }

    pub(super) fn initializer_provenance(
        binding: BindingRefV1,
        row: &CompletedLocalBindingV1,
    ) -> Option<LocalProvenanceV1> {
        Self::write_provenance(binding, row.initializer(), row.local(), row.materialization())
    }

    pub(super) fn write_provenance(
        binding: BindingRefV1, initializer: ValueId, value: ValueId,
        materialization: Option<&(BasicBlockId, MirInstruction)>,
    ) -> Option<LocalProvenanceV1> {
        let local = LocalInitializerProofV1::for_write(binding, initializer, value, materialization)?;
        Some(LocalProvenanceV1 {
            purpose: LocalProducerPurposeV1::Initializer,
            root: binding,
            root_value: initializer,
            copies: local.copies.clone(),
            local_initializer: Some(local),
        })
    }

    fn append_local_materialization(
        mut proof: LocalProvenanceV1,
        row: &CompletedLocalBindingV1,
    ) -> Option<LocalProvenanceV1> {
        match row.materialization() {
            Some(copy) => proof.copies.push(copy.clone()),
            None if row.local() == row.initializer() => {}
            None => return None,
        }
        Some(proof)
    }

    pub(super) fn attach_scalar_join_v1(
        &mut self,
        point: Rc<ScalarJoinPointValueV1>,
    ) -> Result<(), String> {
        self.attach_join_provenance(
            point.binding(), point.value(), LocalProducerPurposeV1::ScalarJoin(point),
            "[freeze:contract][local-read/loop-point-publication]",
        )
    }

    pub(super) fn attach_text_join_v1(
        &mut self,
        point: Rc<TextJoinPointValueV1>,
    ) -> Result<(), String> {
        self.attach_join_provenance(
            point.binding(), point.value(), LocalProducerPurposeV1::TextJoin(point),
            "[freeze:contract][local-read/text-loop-point-publication]",
        )
    }

    pub(super) fn attach_branch_read_v1(
        &mut self,
        point: Rc<crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1>,
    ) -> Result<(), String> {
        self.attach_join_provenance(
            point.binding(), point.relation().values().0, LocalProducerPurposeV1::BranchRead(point),
            "[freeze:contract][local-read/branch-publication]",
        )
    }

    pub(super) fn attach_branch_text_v1(
        &mut self,
        point: Rc<crate::mir::normal_callable_semantic_package::BranchTextPhiObservationV1>,
    ) -> Result<(), String> {
        self.attach_join_provenance(
            point.source().binding(), point.relation().values().0, LocalProducerPurposeV1::BranchText(point),
            "[freeze:contract][local-read/text-branch-publication]",
        )
    }

    pub(super) fn attach_dynamic_join_v1(
        &mut self,
        point: Rc<DynamicJoinPointValueV1>,
    ) -> Result<(), String> {
        self.attach_join_provenance(
            point.binding(), point.value(), LocalProducerPurposeV1::DynamicJoin(point),
            "[freeze:contract][local-read/dynamic-loop-point-publication]",
        )
    }

    fn attach_join_provenance(
        &mut self,
        binding: BindingRefV1,
        value: ValueId,
        purpose: LocalProducerPurposeV1,
        diagnostic: &'static str,
    ) -> Result<(), String> {
        if self.get(&binding) != Some(&value) {
            return Err(diagnostic.into());
        }
        self.attach_provenance(binding, Some(LocalProvenanceV1 {
            root: binding,
            root_value: value,
            copies: Vec::new(),
            purpose,
            local_initializer: None,
        }));
        Ok(())
    }

    pub(super) fn attach_checked_rebind(
        &mut self,
        frame: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
        >,
        value: ValueId,
    ) {
        let binding = frame.target();
        self.attach_provenance(
            binding,
            Some(LocalProvenanceV1 {
                purpose: LocalProducerPurposeV1::BindingRebind(frame),
                root: binding,
                root_value: value,
                copies: Vec::new(),
                local_initializer: None,
            }),
        );
    }

    pub(super) fn attach_provenance(
        &mut self,
        binding: BindingRefV1,
        proof: Option<LocalProvenanceV1>,
    ) {
        if let Some(entry) = self.entries.get_mut(&binding) {
            entry.provenance = proof;
        }
    }

    #[cfg(test)]
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub(super) fn remove(&mut self, binding: &BindingRefV1) -> Option<ValueId> {
        self.entries.remove(binding).map(|entry| entry.value)
    }
}

#[cfg(test)]
mod copy_loan_tests {
    use super::*;
    use crate::mir::resolved_semantics::FunctionOwnerIssuerV1;
    use hakorune_mir_core::BindingId;

    fn proof() -> LocalProvenanceV1 {
        let owner = FunctionOwnerIssuerV1::new_for_compilation()
            .unwrap()
            .issue()
            .unwrap();
        LocalProvenanceV1 {
            purpose: LocalProducerPurposeV1::Initializer,
            root: BindingRefV1::new(owner, BindingId::new(1)),
            root_value: ValueId(77),
            copies: vec![
                (
                    BasicBlockId(1),
                    MirInstruction::Copy {
                        dst: ValueId(78),
                        src: ValueId(77),
                    },
                ),
                (
                    BasicBlockId(2),
                    MirInstruction::Copy {
                        dst: ValueId(79),
                        src: ValueId(78),
                    },
                ),
            ],
            local_initializer: None,
        }
    }

    #[test]
    fn original_copy_loan_rejects_disconnected_changed_and_duplicate_dependencies() {
        for mutation in 0..6 {
            let mut proof = proof();
            match mutation {
                0 => {
                    proof.copies.remove(0);
                }
                1 => {
                    proof.copies.remove(1);
                }
                2 => {
                    proof.copies[1].1 = MirInstruction::Copy {
                        dst: ValueId(79),
                        src: ValueId(77),
                    };
                }
                3 => {
                    proof.copies[1].1 = MirInstruction::Copy {
                        dst: ValueId(80),
                        src: ValueId(78),
                    };
                }
                4 => {
                    proof.copies.push(proof.copies[1].clone());
                }
                _ => {
                    proof.copies[0].1 = MirInstruction::Return { value: None };
                }
            };
            assert!(proof
                .loan_copies(proof.root, ValueId(77), ValueId(79))
                .is_err());
        }
    }

    #[test]
    fn original_copy_loan_retains_both_blocks_and_refuses_wrong_entry_result() {
        let original = proof();
        assert_eq!(
            original
                .loan_copies(original.root, ValueId(77), ValueId(79))
                .unwrap(),
            original.copies
        );
        assert!(original
            .loan_copies(original.root, ValueId(78), ValueId(79))
            .is_err());
        assert!(original
            .loan_copies(original.root, ValueId(77), ValueId(80))
            .is_err());
        let foreign = proof();
        assert!(original
            .loan_copies(foreign.root, ValueId(77), ValueId(79))
            .is_err());
    }
}

impl CallableSemanticLoweringState {
    pub(in crate::mir::builder) fn record_checked_rebind_v1(
        &mut self,
        target: &SourceNodeSiteV1,
        frame: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
        >,
        value: ValueId,
    ) -> Result<(), String> {
        if self.assignments.get(target) != Some(&frame.target())
            || frame.source().owner() != self.owner
        {
            return Err(freeze("checked-rebind/source-target"));
        }
        self.rebind_after_read(target, value, frame.source().assignment_operation().is_some())?;
        self.values.attach_checked_rebind(frame, value);
        Ok(())
    }
}

#[cfg(test)]
impl LocalProvenanceV1 {
    pub(in crate::mir) fn assert_indexed_phi_loan_for_test(
        source: crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1,
    ) {
        use crate::mir::builder::emission::phi_lifecycle::PhiTxn;
        use crate::mir::builder::MirBuilder;
        use crate::mir::{ConstValue, MirType};
        hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
        let mut builder = MirBuilder::new();
        builder.enter_function_for_test("loop_point_loan/0".into());
        let entry = builder.function_state.current_block.unwrap();
        let initial = builder.alloc_typed(MirType::Integer);
        builder
            .emit_instruction(MirInstruction::Const {
                dst: initial,
                value: ConstValue::Integer(0),
            })
            .unwrap();
        let header = builder.next_block_id();
        builder.ensure_block_exists(header).unwrap();
        crate::mir::builder::emission::branch::emit_jump(&mut builder, header).unwrap();
        let dst = builder.alloc_typed(MirType::Integer);
        let mut txn = PhiTxn::begin("loop-point-original-phi");
        let token = txn
            .define_provisional_phi(&mut builder, header, dst, "header")
            .unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        let relation = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, dst, dst)
            .unwrap();
        let point =
            ScalarJoinPointValueV1::new(source.clone(), Rc::clone(&relation), function).unwrap();
        let ordinary = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, initial, initial)
            .unwrap();
        assert!(
            ScalarJoinPointValueV1::new(source.clone(), ordinary, function).is_err(),
            "ordinary definitions cannot become Phi purposes"
        );
        let mut values = MaterializedValuesV1::default();
        values.insert(point.binding(), dst);
        values.attach_scalar_join_v1(Rc::clone(&point)).unwrap();
        let proof = values.provenance(&point.binding()).unwrap();
        assert!(Rc::ptr_eq(
            proof.loan_scalar_join_v1(&source, dst).unwrap(),
            &point
        ));
        assert!(
            proof.loan_initializer_v1(point.binding(), dst).is_err(),
            "a Header is not its pre-loop initializer"
        );
        assert!(proof.loan_scalar_join_v1(&crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1::SignedEntry(point.binding()), dst).is_err());
        assert!(
            relation.require_completed_v1().is_err(),
            "defined is not completed"
        );
        builder.start_new_block(header).unwrap();
        let copied = builder.alloc_typed(MirType::Integer);
        let copy = MirInstruction::Copy {
            dst: copied,
            src: dst,
        };
        builder.emit_instruction(copy.clone()).unwrap();
        let receipt = CompletedLocalBindingV1::new(0, dst, copied)
            .with_materialization(Some((header, copy)))
            .unwrap();
        let alias = values.local_provenance(point.binding(), &receipt).unwrap();
        assert!(Rc::ptr_eq(
            alias.loan_scalar_join_v1(&source, copied).unwrap(),
            &point
        ));
        assert!(
            alias.loan_scalar_join_v1(&source, dst).is_err(),
            "complete Copy chain is mandatory"
        );
        txn.patch_phi_inputs(
            &mut builder,
            token,
            vec![(entry, initial)],
            "complete-original",
        )
        .unwrap();
        txn.commit(&mut builder).unwrap();
        relation.require_completed_v1().unwrap();
        relation
            .verify(builder.function_state.current_function.as_ref().unwrap())
            .unwrap();
        assert!(
            matches!(relation.identity_phi_binding_v1().unwrap().1, MirInstruction::Phi { ref inputs, .. } if inputs == &vec![(entry, initial)])
        );
        values.insert(point.binding(), initial);
        assert!(
            values.provenance(&point.binding()).is_none(),
            "ordinary rebind invalidates source point purpose"
        );
        let foreign = builder.next_block_id();
        builder.ensure_block_exists(foreign).unwrap();
        let doomed = builder.alloc_typed(MirType::Integer);
        let mut txn = PhiTxn::begin("loop-point-abort");
        txn.define_provisional_phi(&mut builder, foreign, doomed, "pending")
            .unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        let aborted = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, doomed, doomed)
            .unwrap();
        let _point = ScalarJoinPointValueV1::new(source, Rc::clone(&aborted), function).unwrap();
        assert!(txn
            .abort_on_err(&mut builder, "expected abort".into())
            .cleanup_failures()
            .is_empty());
        assert!(
            aborted.identity_phi_binding_v1().is_err(),
            "a rolled-back observation cannot be used"
        );
    }
}
