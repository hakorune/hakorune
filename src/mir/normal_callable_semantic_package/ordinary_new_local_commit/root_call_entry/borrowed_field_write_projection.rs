//! Original borrowed field write, its exact pins and checked Normal/Fault graph.
use super::super::physical_boundary::FinishedBindings;
use super::*;
use crate::mir::builder::{ExactLexicalReadV1, LocalSsaPhysicalRelationV1};
use crate::mir::normal_callable_semantic_package::{
    CallValidationContextV1, FieldWriteSourceLoanV1,
};
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use std::{cell::OnceCell, rc::Rc};
type Binding = (BasicBlockId, MirInstruction);

#[derive(Debug)]
pub(crate) struct EmittedBorrowedFieldWriteV1 {
    source: FieldWriteSourceLoanV1,
    receiver: Rc<ExactLexicalReadV1>,
    value: FieldWriteValueV1,
    graph: CheckedFieldWriteGraphV1,
}
#[path = "checked_field_write_graph.rs"]
mod checked_graph;
#[path = "field_write_rhs_projection.rs"]
mod rhs;
pub(crate) use checked_graph::CheckedFieldWriteGraphV1;
pub(in crate::mir) use rhs::{
    EmittedFieldWriteRhsV1, FieldWriteRhsNodeV1, FieldWriteRhsProofV1, FieldWriteValueV1,
};

