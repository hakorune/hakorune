//! Branch value observations over the existing source and physical join owners.
#[path = "expression_branch_geometry.rs"]
mod geometry;
use super::*;
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use geometry::BranchPhiPhysicalV1;
use std::rc::Rc;
pub(in crate::mir) use geometry::{BranchEmissionTableV1, BranchPointRoleV1};
type TextObservationKeyV1 = (
    crate::mir::resolved_semantics::source_value_flow::SourceBranchIdentityV1,
    usize,
);

/// The original IfForm observation and its sole indexed Phi. This belongs to
/// the same value purpose; it is not another CFG writer or source registry.
#[derive(Debug)]
pub(in crate::mir) struct BranchScalarPhiObservationV1 {
    source:
        std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>,
    producers: [ReferenceProducerV1; 2],
    physical: BranchPhiPhysicalV1,
}

/// Exact physical observation for the ordered Normal inputs of a source Text
/// branch join. This is separate from Loop Header/After Text point purpose.
#[derive(Debug)]
pub(in crate::mir) struct BranchTextPhiObservationV1 {
    source: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>,
    physical: BranchPhiPhysicalV1,
}
/// A non-owning branch value retains every original incoming and the SAME
/// indexed SSA writer. Neither a Home nor a representative Call is issued.
#[derive(Debug)]
enum ReadPhiSourceV1 {
    Single {
        source: crate::mir::resolved_semantics::home_new_prefix::BranchCallResultSourceV1,
        loan: crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1,
    },
    Flow(std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BorrowedReadFlowV1>),
}
#[derive(Debug)]
pub(in crate::mir) struct BranchReadPhiObservationV1 {
    source: ReadPhiSourceV1,
    physical: BranchPhiPhysicalV1,
}
impl BranchReadPhiObservationV1 {
    pub(in crate::mir) fn binding(&self) -> crate::mir::resolved_semantics::BindingRefV1 {
        match &self.source {
            ReadPhiSourceV1::Single { source, .. } => source.binding(),
            ReadPhiSourceV1::Flow(source) => source.binding(),
        }
    }
    pub(in crate::mir) fn matches_read_v1(
        &self,
        read: &crate::mir::resolved_semantics::home_new_prefix::BorrowedResultReadV1,
    ) -> bool {
        matches!(&self.source, ReadPhiSourceV1::Single { source, .. } if source.matches_read_v1(read))
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1> {
        &self.physical.relation
    }
    fn input_loans_v1(
        &self,
    ) -> Result<
        Vec<&crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1>,
        String,
    > {
        let mut loans = Vec::with_capacity(self.physical.inputs.len());
        for (index, input) in self.physical.inputs.iter().enumerate() {
            if input.binding_value().0 != self.binding() {
                return Err(freeze("expression/reference-source-node"));
            }
            let (loan, expression) = match &self.source {
                ReadPhiSourceV1::Single { source, loan } => {
                    (loan, source.incoming_expression_v1(index))
                }
                ReadPhiSourceV1::Flow(source) => {
                    let incoming = source
                        .incoming_loans(index)
                        .ok_or_else(|| freeze("expression/reference-source-node"))?;
                    if incoming.len() != 1 {
                        return Err(freeze("expression/reference-source-node"));
                    }
                    (incoming[0], source.incoming_expression(index))
                }
            };
            if !loan.is_declared_read_v1() {
                return Err(freeze("expression/reference-source-node"));
            }
            if let Some(frame) = input.source_declared_read_rebind_v1()? {
                if expression != frame.source().nodes().first().map(|node| node.site())
                    || frame
                        .declared_read_v1()
                        .is_none_or(|read| read.source() != loan)
                {
                    return Err(freeze("expression/reference-source-node"));
                }
            }
            loans.push(loan);
        }
        Ok(loans)
    }
    pub(in crate::mir) fn original_pair_v1(
        &self,
        loan: &crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<[Binding; 2], String> {
        let ReadPhiSourceV1::Single {
            source,
            loan: original_loan,
        } = &self.source
        else {
            return Err(freeze("expression/reference-source-node"));
        };
        if original_loan != loan
            || source.producer() != loan.call()
            || source.destination() != loan.destination()
            || source.incoming().is_none()
        {
            return Err(freeze("expression/reference-source-node"));
        }
        let mut original = None;
        for (input, expected) in self.physical.inputs.iter().zip(self.input_loans_v1()?) {
            let (_, pair) = context.declared_result_binding_v1(expected, input)?;
            if original.as_ref().is_some_and(|previous| previous != &pair) {
                return Err(freeze("expression/reference-source-node"));
            }
            original = Some(pair);
        }
        original.ok_or_else(|| freeze("expression/reference-source-node"))
    }
    pub(in crate::mir) fn flow_definition_v1(
        &self,
        read: &crate::mir::resolved_semantics::home_new_prefix::BorrowedFlowReadV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<Binding, String> {
        let ReadPhiSourceV1::Flow(source) = &self.source else {
            return Err(freeze("expression/reference-source-node"));
        };
        if source != read.source() {
            return Err(freeze("expression/reference-source-node"));
        }
        for (input, loan) in self.physical.inputs.iter().zip(self.input_loans_v1()?) {
            context.declared_result_binding_v1(loan, input)?;
        }
        self.physical.relation.identity_phi_binding_v1().cloned()
    }
    pub(in crate::mir) fn corroborates_phi_v1(
        &self,
        loan: &crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1,
        row: &Binding,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: &Finished,
    ) -> Result<bool, String> {
        if !self
            .input_loans_v1()?
            .into_iter()
            .any(|original| original == loan)
            || finishing
                .relation_binding(function, self.physical.relation.identity_phi_binding_v1()?)?
                .as_ref()
                != Some(row)
        {
            return Ok(false);
        }
        self.validate_v1(context, function, Some(finishing))?;
        Ok(true)
    }
    pub(in crate::mir) fn validate_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        if let ReadPhiSourceV1::Single { loan, .. } = &self.source {
            self.original_pair_v1(loan, context)?;
        }
        self.physical.validate(
            &FunctionVerificationGeometry::new(function),
            finishing,
            "expression/reference-source-node",
        )?;
        for (input, loan) in self.physical.inputs.iter().zip(self.input_loans_v1()?) {
            context.validate_declared_read_transport_v1(loan, input, function, finishing)?;
        }
        Ok(())
    }
    pub(super) fn append_read_dependencies_v1(
        &self,
        context: CallValidationContextV1<'_>,
        rows: &mut Vec<Binding>,
    ) -> Result<(), String> {
        rows.extend_from_slice(self.physical.pending.bindings());
        self.physical
            .pending
            .relation()
            .append_observed_bindings_v1(rows);
        rows.push(self.physical.branch.clone());
        rows.extend_from_slice(&self.physical.jumps);
        for (input, loan) in self.physical.inputs.iter().zip(self.input_loans_v1()?) {
            context.append_declared_read_dependencies_v1(loan, input, rows)?;
        }
        self.physical.relation.append_observed_bindings_v1(rows);
        Ok(())
    }
    pub(in crate::mir) fn prepare_v1(
        source: crate::mir::resolved_semantics::home_new_prefix::BranchCallResultSourceV1,
        loan: crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [Option<BasicBlockId>; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<Self>, String> {
        Self::prepare_source_v1(
            ReadPhiSourceV1::Single { source, loan },
            pending,
            branch,
            exits,
            inputs,
            relation,
            context,
            function,
        )
    }
    pub(in crate::mir) fn prepare_flow_v1(
        source: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BorrowedReadFlowV1>,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [Option<BasicBlockId>; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<Self>, String> {
        Self::prepare_source_v1(
            ReadPhiSourceV1::Flow(source),
            pending,
            branch,
            exits,
            inputs,
            relation,
            context,
            function,
        )
    }
    fn prepare_source_v1(
        source: ReadPhiSourceV1,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [Option<BasicBlockId>; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<Self>, String> {
        let [Some(left), Some(right)] = exits else {
            return Err(freeze("expression/reference-source-node"));
        };
        let jump = |block| {
            function
                .blocks
                .get(&block)
                .and_then(|body| body.terminator.as_ref())
                .filter(|row| matches!(row, MirInstruction::Jump { .. }))
                .map(|row| (block, row.clone()))
                .ok_or_else(|| freeze("expression/reference-source-node"))
        };
        let observed = std::rc::Rc::new(Self {
            source,
            physical: BranchPhiPhysicalV1 {
                pending,
                branch,
                exits: [left, right],
                jumps: [jump(left)?, jump(right)?],
                inputs,
                relation,
            },
        });
        observed.validate_v1(context, function, None)?;
        Ok(observed)
    }
}

impl BranchTextPhiObservationV1 {
    pub(in crate::mir) fn end_operation_v1(&self) -> crate::mir::instruction::InvokeOperation {
        use crate::mir::instruction::{InvokeOperation, StringInvokeOperation};
        InvokeOperation::String(StringInvokeOperation::EndIfOwned {
            value: self.physical.relation.values().0,
        })
    }

    pub(in crate::mir) fn pending(
        &self,
    ) -> &std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1> {
        &self.physical.pending
    }
    pub(in crate::mir) fn source(
        &self,
    ) -> &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>
    {
        &self.source
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1> {
        &self.physical.relation
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        context.ledger().with_physical_geometry_v1(
            function,
            finishing,
            context.is_finalized(),
            |geometry, _| {
                self.validate_in_query(
                    context,
                    function,
                    finishing,
                    geometry,
                    &mut std::collections::BTreeSet::new(),
                    &mut std::collections::BTreeMap::new(),
                )
            },
        )
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn normal_inputs_v1(
        &self,
    ) -> [(BasicBlockId, ValueId); 2] {
        std::array::from_fn(|index| {
            (
                self.physical.exits[index],
                self.physical.inputs[index].binding_value().1,
            )
        })
    }

    fn validate_in_query(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
        geometry: &FunctionVerificationGeometry<'_>,
        active: &mut std::collections::BTreeSet<TextObservationKeyV1>,
        completed: &mut std::collections::BTreeMap<TextObservationKeyV1, ()>,
    ) -> Result<(), String> {
        // Same source alone cannot prove a different physical receipt.
        crate::mir::resolved_semantics::source_value_flow::with_completed_source_node_v1(
            (self.source.identity_v1(), self as *const _ as usize),
            active,
            completed,
            || freeze("expression/text-producer-kind"),
            |active, completed| {
                context
                    .ledger()
                    .require_branch_text_source_v1(&self.source)?;
                self.physical
                    .validate(geometry, finishing, "expression/text-producer-kind")?;
                for (index, (_, _, source)) in self.source.incoming().iter().enumerate() {
                    ExpressionReferenceReadV1::validate_text_binding_with_branches_v2(
                        self.source.binding(),
                        source,
                        &self.physical.inputs[index],
                        context,
                        function,
                        finishing,
                        &mut |child| {
                            child.validate_in_query(
                                context, function, finishing, geometry, active, completed,
                            )
                        },
                    )?;
                }
                Ok(())
            },
        )
    }
}

/// The checked acquisition emitted before a Normal branch can feed its Phi.
#[derive(Debug)]
pub(in crate::mir) struct BranchDynamicAcquisitionV1 {
    pub(in crate::mir) input: BindingValueObservationV2,
    pub(in crate::mir) pair: [Binding; 2],
    pub(in crate::mir) bindings: Vec<Binding>,
    pub(in crate::mir) earlier: Vec<ValueId>,
    pub(in crate::mir) carrier_reads: Vec<BindingValueObservationV2>,
}

/// The ownership Phi and the existing value Phi have the same ordered
/// Normal predecessors. Source ownership determines each incoming flag.
#[derive(Debug)]
pub(in crate::mir) struct BranchDynamicPhiObservationV1 {
    source: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
    physical: BranchPhiPhysicalV1,
    ownership: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
    flags: [Binding; 2],
    acquisitions: [Option<BranchDynamicAcquisitionV1>; 2],
}

impl BranchDynamicPhiObservationV1 {
    pub(in crate::mir) fn source(&self) -> &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1> {
        &self.source
    }
    pub(in crate::mir) fn relation(&self) -> &std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1> {
        &self.physical.relation
    }
    pub(in crate::mir) fn ownership(&self) -> ValueId { self.ownership.values().0 }
    pub(in crate::mir) fn pending(&self) -> &std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1> {
        &self.physical.pending
    }
    pub(in crate::mir) fn ownership_binding_v2(&self) -> Result<&Binding, String> {
        self.ownership.identity_phi_binding_v1()
    }

    pub(in crate::mir) fn ownership_bindings_v1(&self) -> Result<Vec<&Binding>, String> {
        let mut owned = vec![self.ownership_binding_v2()?];
        for (flag, (_, _, input)) in self.flags.iter().zip(self.source.incoming()) {
            if input.transferred_branch_v2().is_none() {
                owned.push(flag);
            }
        }
        Ok(owned)
    }

    pub(in crate::mir) fn acquisition_bindings(&self) -> impl Iterator<Item = &Binding> {
        self.acquisitions.iter().flatten()
            .flat_map(|acquisition| acquisition.bindings.iter())
    }

    pub(in crate::mir) fn acquisition_at(&self, arm: usize) -> Option<&BranchDynamicAcquisitionV1> {
        self.acquisitions.get(arm)?.as_ref()
    }

    pub(in crate::mir) fn normal_exits(&self) -> [BasicBlockId; 2] {
        self.physical.exits
    }

    pub(in crate::mir) fn validate(
        self: &Rc<Self>, context: CallValidationContextV1<'_>, function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        let reason = "source-loop/dynamic-branch-correlation";
        context.ledger().require_branch_dynamic_source_v1(&self.source)?;
        context.ledger().with_physical_geometry_v1(function, finishing, context.is_finalized(), |geometry, completed| {
            let key = Rc::as_ptr(self).cast::<()>();
            match completed.borrow().get(&key).map(Option::is_some) {
                Some(true) => return Ok(()),
                Some(false) => return Err(freeze(reason)),
                None => {}
            }
            completed.borrow_mut().insert(key, None);
            let validated = self.validate_geometry_v1(context, function, finishing, geometry, reason);
            let mut completed = completed.borrow_mut();
            if validated.is_ok() {
                completed.insert(key, Some(Rc::clone(self) as Rc<dyn std::any::Any>));
            } else {
                completed.remove(&key);
            }
            validated
        })
    }

    fn validate_geometry_v1(
        &self, context: CallValidationContextV1<'_>, function: &MirFunction, finishing: Option<&Finished>,
        geometry: &FunctionVerificationGeometry<'_>, reason: &'static str,
    ) -> Result<(), String> {
        self.physical.validate(geometry, finishing, reason)?;
        self.ownership.require_completed_v1()?;
        let project = |row: &Binding| {
            geometry::projected_branch_binding_v1(geometry, finishing, row, reason, || {
                if row.1.dst_value().is_some() {
                    geometry.matches_exact_definition(row.0, &row.1, true)
                } else {
                    geometry.blocks.get(&row.0).and_then(|block| block.terminator.as_ref()) == Some(&row.1)
                }
            })
        };
        self.ownership.verify_projected_with_geometry(geometry, &mut |row| project(row))?;
        let carrier = project(self.physical.relation.identity_phi_binding_v1()?)?
            .ok_or_else(|| freeze(reason))?;
        let flag = project(self.ownership.identity_phi_binding_v1()?)?
            .ok_or_else(|| freeze(reason))?;
        let (then_entry, else_entry) = self.physical.pending.arms();
        let entries = [then_entry, else_entry].map(|block| {
            geometry::finished_or_original_block_v1(finishing, block)
        });
        let mut expected = Vec::with_capacity(2);
        for (index, (_, _, input)) in self.source.incoming().iter().enumerate() {
            let proof = project(&self.flags[index])?.ok_or_else(|| freeze(reason))?;
            let predecessor = geometry::finished_or_original_block_v1(
                finishing, self.physical.exits[index],
            );
            let flag_value = if let Some(source) = input.transferred_branch_v2() {
                let original = context.ledger().branch_dynamic_observation_v1(source)?;
                if original.ownership_binding_v2()? != &self.flags[index]
                    || proof.1.dst_value() != Some(original.ownership())
                    || self.physical.inputs[index].binding_value().1 != original.relation().values().0
                {
                    return Err(freeze(reason));
                }
                original.ownership()
            } else {
                let MirInstruction::Const { dst, value: crate::mir::ConstValue::Bool(owned) } = proof.1 else {
                    return Err(freeze(reason));
                };
                if proof.0 != predecessor || owned != input.owns() {
                    return Err(freeze(reason));
                }
                dst
            };
            expected.push((predecessor, flag_value));
            let edge = &self.physical.inputs[index];
            if let Some(acquisition) = &self.acquisitions[index] {
                acquisition.validate(&self.source, index, edge.binding_value(), entries[index], predecessor,
                    context, function, finishing, geometry, &project)?;
            } else {
                ExpressionReferenceReadV1::validate_dynamic_binding_v2(
                    self.source.binding(), input.carrier().ok_or_else(|| freeze(reason))?,
                    edge, context, function, finishing,
                )?;
            }
        }
        expected.sort_by_key(|edge| edge.0);
        if flag.0 != carrier.0 || !matches!(flag.1, MirInstruction::Phi { dst, ref inputs, .. }
            if dst == self.ownership() && inputs.as_slice() == expected)
        {
            return Err(freeze(reason));
        }
        Ok(())
    }
}

impl ExpressionReferenceReadV1 {
    pub(in crate::mir) fn prepare_branch_dynamic_phi_v1(
        source: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [BasicBlockId; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        ownership: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        flags: [Binding; 2],
        acquisitions: [Option<BranchDynamicAcquisitionV1>; 2],
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<BranchDynamicPhiObservationV1>, String> {
        let observed = std::rc::Rc::new(BranchDynamicPhiObservationV1 {
            source, ownership, flags, acquisitions,
            physical: BranchPhiPhysicalV1 { pending, branch, exits, inputs, relation,
                jumps: branch_exit_jumps_v1(function, exits)? },
        });
        observed.validate(context, function, None)?;
        Ok(observed)
    }
}

impl BranchScalarPhiObservationV1 {
    pub(in crate::mir) fn pending(
        &self,
    ) -> &std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1> {
        &self.physical.pending
    }
    pub(in crate::mir) fn source(
        &self,
    ) -> &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>
    {
        &self.source
    }
    pub(in crate::mir) fn relation(
        &self,
    ) -> &std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1> {
        &self.physical.relation
    }
    pub(in crate::mir) fn validate(
        self: &std::rc::Rc<Self>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        context.ledger().with_physical_geometry_v1(
            function,
            finishing,
            context.is_finalized(),
            |geometry, completed| {
                // A query borrows exactly one immutable MIR/context/projection. Every
                // read edge is checked; only completed shared observation bodies reuse
                // that query's successful geometry/children check.
                let mut pending = vec![(std::rc::Rc::clone(self), false)];
                let mut active = std::collections::BTreeSet::new();

                while let Some((point, exiting)) = pending.pop() {
                    let key = std::rc::Rc::as_ptr(&point).cast::<()>();
                    if exiting {
                        active.remove(&key);
                        completed.borrow_mut().insert(key, Some(point));
                        continue;
                    }
                    if completed.borrow().contains_key(&key) {
                        continue;
                    }
                    if !active.insert(key) {
                        return Err(freeze("expression/scalar-producer-kind"));
                    }
                    context
                        .ledger()
                        .require_branch_scalar_source_v1(&point.source)?;
                    point.physical.validate(
                        geometry,
                        finishing,
                        "expression/scalar-producer-kind",
                    )?;
                    let mut children = Vec::new();
                    for (index, (_, _, source)) in point.source.incoming().iter().enumerate() {
                        validate_scalar_binding_observation_with_branches_v1(
                            point.source.binding(),
                            source,
                            &point.physical.inputs[index],
                            &point.producers[index],
                            context,
                            function,
                            finishing,
                            &mut |child| {
                                children.push(std::rc::Rc::clone(child));
                                Ok(())
                            },
                        )?;
                    }
                    pending.push((point, true));
                    pending.extend(children.into_iter().rev().map(|child| (child, false)));
                }
                Ok(())
            },
        )
    }
}
pub(super) fn validate_scalar_binding_observation_v1(
    binding: crate::mir::resolved_semantics::BindingRefV1,
    source: &Producer,
    read: &BindingValueObservationV2,
    producer: &ReferenceProducerV1,
    context: CallValidationContextV1<'_>,
    function: &MirFunction,
    finishing: Option<&Finished>,
) -> Result<(), String> {
    validate_scalar_binding_observation_with_branches_v1(
        binding,
        source,
        read,
        producer,
        context,
        function,
        finishing,
        &mut |point| point.validate(context, function, finishing),
    )
}

pub(super) fn validate_scalar_binding_observation_with_branches_v1(
    binding: crate::mir::resolved_semantics::BindingRefV1,
    source: &Producer,
    read: &BindingValueObservationV2,
    producer: &ReferenceProducerV1,
    context: CallValidationContextV1<'_>,
    function: &MirFunction,
    finishing: Option<&Finished>,
    branches: &mut impl FnMut(&std::rc::Rc<BranchScalarPhiObservationV1>) -> Result<(), String>,
) -> Result<(), String> {
    validate_entry_layout(binding, source, producer, context, function)?;
    if let Producer::CheckedInteger(source) = source {
        let (block, instruction) =
            crate::mir::function::integer_comparison_record::ComparisonBinding::normal_binding_for_source(
                function, source,
            )
            .ok_or_else(|| freeze("expression/checked-integer-comparison"))?;
        let block = *block;
        let value = read
            .value_for(binding.owner(), binding)
            .map_err(|error| error.to_string())?;
        if source.site().owner() != binding.owner()
            || instruction.dst_value() != Some(value)
            || !matches!(producer, ReferenceProducerV1::Definition((at, row)) if *at == block && row == instruction)
        {
            return Err(freeze("expression/checked-integer-origin"));
        }
    } else {
        validate_scalar_origin(binding, source, read, producer, context)?;
    }
    let finite_initializer_entry = matches!((source, producer),
        (Producer::Initializer(frame), ReferenceProducerV1::Entry(_))
            if matches!(frame.evaluation().references().get(&0), Some(Reference::FiniteEntry { .. })));
    if let (Producer::Initializer(frame), ReferenceProducerV1::Entry(entry)) = (source, producer) {
        if finite_initializer_entry {
            validate_initializer_finite_entry_v1(frame, read, *entry, context, function)?;
        }
    }
    if matches!(source, Producer::BranchNormal(_)) {
        let point = read.loan_scalar_join_v1(source)?;
        point
            .branch()
            .ok_or_else(|| freeze("expression/scalar-producer-kind"))?;
    }
    if let Some(projection) = finishing {
        // The retained producer owns this obligation, including a Branch
        // forwarded through a BindingRebind rather than a direct Branch source.
        if let ReferenceProducerV1::Branch(point) = producer {
            branches(point)?;
        }
        if let ReferenceProducerV1::Phi(point) = producer {
            point.require_completed_v1()?;
            context
                .ledger()
                .verify_relation_geometry_v1(point, function, Some(projection))?;
        }
        context.ledger().with_function_geometry_v1(function, |geometry| -> Result<(), String> {
            if let ReferenceProducerV1::Definition(row) = producer {
                projection.relation_binding_with_geometry(geometry, row)?;
            }
            for row in read.original_copy_dependencies_v1()? {
                projection.relation_binding_with_geometry(geometry, row)?;
            }
            Ok(())
        })?;
    } else if !finite_initializer_entry {
        validate_dependencies_with_branches_v1(read, producer, context, function, branches)?;
    }
    Ok(())
}
fn branch_exit_jumps_v1(
    function: &MirFunction,
    [then_exit, else_exit]: [BasicBlockId; 2],
) -> Result<[Binding; 2], String> {
    let jump = |block| {
        function
            .blocks
            .get(&block)
            .and_then(|body| body.terminator.clone())
            .map(|row| (block, row))
            .ok_or_else(|| freeze("expression/reference-dependency-missing"))
    };
    Ok([jump(then_exit)?, jump(else_exit)?])
}

impl ExpressionReferenceReadV1 {
    pub(in crate::mir) fn prepare_branch_text_phi_v1(
        source: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1,
        >,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [Option<BasicBlockId>; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<BranchTextPhiObservationV1>, String> {
        context.ledger().require_branch_text_source_v1(&source)?;
        let [Some(then_exit), Some(else_exit)] = exits else {
            return Err(freeze("expression/text-producer-kind"));
        };
        let exits = [then_exit, else_exit];
        let observed = std::rc::Rc::new(BranchTextPhiObservationV1 {
            source,
            physical: BranchPhiPhysicalV1 {
                pending,
                branch,
                exits,
                jumps: branch_exit_jumps_v1(function, exits)?,
                inputs,
                relation,
            },
        });
        observed.validate(context, function, None)?;
        Ok(observed)
    }

    pub(in crate::mir) fn prepare_branch_scalar_phi_v1(
        source: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1,
        >,
        pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
        branch: Binding,
        exits: [Option<BasicBlockId>; 2],
        inputs: [BindingValueObservationV2; 2],
        relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<std::rc::Rc<BranchScalarPhiObservationV1>, String> {
        let _physical_scope =
            context
                .ledger()
                .physical_validation_scope_v1(function, None, context.is_finalized());
        context.ledger().require_branch_scalar_source_v1(&source)?;
        let [Some(then_exit), Some(else_exit)] = exits else {
            return Err(freeze("expression/scalar-producer-kind"));
        };
        let producers = [
            prepare_scalar_binding_producer(
                source.binding(),
                &source.incoming()[0].2,
                &inputs[0],
                context,
                function,
            )?,
            prepare_scalar_binding_producer(
                source.binding(),
                &source.incoming()[1].2,
                &inputs[1],
                context,
                function,
            )?,
        ];
        let exits = [then_exit, else_exit];
        let observed = std::rc::Rc::new(BranchScalarPhiObservationV1 {
            source,
            producers,
            physical: BranchPhiPhysicalV1 {
                pending,
                branch,
                exits,
                jumps: branch_exit_jumps_v1(function, exits)?,
                inputs,
                relation,
            },
        });
        observed.validate(context, function, None)?;
        Ok(observed)
    }
}

#[cfg(test)]
mod acquisition_order_tests {
    use super::*;
    impl ExpressionReferenceReadV1 {
        pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn assert_branch_acquisition_order(
            ledger: &OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1, draft: &MirFunction,
        ) {
            for reverse in [false, true] {
                let mut changed = draft.clone();
                let mut records = ledger.branch_emissions.0.borrow_mut();
                let row = records.values_mut().find(|row| row.dynamic.len() == 2).unwrap();
                let originals = std::mem::take(&mut row.dynamic);
                let mut ordered: Vec<_> = originals.values().collect();
                ordered.sort_by_key(|point| point.acquisition_at(1).unwrap().earlier.len());
                let first = ordered[0].acquisition_at(1).unwrap();
                let second = ordered[1].acquisition_at(1).unwrap();
                let id = |point: &BranchDynamicAcquisitionV1| point.pair[1].1.dst_value().unwrap();
                assert_eq!(second.earlier, [id(first)]);
                let mut position = [first.pair.clone(), second.pair.clone()];
                let MirInstruction::Invoke { fault_landing, .. } = second.pair[0].1 else { unreachable!() };
                let cleanup = changed.blocks.get_mut(&fault_landing).unwrap();
                let old_end = cleanup.terminator.clone().unwrap();
                let MirInstruction::Invoke {
                    operation: crate::mir::instruction::InvokeOperation::DynamicCarrierEnd { carrier },
                    normal_landing, fault_landing: on_end_fault, ..
                } = old_end else { panic!("the first successful acquisition is ended here") };
                assert_eq!(carrier, id(first));
                if reverse {
                    for (index, destination) in position.iter_mut().enumerate() {
                        let other = [second, first][index];
                        let MirInstruction::Invoke { operation, .. } = &mut destination[0].1 else { unreachable!() };
                        let MirInstruction::Invoke { operation: expected, .. } = &other.pair[0].1 else { unreachable!() };
                        *operation = expected.clone();
                        let MirInstruction::InvokeNormalResult { dst, .. } = &mut destination[1].1 else { unreachable!() };
                        *dst = id(other);
                    }
                    let mut end = old_end.clone();
                    end.rewrite_value_uses(|value| if *value == id(first) { *value = id(second) });
                    cleanup.set_terminator(end);
                } else {
                    let continuation = changed.blocks[&normal_landing].terminator.clone().unwrap();
                    assert_eq!(changed.blocks[&on_end_fault].terminator.as_ref(), Some(&continuation));
                    changed.blocks.get_mut(&fault_landing).unwrap().set_terminator(continuation);
                    changed.blocks.remove(&normal_landing);
                    changed.blocks.remove(&on_end_fault);
                }
                for pair in &position {
                    changed.blocks.get_mut(&pair[0].0).unwrap().set_terminator(pair[0].1.clone());
                    changed.blocks.get_mut(&pair[1].0).unwrap().instructions[0] = pair[1].1.clone();
                }
                for (index, point) in ordered.into_iter().enumerate() {
                    let slot = if reverse { 1 - index } else { index };
                    let mut bindings = [first, second][slot].bindings.clone();
                    bindings.retain_mut(|binding| {
                        if let Some(row) = changed.blocks.get(&binding.0) {
                            if row.terminator.as_ref() == Some(&binding.1) || row.instructions.contains(&binding.1) {
                                return true;
                            }
                            if let Some(index) = [first, second][slot].pair.iter().position(|row| row == binding) {
                                *binding = position[slot][index].clone();
                                return true;
                            }
                            if binding.0 == fault_landing {
                                binding.1 = row.terminator.clone().unwrap();
                                return true;
                            }
                        }
                        false
                    });
                    let original = point.acquisition_at(1).unwrap();
                    let physical = &point.physical;
                    let replacement = Rc::new(BranchDynamicPhiObservationV1 {
                        source: point.source.clone(),
                        physical: BranchPhiPhysicalV1 {
                            pending: physical.pending.clone(), branch: physical.branch.clone(),
                            exits: physical.exits, jumps: physical.jumps.clone(),
                            inputs: physical.inputs.clone(), relation: physical.relation.clone(),
                        },
                        ownership: point.ownership.clone(),
                        flags: point.flags.clone(),
                        acquisitions: [None, Some(BranchDynamicAcquisitionV1 {
                            input: original.input.clone(),
                            pair: position[slot].clone(),
                            bindings,
                            earlier: if reverse && slot == 1 { vec![id(second)] } else { Vec::new() },
                            carrier_reads: original.carrier_reads.clone(),
                        })],
                    });
                    row.dynamic.insert(point.source.binding(), replacement);
                }
                let points: Vec<_> = row.dynamic.values().cloned().collect();
                drop(records);
                changed.update_cfg();
                let context = CallValidationContextV1::Lowering(ledger);
                for point in points {
                    point.validate(context, &changed, None).unwrap();
                }
                let error = ledger.capture_owner_physical_boundary_v1(owner, &changed).unwrap_err();
                assert!(error.contains("if-form/merge-census"), "reverse={reverse}: {error}");
                ledger.branch_emissions.0.borrow_mut().values_mut()
                    .find(|row| row.dynamic.len() == 2).unwrap().dynamic = originals;
            }
        }
    }
}
