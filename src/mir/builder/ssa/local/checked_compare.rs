//! Selected checked Compare consumers reuse the same completed Bool, never replay.
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::{Rc, Weak};

use super::copy_type::PreparedLocalSsaPhysicalCopyTypeV1;
use super::error::LocalSsaMaterializationErrorV1 as Error;
use super::post_success::{
    LocalSsaMaterializationKindV1, LocalSsaPhysicalCopyReasonV1, LocalSsaSourceTypeEntryV1,
};
use super::LocalSsaPhysicalIndexV1;
use crate::mir::builder::MirBuilder;
use crate::mir::normal_callable_semantic_package::{
    BorrowedCompareIntegerLiteralMaterializationV1 as Literal,
    BorrowedCompareMaterializationV1 as Record, OrdinaryNewClaimLedgerV1,
};
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, MirType, ValueId};

use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState as Entry;

type Binding = (BasicBlockId, MirInstruction);

/// The original source ledger owns Compare appends. LocalSSA owns their
/// physical Copy observations; branch consumers come from the sealed CFG.
#[derive(Debug, Default)]
pub(in crate::mir::builder) struct CheckedCompareReuseV1 {
    entry: Option<SourceEntry>,
}
#[derive(Debug)]
struct SourceEntry {
    state: Weak<RefCell<Entry>>,
    ledger: Weak<OrdinaryNewClaimLedgerV1>,
    owner: FunctionOwnerIdV1,
}

impl CheckedCompareReuseV1 {
    pub(in crate::mir::builder) fn is_empty(&self) -> bool {
        self.entry.is_none()
    }
    pub(in crate::mir::builder) fn adopt_entry(
        &mut self,
        entry: Rc<RefCell<Entry>>,
        ledger: &Rc<OrdinaryNewClaimLedgerV1>,
    ) -> Result<(), String> {
        let owner = entry.borrow().checked_compare_entry_owner_v1()?;
        if !self.is_empty() {
            return Err(fault("entry-nonempty"));
        }
        self.entry = Some(SourceEntry {
            state: Rc::downgrade(&entry),
            ledger: Rc::downgrade(ledger),
            owner,
        });
        Ok(())
    }
    pub(in crate::mir::builder) fn require_same_entry(
        &self,
        entry: &Rc<RefCell<Entry>>,
    ) -> Result<(), String> {
        if self
            .entry
            .as_ref()
            .is_some_and(|installed| !Weak::ptr_eq(&installed.state, &Rc::downgrade(entry)))
        {
            return Err(fault("entry-drift"));
        }
        Ok(())
    }
    pub(in crate::mir::builder) fn contains(
        &self,
        index: &LocalSsaPhysicalIndexV1,
        value: ValueId,
    ) -> bool {
        self.source(index, value).is_some()
    }

    pub(in crate::mir::builder) fn literal_observations<'a>(
        &self,
        index: &'a LocalSsaPhysicalIndexV1,
    ) -> impl Iterator<Item = (Rc<Literal>, Vec<Binding>)> + 'a {
        self.literals().into_iter().map(move |record| {
            let copies = index.direct_copies_from(record.value()).cloned().collect();
            (record, copies)
        })
    }

    fn literals(&self) -> Vec<Rc<Literal>> {
        self.entry
            .as_ref()
            .and_then(|entry| {
                let ledger = entry.ledger.upgrade()?;
                Some(ledger.borrowed_compare_literal_producers(entry.owner))
            })
            .unwrap_or_default()
    }

    fn producers(&self) -> Vec<Rc<Record>> {
        self.entry
            .as_ref()
            .and_then(|entry| {
                let ledger = entry.ledger.upgrade()?;
                Some(ledger.borrowed_compare_producers(entry.owner))
            })
            .unwrap_or_default()
    }

    pub(in crate::mir::builder) fn observations<'a>(
        &self,
        index: &'a LocalSsaPhysicalIndexV1,
        function: &'a MirFunction,
    ) -> impl Iterator<Item = (Rc<Record>, Vec<Binding>, Vec<Binding>)> + 'a {
        self.producers().into_iter().map(move |record| {
            let copies: Vec<_> = index.direct_copies_from(record.value()).cloned().collect();
            let conditions: BTreeSet<_> = copies.iter()
                .filter_map(|copy| copy.1.dst_value())
                .chain([record.value()])
                .collect();
            let branches = function.blocks.iter().filter_map(|(block, body)| {
                let branch = body.terminator.as_ref()?;
                matches!(branch, MirInstruction::Branch { condition, .. } if conditions.contains(condition))
                    .then(|| (*block, branch.clone()))
            }).collect();
            (record, copies, branches)
        })
    }

    fn source(
        &self,
        index: &LocalSsaPhysicalIndexV1,
        value: ValueId,
    ) -> Option<(FunctionOwnerIdV1, Binding, Binding, MirType)> {
        let copy_or_original = |origin, original: &Binding| {
            if origin == value {
                Some(original.clone())
            } else {
                index
                    .direct_copies_from(origin)
                    .find(|copy| copy.1.dst_value() == Some(value))
                    .cloned()
            }
        };
        self.producers()
            .into_iter()
            .find_map(|record| {
                Some((
                    record.owner(),
                    record.original().clone(),
                    copy_or_original(record.value(), record.original())?,
                    MirType::Bool,
                ))
            })
            .or_else(|| {
                self.literals().into_iter().find_map(|record| {
                    Some((
                        record.owner(),
                        record.original().clone(),
                        copy_or_original(record.value(), record.original())?,
                        MirType::Integer,
                    ))
                })
            })
    }
    pub(in crate::mir::builder) fn verify(&self, builder: &MirBuilder) -> Result<(), String> {
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| fault("function-missing"))?;
        for record in self.literals() {
            check_entry_owner(builder, record.owner())?;
            check_type(builder, record.value(), &MirType::Integer)?;
            exact_definition(function, record.value(), record.original())?;
            for copy in builder
                .local_ssa_physical_correspondence_v1()
                .direct_copies_from(record.value())
            {
                if let Some(value) = copy.1.dst_value() {
                    check_type(builder, value, &MirType::Integer)?;
                }
            }
        }
        for record in self.producers() {
            check_owner(builder, &record)?;
            exact_definition(function, record.value(), record.original())?;
        }
        Ok(())
    }
}

