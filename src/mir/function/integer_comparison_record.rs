//! The existing function-local correspondence retained by the comparison writer.
use crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};
use std::sync::Arc;

/// The original operands and exact append, before final MIR verification.
#[derive(Debug, Clone)]
pub(in crate::mir) struct CompletedOrdinaryComparisonV1 {
    pub(in crate::mir) value: ValueId,
    pub(in crate::mir) children: (ValueId, ValueId),
    pub(in crate::mir) original: (BasicBlockId, MirInstruction),
}
impl CompletedOrdinaryComparisonV1 {
    pub(in crate::mir) fn original(&self) -> &(BasicBlockId, MirInstruction) {
        &self.original
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ComparisonBinding {
    pub(crate) source: BorrowedIntegerComparisonSourceV1,
    pub(crate) tagged: ValueId,
    pub(crate) extracted: ValueId,
    pub(in crate::mir) append: Arc<CompletedOrdinaryComparisonV1>,
    pub(crate) support: Vec<(BasicBlockId, MirInstruction)>,
    pub(crate) unwind: Vec<crate::mir::normal_callable_semantic_package::HomeCleanupActionV1>,
}

impl ComparisonBinding {
    pub(crate) fn for_result(function: &MirFunction, result: ValueId) -> Option<&Self> {
        function
            .metadata
            .borrowed_integer_comparisons
            .iter()
            .find(|proof| proof.append.value == result)
    }

    pub(in crate::mir) fn for_source<'a>(
        function: &'a MirFunction,
        source: &BorrowedIntegerComparisonSourceV1,
    ) -> Option<&'a Self> {
        let mut rows = function.metadata.borrowed_integer_comparisons.iter()
            .filter(|row| &row.source == source);
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }

    /// The writer appends the Normal projection after the Invoke and cleanup.
    pub(in crate::mir) fn normal_binding_for_source<'a>(
        function: &'a MirFunction,
        source: &BorrowedIntegerComparisonSourceV1,
    ) -> Option<&'a (BasicBlockId, MirInstruction)> {
        let comparison = Self::for_source(function, source)?;
        comparison.support.last().filter(|(_, row)| {
            matches!(row,
            MirInstruction::InvokeNormalResult { dst, .. } if *dst == comparison.extracted)
        })
    }

    pub(crate) fn observed(&self) -> ValueId {
        let (lhs, rhs) = self.original_operands();
        if self.source.tagged_on_left() {
            lhs
        } else {
            rhs
        }
    }

    pub(crate) fn original_operands(&self) -> (ValueId, ValueId) {
        self.append.children
    }
}

/// An exact ordinary Copy chain, shared by emission correspondence and verification.
pub(crate) fn is_original_read(
    function: &crate::mir::MirFunction,
    formal: ValueId,
    mut value: ValueId,
) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    while value != formal {
        if !seen.insert(value) {
            return false;
        }
        let mut copies = function
            .blocks
            .values()
            .flat_map(|block| block.instructions.iter())
            .filter_map(|row| match row {
                crate::mir::MirInstruction::Copy { dst, src } if *dst == value => Some(*src),
                _ => None,
            });
        let (Some(src), None) = (copies.next(), copies.next()) else {
            return false;
        };
        value = src;
    }
    true
}