impl EmittedBorrowedFieldWriteV1 {
    pub(crate) fn source(&self) -> &FieldWriteSourceLoanV1 {
        &self.source
    }
    pub(in crate::mir) fn lexical_calls_v1(
        &self,
    ) -> impl Iterator<Item = &EmittedLexicalCallProjectionV1> {
        let rhs = match &self.value {
            FieldWriteValueV1::Expression(rhs) => Some(rhs),
            _ => None,
        };
        rhs.into_iter().flat_map(|rhs| rhs.lexical_calls_v1())
    }
    pub(crate) fn invoke_binding(&self) -> &Binding {
        self.graph.invoke_binding()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn qualified_rhs_value_v1(
        &self,
    ) -> Option<crate::mir::ValueId> {
        match &self.value {
            FieldWriteValueV1::Expression(rhs) => Some(rhs.value()),
            _ => None,
        }
    }

    pub(in crate::mir) fn pins(&self) -> &[Rc<LocalSsaPhysicalRelationV1>; 2] {
        self.graph.pins()
    }
    pub(crate) fn bindings(&self) -> &[Binding] {
        self.graph.bindings()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn qualified_operand_bindings_v1(
        &self,
        root: BindingRefV1,
        installed: crate::mir::ValueId,
    ) -> Result<Vec<Binding>, String> {
        let mut rows = self
            .receiver
            .loan_forwarded_copies(root, installed)?
            .to_vec();
        if let FieldWriteValueV1::Expression(rhs) = &self.value {
            rows.extend(rhs.bindings()?);
        }
        for pin in self.graph.pins() {
            pin.append_observed_bindings_v1(&mut rows);
        }
        rows.into_iter()
            .map(|row| self.graph.resolve_observed_binding_v1(&row, true))
            .collect()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn owned_handle_values_v1(
        &self,
        root: BindingRefV1,
        installed: crate::mir::ValueId,
        result: crate::mir::ValueId,
    ) -> Result<std::collections::BTreeSet<crate::mir::ValueId>, String> {
        let pin = self.graph.pins()[0].values();
        let mut values = std::collections::BTreeSet::from([installed, result, pin.0, pin.1]);
        for (_, row) in self.receiver.loan_forwarded_copies(root, installed)? {
            if let MirInstruction::Copy { dst, src } = row {
                values.extend([*dst, *src]);
            }
        }
        Ok(values)
    }
    pub(super) fn require_sealed_v1(&self) -> Result<(), String> {
        self.graph.require_sealed_v1()
    }
    pub(super) fn resolve_observed_binding_v1(
        &self,
        original: &Binding,
        completed: bool,
    ) -> Result<Binding, String> {
        self.graph.resolve_observed_binding_v1(original, completed)
    }
    pub(super) fn seal_bindings_v1(&self) -> Result<(), String> {
        self.graph.seal_bindings_v1()
    }
    pub(in crate::mir) fn new(
        source: FieldWriteSourceLoanV1,
        receiver: Rc<ExactLexicalReadV1>,
        value: FieldWriteValueV1,
        graph: CheckedFieldWriteGraphV1,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
    ) -> Result<Self, String> {
        let packet = Self {
            source,
            receiver,
            value,
            graph,
        };
        packet.validate_paths(CallValidationContextV1::Lowering(ledger), function, None)?;
        Ok(packet)
    }
    pub(super) fn validate_recorded(
        &self,
        rows: &[Binding],
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        self.graph.validate_recorded(rows, finishing)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_paths(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        let ledger = context.ledger();
        let mode = self.source.require_current_execution(context)?;
        let (receiver, site) = self.source.receiver()?;
        let base = self
            .receiver
            .value_for(site.owner(), site.site().node(), receiver)
            .map_err(|issue| issue.to_string())?;
        if let Some(entry) = self.source.frame().entry() {
            let (_, value) = entry.checked_entry_value_v1(ledger, function)?;
            self.receiver
                .loan_forwarded_copies(entry.receiver(), value)?;
        }
        self.graph.validate_operand(0, base, function, finishing)?;
        let field = self.source.field()?;
        let value = match (&self.value, self.source.borrowed()) {
            (FieldWriteValueV1::Lexical(read), Some(formal)) => {
                let (binding, _, site) = formal.value();
                read.value_for(site.owner(), site.site().node(), binding)
                    .map_err(|issue| issue.to_string())?
            }
            (FieldWriteValueV1::Expression(rhs), None) => {
                if self
                    .source
                    .qualified_rhs()
                    .is_none_or(|original| !Rc::ptr_eq(original, rhs.recipe()))
                {
                    return Err(freeze("field-write-rhs/foreign-recipe"));
                }
                // These are only prefixes issued after immutable RHS capture;
                // cached pre-existing pins are deliberately absent from this loan.
                rhs.validate_with_writer_prefix(
                    context,
                    function,
                    finishing,
                    self.graph.post_rhs_prefix(),
                )?;
                rhs.value()
            }
            _ => return Err(freeze("field-write-rhs/operand-origin")),
        };
        self.graph.validate_operand(1, value, function, finishing)?;
        let deferred = match &self.value {
            FieldWriteValueV1::Expression(rhs) => rhs.deferred_child_ends_v1(context)?,
            _ => Vec::new(),
        };
        self.graph.validate_paths(
            ledger,
            function,
            finishing,
            field,
            mode,
            self.source.frame().prior_homes(),
            &ledger.planned_text_array_releases(self.source.frame().source().owner()),
            &BodyFaultPath::projected(ledger, function, self.source.frame().source().owner(), finishing)?,
            &deferred,
            context.is_finalized(),
        )
    }
}
pub(super) fn validate_fault_inventory_v1(
    function: &MirFunction,
    landing: BasicBlockId,
    frame: crate::mir::ValueId,
    expected: &[Binding],
    family: &str,
) -> Result<(), String> {
    let mut pending = vec![landing];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(block) = pending.pop() {
        if !seen.insert(block) {
            continue;
        }
        let body = function
            .blocks
            .get(&block)
            .ok_or_else(|| freeze(&format!("{family}/fault-block")))?;
        for row in body.all_instructions() {
            if !matches!(
                row,
                MirInstruction::Invoke { .. }
                    | MirInstruction::Jump { .. }
                    | MirInstruction::ReturnFault { .. }
                    | MirInstruction::ArrayResidenceRelease { .. }
            ) {
                return Err(freeze(&format!("{family}/fault-unexpected-effect")));
            }
            if expected
                .iter()
                .filter(|binding| binding.0 == block && &binding.1 == row)
                .count()
                != 1
            {
                return Err(freeze(&format!("{family}/fault-extra-instruction")));
            }
        }
        let terminal = body
            .terminator
            .as_ref()
            .ok_or_else(|| freeze(&format!("{family}/fault-terminal")))?;
        match terminal {
            MirInstruction::Invoke {
                normal_landing,
                fault_landing,
                ..
            } => {
                pending.push(*normal_landing);
                pending.push(*fault_landing);
            }
            MirInstruction::Jump { target, .. } => pending.push(*target),
            MirInstruction::ReturnFault {
                fault_frame: actual,
            } if actual == &frame => {}
            _ => return Err(freeze(&format!("{family}/fault-escape"))),
        }
    }
    Ok(())
}
impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn validate_source_field_fault_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        invoke: &Binding,
        rows: &[Binding],
        homes: &[LiveHomeV1],
        fault_exit: &super::super::super::root_cleanup_graph::ordered_paths::BodyFaultPath<'_>,
    ) -> Result<(), String> {
        let MirInstruction::Invoke {
            operation:
                crate::mir::instruction::InvokeOperation::FieldGet { .. }
                | crate::mir::instruction::InvokeOperation::ObjectFieldBorrow { .. }
                | crate::mir::instruction::InvokeOperation::Map(
                    crate::mir::instruction::MapInvokeOperation::FieldGetIndexed { .. }
                    | crate::mir::instruction::MapInvokeOperation::FieldInstallIndexed { .. }
                    | crate::mir::instruction::MapInvokeOperation::FieldDeleteIndexed { .. }
                    | crate::mir::instruction::MapInvokeOperation::EndOutcome { .. },
                ),
            fault_landing,
            fault_frame,
            ..
        } = &invoke.1
        else {
            return Err(freeze("field-read/fault-invoke"));
        };
        let operations = self.prior_home_unwind_for(homes)?;
        super::super::super::root_cleanup_graph::ordered_paths::pending_operations(
            function,
            *fault_landing,
            &operations,
            Some(*fault_frame),
            &fault_exit.from_invoke(invoke.0),
        )?;
        let mut expected = rows.to_vec();
        expected.extend(self.main_arguments_release_suffix_v1(owner, function)?);
        validate_fault_inventory_v1(
            function,
            *fault_landing,
            *fault_frame,
            &expected,
            "field-read",
        )
    }
    pub(crate) fn record_borrowed_field_write_bindings_v1(
        &self,
        packet: Rc<EmittedBorrowedFieldWriteV1>,
    ) -> Result<(), String> {
        let source = packet.source.frame().source();
        self.prepare_local_call_binding_group(
            source.owner(),
            RootLifecyclePrefixBindingGroupV1::new_borrowed_field_write(packet)?,
        )?
        .commit()
    }
    pub(in crate::mir) fn original_borrowed_field_write_bindings_v1(
        &self,
        owner: FunctionOwnerIdV1,
        completed: bool,
    ) -> Result<Vec<Binding>, String> {
        CallValidationContextV1::Lowering(self).with_local_call_group_tree_v2(owner, |groups| {
            let mut rows = Vec::new();
            for group in groups {
                let Some(packet) = group.borrowed_field_write() else {
                    continue;
                };
                if completed {
                    packet.require_sealed_v1()?;
                }
                packet.source.validate_source(self)?;
                if packet.source.frame().source().owner() != owner
                    || group.site() != &packet.source.value_site()
                {
                    return Err(freeze("borrowed-field-write/retention-source"));
                }
                for original in packet.bindings() {
                    let row = packet.resolve_observed_binding_v1(original, completed)?;
                    if !rows.contains(&row) {
                        rows.push(row);
                    }
                }
            }
            Ok(rows)
        })
    }
}

impl EmittedBorrowedFieldWriteV1 {
    pub(in crate::mir) fn visit_i64_origins_v1(
        &self,
        visit: &mut crate::mir::normal_callable_semantic_package::I64OriginVisitorV1<'_>,
    ) -> Result<(), String> {
        match &self.value {
            FieldWriteValueV1::Lexical(_) => Ok(()),
            FieldWriteValueV1::Expression(value) => value.visit_i64_origins_v1(visit),
        }
    }
}