fn fault(reason: &str) -> String {
    format!("[freeze:contract][checked-compare-reuse/{reason}]")
}
fn check_entry_owner(
    builder: &MirBuilder,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
) -> Result<(), String> {
    let entry = builder
        .function_state
        .checked_compare_reuse
        .entry
        .as_ref()
        .and_then(|entry| entry.state.upgrade())
        .ok_or_else(|| fault("entry-missing"))?;
    let entry = entry.try_borrow().map_err(|_| fault("entry-borrow"))?;
    if entry.checked_compare_entry_owner_v1()? != owner {
        return Err(fault("owner"));
    }
    Ok(())
}
fn check_owner(builder: &MirBuilder, record: &Record) -> Result<(), String> {
    check_entry_owner(builder, record.owner())?;
    check_type(builder, record.value(), &MirType::Bool)
}

fn check_type(builder: &MirBuilder, value: ValueId, expected: &MirType) -> Result<(), String> {
    if builder.function_state.type_ctx.get_type(value) == Some(expected) {
        Ok(())
    } else {
        Err(fault(if *expected == MirType::Bool {
            "bool-type"
        } else {
            "literal-type"
        }))
    }
}

/// Exact tuple and sole destination definition in this function. This checks
/// physical identity only; source membership was checked by the original ledger.
fn exact_definition(
    function: &MirFunction,
    value: ValueId,
    original: &Binding,
) -> Result<(), String> {
    let block = function
        .blocks
        .get(&original.0)
        .ok_or_else(|| fault("definition-block"))?;
    if block
        .instructions
        .iter()
        .filter(|instruction| *instruction == &original.1)
        .count()
        != 1
        || function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter(|instruction| instruction.dst_value() == Some(value))
            .count()
            != 1
    {
        return Err(fault("definition-identity"));
    }
    Ok(())
}

fn require_dominance(
    function: &MirFunction,
    definition: BasicBlockId,
    consumer: BasicBlockId,
) -> Result<(), String> {
    let dominators = crate::mir::function::cfg::compute_dominators(function);
    if !dominators.is_reachable(definition)
        || !dominators.is_reachable(consumer)
        || !dominators.dominates(definition, consumer)
    {
        return Err(fault("dominance"));
    }
    Ok(())
}

/// Existing copies must follow their defining Compare, including within a block.
fn require_definition_order(
    function: &MirFunction,
    source: &Binding,
    copy: &Binding,
) -> Result<(), String> {
    require_dominance(function, source.0, copy.0)?;
    if source.0 == copy.0 {
        let instructions = &function.blocks[&source.0].instructions;
        let source_index = instructions
            .iter()
            .position(|instruction| instruction == &source.1)
            .ok_or_else(|| fault("definition-identity"))?;
        let copy_index = instructions
            .iter()
            .position(|instruction| instruction == &copy.1)
            .ok_or_else(|| fault("definition-identity"))?;
        if source_index >= copy_index {
            return Err(fault("definition-order"));
        }
    }
    Ok(())
}

/// Called before generic cache/pin paths. Cross-block reuse is a Copy of the
/// original post-Normal Bool; original checked operations are never cloned.
pub(super) fn materialize(builder: &mut MirBuilder, value: ValueId) -> Result<ValueId, Error> {
    let (owner, original, definition, ty) = builder
        .function_state
        .checked_compare_reuse
        .source(&builder.function_state.local_ssa_correspondence, value)
        .ok_or_else(|| Error::Contract(fault("record-missing")))?;
    let root = original
        .1
        .dst_value()
        .ok_or_else(|| Error::Contract(fault("definition-identity")))?;
    check_entry_owner(builder, owner).map_err(Error::Contract)?;
    check_type(builder, root, &ty).map_err(Error::Contract)?;
    copy_in_current_block(
        builder,
        root,
        value,
        Some(&original),
        Some(&definition),
        LocalSsaSourceTypeEntryV1::Exact(ty),
    )
}

