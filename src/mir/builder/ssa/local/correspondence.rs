//! Function-owned observations from the sole LocalSSA materialization writer.
//! These records carry physical provenance only, never scalar/source authority.
use crate::mir::normal_callable_semantic_package::OriginalScalarAppendV1;
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[path = "phi_definition.rs"]
mod phi_definition;
use phi_definition::{PhysicalPhiDefinitionV1, PhysicalPhiPatchV1};

pub(in crate::mir) type PhysicalBinding = (BasicBlockId, MirInstruction);

#[derive(Debug, Clone, PartialEq)]
enum Definition {
    Instruction(PhysicalBinding),
    Phi(Rc<PhysicalPhiDefinitionV1>),
    Parameter { value: ValueId, index: usize },
}

impl PartialEq for PhysicalPhiDefinitionV1 {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Definition {
    fn resolved(&self) -> Result<Self, String> {
        match self {
            Self::Phi(phi) => Ok(Self::Instruction(phi.current()?.clone())),
            _ => Ok(self.clone()),
        }
    }
    fn binding(&self) -> Option<&PhysicalBinding> {
        match self {
            Self::Instruction(row) => Some(row),
            Self::Phi(phi) => phi.current().ok(),
            _ => None,
        }
    }
}

#[derive(Debug)]
enum Step {
    Identity,
    Append(Vec<Rc<LocalSsaPhysicalRelationV1>>),
}

#[derive(Debug)]
pub(crate) struct LocalSsaPhysicalRelationV1 {
    from: ValueId,
    to: ValueId,
    source: Definition,
    target: Option<PhysicalBinding>,
    step: Step,
}

impl LocalSsaPhysicalRelationV1 {
    /// Lend only a real indexed Phi definition, retaining its writer-owned
    /// pending/completed/rollback state instead of cloning a provisional row.
    pub(in crate::mir) fn identity_phi_binding_v1(&self) -> Result<&PhysicalBinding, String> {
        if !self.is_identity_v1() {
            return Err(reject("not-identity-phi"));
        }
        match &self.source {
            Definition::Phi(phi) => phi.current(),
            _ => Err(reject("not-indexed-phi")),
        }
    }
    pub(in crate::mir) fn is_identity_v1(&self) -> bool {
        self.from == self.to && self.target.is_none() && matches!(self.step, Step::Identity)
    }
    pub(in crate::mir) fn is_indexed_phi_v1(&self) -> bool {
        self.is_identity_v1() && matches!(self.source, Definition::Phi(_))
    }
    pub(in crate::mir) fn require_completed_v1(&self) -> Result<(), String> {
        if let Definition::Phi(phi) = &self.source {
            phi.require_completed()?;
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                child.require_completed_v1()?;
            }
        }
        Ok(())
    }