fn copy_in_current_block(
    builder: &mut MirBuilder,
    root: ValueId,
    value: ValueId,
    original: Option<&Binding>,
    definition: Option<&Binding>,
    ty: LocalSsaSourceTypeEntryV1,
) -> Result<ValueId, Error> {
    let consumer = builder
        .function_state
        .current_block
        .ok_or_else(|| Error::Contract(fault("consumer-block")))?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| Error::Contract(fault("function-missing")))?;
    if function
        .blocks
        .get(&consumer)
        .is_none_or(|block| block.terminator.is_some())
    {
        return Err(Error::Contract(fault("consumer-closed")));
    }
    if let Some(original) = original {
        exact_definition(function, root, original).map_err(Error::Contract)?;
        if let Some(definition) = definition.filter(|_| value != root) {
            require_definition_order(function, original, definition).map_err(Error::Contract)?;
        }
    }
    if let Some(definition) = definition {
        exact_definition(function, value, definition).map_err(Error::Contract)?;
    }
    for producer in [original, definition] {
        require_dominance(
            function,
            producer.map_or(function.entry_block, |row| row.0),
            consumer,
        )
        .map_err(Error::Contract)?;
    }
    if definition.map_or(function.entry_block, |row| row.0) == consumer {
        return Ok(value);
    }
    let destination = builder.next_value_id();
    let prepared_type = PreparedLocalSsaPhysicalCopyTypeV1::prepare(
        &ty,
        LocalSsaMaterializationKindV1::PhysicalCopy(
            LocalSsaPhysicalCopyReasonV1::DominatingFallbackCopy,
        ),
        builder.function_state.type_ctx.get_type(destination),
    )
    .map_err(|error| Error::Contract(error.to_string()))?;
    let instruction = MirInstruction::Copy {
        dst: destination,
        src: root,
    };
    builder
        .emit_instruction(instruction.clone())
        .map_err(Error::InstructionEmission)?;
    prepared_type.commit(destination, &mut builder.function_state.type_ctx);
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| Error::Contract(fault("function-missing")))?;
    builder
        .function_state
        .local_ssa_correspondence
        .record_pin_copy(function, root, destination, consumer)
        .map_err(Error::Contract)?;
    Ok(destination)
}

#[cfg(test)]
#[path = "checked_compare_tests.rs"]
mod tests;

fn verify_root(
    function: &MirFunction,
    loan: &crate::mir::normal_callable_semantic_package::BorrowedCompareCarrierOperandLoanV1,
) -> Result<(), String> {
    if function
        .params
        .iter()
        .filter(|value| **value == loan.entry_value())
        .count()
        != 1
        || function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .any(|row| row.dst_value() == Some(loan.entry_value()))
    {
        return Err(fault("carrier-parameter"));
    }
    let mut previous: Option<&Binding> = None;
    for copy in loan.original_copies()? {
        let value = copy
            .1
            .dst_value()
            .ok_or_else(|| fault("carrier-original-copy"))?;
        exact_definition(function, value, copy)?;
        if let Some(previous) = previous {
            require_definition_order(function, previous, copy)?;
        } else {
            require_dominance(function, function.entry_block, copy.0)?;
        }
        previous = Some(copy);
    }
    Ok(())
}

pub(in crate::mir::builder) fn comparison_carriers(
    builder: &MirBuilder,
    source: &crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
    children: (ValueId, ValueId),
    loans: Vec<crate::mir::normal_callable_semantic_package::BorrowedCompareCarrierOperandLoanV1>,
) -> Result<crate::mir::normal_callable_semantic_package::BorrowedCompareCarriers, String> {
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| fault("function-missing"))?;
    let (left, right) = source.operand_sites();
    let mut roles = [None, None];
    for loan in loans {
        check_entry_owner(builder, loan.owner())?;
        let side = if loan.site() == left && loan.value() == children.0 {
            0
        } else if loan.site() == right && loan.value() == children.1 {
            1
        } else {
            return Err(fault("carrier-child"));
        };
        if loan.binary() != source.site() || roles[side].is_some() {
            return Err(fault("duplicate-carrier"));
        }
        verify_root(function, &loan)?;
        roles[side] = Some(loan);
    }
    Ok(roles)
}

pub(super) fn copy_resolved_operand(
    builder: &mut MirBuilder,
    value: ValueId,
    loan: &crate::mir::normal_callable_semantic_package::BorrowedCompareCarrierOperandLoanV1,
) -> Result<ValueId, String> {
    if value != loan.value() {
        return Err(fault("carrier-child"));
    }
    let definition = loan.original_copies()?.last();
    let ty = LocalSsaSourceTypeEntryV1::classify(builder.function_state.type_ctx.get_type(value));
    copy_in_current_block(builder, value, value, definition, definition, ty).map_err(|error| {
        match error {
            Error::Contract(message)
            | Error::BlockCreation(message)
            | Error::InstructionEmission(message) => message,
        }
    })
}