    /// Resolve only a binding retained from this same writer observation.
    /// Final MIR is never a source for replacement evidence.
    pub(in crate::mir) fn resolve_observed_binding_v1(
        &self,
        original: &PhysicalBinding,
        require_completed: bool,
    ) -> Result<Option<PhysicalBinding>, String> {
        if let Definition::Phi(phi) = &self.source {
            if phi.resolves(original) {
                if require_completed {
                    phi.require_completed()?;
                }
                return Ok(Some(phi.current()?.clone()));
            }
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                if let Some(row) = child.resolve_observed_binding_v1(original, require_completed)? {
                    return Ok(Some(row));
                }
            }
        }
        Ok(None)
    }

    pub(in crate::mir) fn values(&self) -> (ValueId, ValueId) {
        (self.from, self.to)
    }

    /// Exact captured writer output; callers still need the original source loan.
    pub(in crate::mir) fn target_binding(&self) -> Option<&PhysicalBinding> {
        self.target.as_ref()
    }

    /// Exact writer output in emission order: a nested materialization precedes
    /// the instruction that consumes it. Grants no operand class.
    pub(in crate::mir) fn append_materialization_chain_v1(
        &self,
        bindings: &mut Vec<PhysicalBinding>,
    ) {
        if let Step::Append(children) = &self.step {
            for child in children {
                child.append_materialization_chain_v1(bindings);
            }
        }
        if let Some(target) = &self.target {
            if !bindings.contains(target) {
                bindings.push(target.clone());
            }
        }
    }

    /// Complete observations for an enclosing source-owned instruction census.
    /// This grants no operand class and changes no removable-binding policy.
    pub(in crate::mir) fn append_observed_bindings_v1(&self, bindings: &mut Vec<PhysicalBinding>) {
        if let Some(original) = self.source.binding() {
            if !bindings.contains(original) {
                bindings.push(original.clone());
            }
        }
        if let Some(target) = &self.target {
            if !bindings.contains(target) {
                bindings.push(target.clone());
            }
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                child.append_observed_bindings_v1(bindings);
            }
        }
    }

    pub(in crate::mir) fn append_required_bindings(&self, bindings: &mut Vec<PhysicalBinding>) {
        let mut append = |binding: &PhysicalBinding| {
            if !matches!(
                binding.1,
                MirInstruction::Const { .. } | MirInstruction::Copy { .. }
            ) && !bindings.contains(binding)
            {
                bindings.push(binding.clone());
            }
        };
        if let Some(original) = self.source.binding() {
            append(original);
        }
        if let Some(target) = &self.target {
            append(target);
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                child.append_required_bindings(bindings);
            }
        }
    }
    pub(in crate::mir) fn verify(&self, function: &MirFunction) -> Result<(), String> {
        self.verify_with_geometry(&FunctionVerificationGeometry::new(function))
    }
    pub(in crate::mir) fn verify_with_geometry(
        &self,
        function: &FunctionVerificationGeometry<'_>,
    ) -> Result<(), String> {
        if indexed_definition(function, self.from).as_ref() != Some(&self.source.resolved()?) {
            return Err(reject("original-producer"));
        }
        if let Some(target) = &self.target {
            if indexed_definition(function, self.to).as_ref()
                != Some(&Definition::Instruction(target.clone()))
            {
                return Err(reject("materialized-producer"));
            }
        }
        self.verify_shape()?;
        if let (Definition::Instruction((_, MirInstruction::Copy { .. })), Some(target)) =
            (&self.source, self.target.as_ref())
        {
            if let MirInstruction::Const {
                value: crate::mir::ConstValue::Integer(value),
                ..
            } = target.1
            {
                crate::mir::verification::utils::exact_integer_operand_origin(
                    function, self.from, target, value,
                )
                .ok_or_else(|| reject("copy-constant-origin"))?;
            }
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                child.verify_with_geometry(function)?;
            }
        }
        Ok(())
    }

    /// Borrow the same captured finishing projection; it never issues source evidence.
    pub(in crate::mir) fn verify_projected(
        &self,
        function: &MirFunction,
        project: &mut impl FnMut(&PhysicalBinding) -> Result<Option<PhysicalBinding>, String>,
    ) -> Result<(), String> {
        self.verify_projected_with_geometry(&FunctionVerificationGeometry::new(function), project)
    }

    pub(in crate::mir) fn verify_projected_with_geometry(
        &self,
        function: &FunctionVerificationGeometry<'_>,
        project: &mut impl FnMut(&PhysicalBinding) -> Result<Option<PhysicalBinding>, String>,
    ) -> Result<(), String> {
        self.verify_shape()?;
        let mut verify_binding = |original: &PhysicalBinding,
                                  cloned_compare: bool|
         -> Result<(), String> {
            match project(original)? {
                Some(mapped) => {
                    let value = mapped
                        .1
                        .dst_value()
                        .ok_or_else(|| reject("projected-dst"))?;
                    if !matches!(indexed_definition(function, value), Some(Definition::Instruction(ref actual)) if actual == &mapped)
                    {
                        return Err(format!(
                            "{} function={} original={original:?} mapped={mapped:?} actual={:?}",
                            reject("projected-producer"),
                            function.signature.name,
                            indexed_definition(function, value)
                        ));
                    }
                }
                None if matches!(
                    original.1,
                    MirInstruction::Const { .. } | MirInstruction::Copy { .. }
                ) => {}
                // A checked Append re-materializes this exact Compare using
                // its ordered child relations. Only the finishing projection
                // can certify omission of its dead original; target stays mandatory.
                None if cloned_compare && matches!(original.1, MirInstruction::Compare { .. }) => {}
                None => return Err(reject("mandatory-producer-removed")),
            }
            Ok(())
        };
        match &self.source.resolved()? {
            Definition::Instruction(original) => verify_binding(
                original,
                matches!(
                    (&self.step, &self.target),
                    (Step::Append(_), Some((_, MirInstruction::Compare { .. })))
                ),
            )?,
            Definition::Phi(_) => return Err(reject("unresolved-phi")),
            Definition::Parameter { value, index } => {
                if function.params.get(*index) != Some(value)
                    || indexed_definition(function, *value).as_ref() != Some(&self.source)
                {
                    return Err(reject("projected-parameter"));
                }
            }
        }
        if let Some(target) = &self.target {
            verify_binding(target, false)?;
        }
        if let Step::Append(children) = &self.step {
            for child in children {
                child.verify_projected_with_geometry(function, project)?;
            }
        }
        Ok(())
    }

    fn verify_shape(&self) -> Result<(), String> {
        let source = self.source.resolved()?;
        match &self.step {
            Step::Identity if self.from == self.to && self.target.is_none() => Ok(()),
            Step::Identity => Err(reject("identity")),
            Step::Append(children) => {
                let Some((_, target)) = &self.target else {
                    return Err(reject("append"));
                };
                match (&source, target) {
                    (
                        Definition::Instruction((
                            _,
                            MirInstruction::Const {
                                value: original, ..
                            },
                        )),
                        MirInstruction::Const {
                            value: returned, ..
                        },
                    ) if original == returned && children.is_empty() => Ok(()),
                    (
                        Definition::Instruction((
                            _,
                            MirInstruction::BinOp {
                                op: original_op,
                                lhs: original_lhs,
                                rhs: original_rhs,
                                ..
                            },
                        )),
                        MirInstruction::BinOp { op, lhs, rhs, .. },
                    ) if original_op == op && children.len() == 2 => {
                        if children[0].values() != (*original_lhs, *lhs)
                            || children[1].values() != (*original_rhs, *rhs)
                        {
                            return Err(reject("ordered-operands"));
                        }
                        Ok(())
                    }
                    (
                        Definition::Instruction((
                            _,
                            MirInstruction::Compare {
                                op: original_op,
                                lhs: original_lhs,
                                rhs: original_rhs,
                                ..
                            },
                        )),
                        MirInstruction::Compare { op, lhs, rhs, .. },
                    ) if original_op == op && children.len() == 2 => {
                        if children[0].values() != (*original_lhs, *lhs)
                            || children[1].values() != (*original_rhs, *rhs)
                        {
                            return Err(reject("ordered-compare-operands"));
                        }
                        Ok(())
                    }
                    (
                        Definition::Instruction((_, MirInstruction::Copy { src: original, .. })),
                        MirInstruction::Copy { src, .. },
                    ) if children.len() == 1 => {
                        if children[0].values() != (*original, *src) {
                            return Err(reject("copy-operand"));
                        }
                        Ok(())
                    }
                    (
                        Definition::Instruction((_, MirInstruction::Copy { src, .. })),
                        MirInstruction::Const {
                            value: crate::mir::ConstValue::Integer(value),
                            ..
                        },
                    ) if children.len() == 1 && children[0].from == *src => {
                        let child = &children[0];
                        let constant = child.target.as_ref().or_else(|| child.source.binding());
                        if matches!(constant, Some((_, MirInstruction::Const {
                            dst, value: crate::mir::ConstValue::Integer(actual),
                        })) if *dst == child.to && actual == value)
                        {
                            Ok(())
                        } else {
                            Err(reject("copy-constant-child"))
                        }
                    }
                    (_, MirInstruction::Copy { src, .. })
                        if *src == self.from && children.is_empty() =>
                    {
                        Ok(())
                    }
                    _ => Err(reject("append-shape")),
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub(in crate::mir) struct LocalSsaPhysicalIndexV1 {
    rows: BTreeMap<(ValueId, ValueId), Rc<LocalSsaPhysicalRelationV1>>,
    scalar_loans: BTreeMap<ValueId, Rc<OriginalScalarAppendV1>>,
    scalar_appends: BTreeMap<ValueId, (Rc<OriginalScalarAppendV1>, Rc<LocalSsaPhysicalRelationV1>)>,
    phis: BTreeMap<ValueId, Rc<PhysicalPhiDefinitionV1>>,
    /// A published Local initializer's checked integer root and its Local
    /// Copy. Reads reuse them instead of emitting the root again; this proves
    /// no type, source or finished retention.
    computed_results: BTreeSet<ValueId>,
}

impl LocalSsaPhysicalIndexV1 {
    fn require_fresh_phi_v1(&self, function: &MirFunction, dst: ValueId) -> Result<(), String> {
        if self.phis.contains_key(&dst)
            || function.params.contains(&dst)
            || function.blocks.values().any(|body| {
                body.all_instructions()
                    .any(|row| row.dst_value() == Some(dst))
            })
        {
            return Err(reject("phi-definition-origin"));
        }
        Ok(())
    }
    pub(in crate::mir::builder) fn prepare_provisional_phi_v1(
        &self,
        function: &MirFunction,
        block: BasicBlockId,
        dst: ValueId,
    ) -> Result<Rc<PhysicalPhiDefinitionV1>, String> {
        self.require_fresh_phi_v1(function, dst)?;
        Ok(Rc::new(PhysicalPhiDefinitionV1::new(block, dst)))
    }
    pub(in crate::mir::builder) fn prepare_final_phi_v1(
        &self,
        function: &MirFunction,
        binding: PhysicalBinding,
    ) -> Result<Rc<PhysicalPhiDefinitionV1>, String> {
        let MirInstruction::Phi { dst, .. } = &binding.1 else {
            return Err(reject("phi-completion-shape"));
        };
        self.require_fresh_phi_v1(function, *dst)?;
        Ok(Rc::new(PhysicalPhiDefinitionV1::final_definition(binding)))
    }
    pub(in crate::mir::builder) fn commit_phi_definition_v1(
        &mut self,
        phi: Rc<PhysicalPhiDefinitionV1>,
    ) {
        let dst = phi
            .current()
            .expect("new Phi observation is live")
            .1
            .dst_value()
            .expect("Phi defines dst");
        assert!(
            self.phis.insert(dst, phi).is_none(),
            "exclusive Phi definition preflight changed"
        );
    }

    pub(in crate::mir::builder) fn prepare_phi_patch_v1(
        &self,
        function: &MirFunction,
        binding: PhysicalBinding,
    ) -> Result<Option<PhysicalPhiPatchV1>, String> {
        let dst = binding
            .1
            .dst_value()
            .ok_or_else(|| reject("phi-completion-dst"))?;
        // Provisional observations complete once. Unborrowed final definitions
        // may be replaced by this same successful writer; loans freeze them.
        let Some(phi) = self.phis.get(&dst) else {
            return Ok(None);
        };
        let before = instruction(function, dst).ok_or_else(|| reject("phi-completion-missing"))?;
        phi.prepare(&before, binding).map(Some)
    }

    /// Lend the pending Phis of an enclosing Loop to one child-Loop scope. The
    /// child's own completion then does not require them complete; the
    /// enclosing finalized validation still does. Each must be a pending,
    /// unrolled Phi of this index.
    pub(in crate::mir::builder) fn open_ancestor_phi_obligations_v1(
        &self,
        dsts: &[ValueId],
    ) -> Result<AncestorPhiObligationsV1, String> {
        let phis = dsts
            .iter()
            .map(|dst| {
                self.phis
                    .get(dst)
                    .cloned()
                    .ok_or_else(|| reject("ancestor-phi-missing"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for phi in &phis {
            phi.current()?;
        }
        for phi in &phis {
            phi.open_ancestor_obligation();
        }
        Ok(AncestorPhiObligationsV1(phis))
    }
    pub(in crate::mir::builder) fn rollback_phi_v1(&self, dst: ValueId) {
        if let Some(phi) = self.phis.get(&dst) {
            phi.rollback();
        }
    }

    fn observed_definition(&self, geometry: &FunctionVerificationGeometry<'_>, value: ValueId) -> Option<Definition> {
        let actual = indexed_definition(geometry, value)?;
        if let Some(phi) = self.phis.get(&value) {
            if actual.binding() != phi.current().ok() {
                return None;
            }
            Some(Definition::Phi(Rc::clone(phi)))
        } else {
            Some(actual)
        }
    }

    pub(in crate::mir::builder) fn is_empty(&self) -> bool {
        self.rows.is_empty()
            && self.scalar_loans.is_empty()
            && self.scalar_appends.is_empty()
            && self.phis.is_empty()
            && self.computed_results.is_empty()
    }
    pub(in crate::mir::builder) fn loan(
        &mut self,
        function: &MirFunction,
        from: ValueId,
        to: ValueId,
    ) -> Option<Rc<LocalSsaPhysicalRelationV1>> {
        self.loan_with_geometry(&FunctionVerificationGeometry::new(function), from, to)
    }

    pub(in crate::mir::builder) fn loan_with_geometry(
        &mut self,
        geometry: &FunctionVerificationGeometry<'_>,
        from: ValueId,
        to: ValueId,
    ) -> Option<Rc<LocalSsaPhysicalRelationV1>> {
        if from == to && !self.rows.contains_key(&(from, to)) {
            let row = Rc::new(LocalSsaPhysicalRelationV1 {
                from,
                to,
                source: self.observed_definition(geometry, from)?,
                target: None,
                step: Step::Identity,
            });
            self.rows.insert((from, to), row);
        }
        self.rows.get(&(from, to)).cloned()
    }

    pub(in crate::mir) fn require_member(
        &self,
        row: &Rc<LocalSsaPhysicalRelationV1>,
    ) -> Result<(), String> {
        if self
            .rows
            .get(&row.values())
            .is_some_and(|current| Rc::ptr_eq(current, row))
        {
            Ok(())
        } else {
            Err(reject("foreign-index"))
        }
    }

    pub(in crate::mir::builder) fn selects_scalar(&self, value: ValueId) -> bool {
        self.scalar_loans.contains_key(&value)
    }

    /// The one question whether a read reuses an existing producer instead of
    /// emitting it again: an issued scalar original, or a published Local
    /// initializer's computed result.
    pub(in crate::mir::builder) fn reuses_producer_v1(&self, value: ValueId) -> bool {
        self.scalar_loans.contains_key(&value) || self.computed_results.contains(&value)
    }

    /// The same question entered through plain Copies, so an outer Copy does
    /// not hide a reused producer's failure behind the legacy facade. One
    /// definition index serves the whole walk; an ambiguous definition or a
    /// Copy cycle is a refusal, never an ordinary unregistered value.
    pub(in crate::mir::builder) fn reaches_reused_producer_v1(
        &self,
        function: &MirFunction,
        value: ValueId,
    ) -> Result<bool, String> {
        if self.reuses_producer_v1(value) {
            return Ok(true);
        }
        if self.scalar_loans.is_empty() && self.computed_results.is_empty() {
            return Ok(false);
        }
        let geometry = FunctionVerificationGeometry::new(function);
        let mut current = value;
        let mut seen = BTreeSet::new();
        loop {
            if !seen.insert(current) {
                return Err(reject("reuse-copy-cycle"));
            }
            if self.reuses_producer_v1(current) {
                return Ok(true);
            }
            if geometry.ambiguous(current) {
                return Err(reject("reuse-ambiguous-definition"));
            }
            match geometry.definition(current) {
                Some((_, _, MirInstruction::Copy { src, .. })) => current = *src,
                _ => return Ok(false),
            }
        }
    }

    /// Retain a published Local initializer's checked integer root and its
    /// exact Local Copy together. Both are checked before either is kept.
    pub(in crate::mir::builder) fn retain_computed_initializer_v1(
        &mut self,
        function: &MirFunction,
        operator: crate::mir::BinaryOp,
        root: ValueId,
        local: ValueId,
    ) -> Result<(), String> {
        if !matches!(instruction(function, root),
            Some((_, MirInstruction::BinOp { dst, op, .. })) if dst == root && op == operator)
        {
            return Err(reject("computed-root"));
        }
        if !matches!(instruction(function, local),
            Some((_, MirInstruction::Copy { dst, src })) if dst == local && src == root)
        {
            return Err(reject("computed-local"));
        }
        if self.reuses_producer_v1(root) || self.reuses_producer_v1(local) {
            return Err(reject("duplicate-computed"));
        }
        self.computed_results.insert(root);
        self.computed_results.insert(local);
        Ok(())
    }

    pub(in crate::mir::builder) fn install_scalar_original(
        &mut self,
        function: &MirFunction,
        original: Rc<OriginalScalarAppendV1>,
    ) -> Result<(), String> {
        let value = original
            .original()
            .1
            .dst_value()
            .ok_or_else(|| reject("scalar-original-dst"))?;
        if self.scalar_loans.contains_key(&value) {
            return Err(reject("duplicate-scalar-install"));
        }
        if instruction(function, value).as_ref() != Some(original.original()) {
            return Err(reject("scalar-original-producer"));
        }
        for relation in original.operand_relations() {
            self.require_member(relation)?;
            relation.verify(function)?;
        }
        self.scalar_loans.insert(value, original);
        Ok(())
    }

    pub(super) fn record_selected_append(
        &mut self,
        function: &MirFunction,
        from: ValueId,
        to: ValueId,
    ) -> Result<(), String> {
        let Some(original) = self.scalar_loans.get(&from).cloned() else {
            return Ok(());
        };
        let relation = self
            .loan(function, from, to)
            .ok_or_else(|| reject("scalar-append-missing"))?;
        self.require_member(&relation)?;
        relation.verify(function)?;
        if self.scalar_appends.contains_key(&to) || self.scalar_loans.contains_key(&to) {
            return Err(reject("duplicate-scalar-target"));
        }
        self.scalar_appends
            .insert(to, (Rc::clone(&original), relation));
        self.scalar_loans.insert(to, original);
        Ok(())
    }

    pub(in crate::mir) fn scalar_source_for(
        &self,
        value: ValueId,
    ) -> Option<&Rc<OriginalScalarAppendV1>> {
        self.scalar_loans.get(&value)
    }

    pub(in crate::mir) fn scalar_originals(
        &self,
    ) -> impl Iterator<Item = &Rc<OriginalScalarAppendV1>> {
        self.scalar_loans.iter().filter_map(|(value, row)| {
            (row.original().1.dst_value() == Some(*value)).then_some(row)
        })
    }

    pub(in crate::mir) fn scalar_observations(
        &self,
    ) -> impl Iterator<Item = &(Rc<OriginalScalarAppendV1>, Rc<LocalSsaPhysicalRelationV1>)> {
        self.scalar_appends.values()
    }

    /// Every non-original loan must have exactly one observed writer append.
    pub(in crate::mir) fn validate_scalar_consumer_coverage(
        &self,
        observed: &BTreeSet<ValueId>,
    ) -> Result<(), String> {
        let expected: BTreeSet<_> = self
            .scalar_loans
            .iter()
            .filter_map(|(value, row)| {
                (row.original().1.dst_value() != Some(*value)).then_some(*value)
            })
            .collect();
        let recorded: BTreeSet<_> = self.scalar_appends.keys().copied().collect();
        if expected != recorded || expected != *observed {
            return Err(reject("scalar-consumer-coverage"));
        }
        Ok(())
    }

    pub(in crate::mir) fn direct_copies_from(
        &self,
        from: ValueId,
    ) -> impl Iterator<Item = &PhysicalBinding> {
        self.rows
            .range((from, ValueId(0))..=(from, ValueId(u32::MAX)))
            .filter_map(move |(_, relation)| {
                let binding = relation.target_binding()?;
                matches!(binding.1, MirInstruction::Copy { src, .. } if src == from)
                    .then_some(binding)
            })
    }

    /// An absent/ambiguous producer never adds a legacy rejection or a loan.
    /// Observe the sole pin writer's actual Copy before slot redirection can
    /// reuse it. This is physical provenance, with no scalar/type authority.
    pub(in crate::mir::builder) fn record_pin_copy(
        &mut self,
        function: &MirFunction,
        from: ValueId,
        to: ValueId,
        block: BasicBlockId,
    ) -> Result<(), String> {
        if !matches!(instruction(function, to), Some((id, MirInstruction::Copy { dst, src }))
            if id == block && dst == to && src == from)
        {
            return Err(reject("pin-copy-writer"));
        }
        self.record_append(function, from, instruction(function, from), to, block, None);
        self.loan(function, from, to)
            .ok_or_else(|| reject("pin-copy-observation"))?
            .verify(function)
    }

    pub(super) fn record_append(
        &mut self,
        function: &MirFunction,
        from: ValueId,
        original: Option<PhysicalBinding>,
        to: ValueId,
        block: BasicBlockId,
        ordered: Option<Vec<(ValueId, ValueId)>>,
    ) {
        let mut source = match original {
            Some(binding) if binding.1.dst_value() == Some(from) => {
                Definition::Instruction(binding)
            }
            Some(_) => return,
            None => {
                let Some(source) = definition(function, from) else {
                    return;
                };
                if !matches!(source, Definition::Parameter { .. }) {
                    return;
                }
                source
            }
        };
        if let Some(phi) = self.phis.get(&from) {
            if source.binding() != phi.current().ok() {
                return;
            }
            source = Definition::Phi(Rc::clone(phi));
        }
        let Some(row) = function.blocks.get(&block).and_then(|row| {
            row.all_instructions()
                .find(|row| row.dst_value() == Some(to))
        }) else {
            return;
        };
        let target = (block, row.clone());
        let children = match ordered {
            Some(pairs) => {
                let mut children = Vec::new();
                for (input, returned) in pairs {
                    let Some(child) = self.loan(function, input, returned) else {
                        return;
                    };
                    children.push(child);
                }
                children
            }
            None => Vec::new(),
        };
        let row = Rc::new(LocalSsaPhysicalRelationV1 {
            from,
            to,
            source,
            target: Some(target),
            step: Step::Append(children),
        });
        if row.verify_shape().is_ok() {
            self.rows.entry((from, to)).or_insert(row);
        }
    }
}

fn definition(function: &MirFunction, value: ValueId) -> Option<Definition> {
    indexed_definition(&FunctionVerificationGeometry::new(function), value)
}
fn indexed_definition(
    function: &FunctionVerificationGeometry<'_>,
    value: ValueId,
) -> Option<Definition> {
    if function.ambiguous(value) {
        return None;
    }
    if let Some(index) = function
        .params
        .iter()
        .position(|parameter| *parameter == value)
    {
        return Some(Definition::Parameter { value, index });
    }
    function
        .definition(value)
        .map(|(block, _, row)| Definition::Instruction((block, row.clone())))
}
fn instruction(function: &MirFunction, value: ValueId) -> Option<PhysicalBinding> {
    match definition(function, value)? {
        Definition::Instruction(row) => Some(row),
        _ => None,
    }
}

/// Open ancestor obligations of one child-Loop scope; closed exactly once.
pub(in crate::mir::builder) struct AncestorPhiObligationsV1(Vec<Rc<PhysicalPhiDefinitionV1>>);
impl AncestorPhiObligationsV1 {
    pub(in crate::mir::builder) fn lower_body_v1<T>(
        self, lower: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let result = lower();
        self.close()?;
        result
    }

    fn close(self) -> Result<(), String> {
        let mut result = Ok(());
        for phi in &self.0 {
            let closed = phi.close_ancestor_obligation();
            result = result.and(closed);
        }
        result
    }
}

fn reject(reason: &str) -> String {
    format!("[freeze:contract][local-ssa-correspondence/{reason}]")
}

#[cfg(test)]
#[path = "correspondence_tests.rs"]
mod tests;
