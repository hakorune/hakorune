//! The one Fault-cleanup plan of a fallible operation or expression (S3b-R4..R6).
//! The plan decides which End runs on the Normal edge, which responsibilities a
//! Fault still closes, and which Fault entries remain after each Normal End;
//! the writers in `root_graph.rs` only turn a plan into blocks.
use super::*;
use crate::mir::instruction::StringInvokeOperation as Operation;

/// `normal` ends on the Normal edge in order; `fault` is the full list a Fault may
/// close; `after_normal[i]` names the `fault` entries still owed after Normal step `i`;
/// `acquisition` names the entries a Fault of the guarded operation itself closes.
#[derive(Debug, Clone, Default)]
pub(in crate::mir::builder) struct FaultCleanupPlanV1 {
    normal: Vec<HomeCleanupActionV1>,
    fault: Vec<HomeCleanupActionV1>,
    after_normal: Vec<Vec<usize>>,
    acquisition: Vec<usize>,
    // Position in the original fault order, even for a residual subsequence.
    settled_from: usize,
}

impl FaultCleanupPlanV1 {
    pub(in crate::mir::builder) fn normal(&self) -> &[HomeCleanupActionV1] {
        &self.normal
    }
    pub(in crate::mir::builder) fn fault(&self) -> &[HomeCleanupActionV1] {
        &self.fault
    }
    pub(in crate::mir::builder) fn after_normal(&self) -> &[Vec<usize>] {
        &self.after_normal
    }
    pub(in crate::mir::builder) fn acquisition(&self) -> &[usize] {
        &self.acquisition
    }

    pub(super) fn fault_step(&self, original: usize) -> Option<(&HomeCleanupActionV1, bool)> {
        self.fault.get(original).map(|action| (action, original >= self.settled_from))
    }

    /// S3b-R5a: temporaries of an expression newest first, then the Homes that stay owed.
    pub(in crate::mir::builder) fn owed_operations(
        temporaries: &[(usize, ExpressionOwnedTemporaryV1)],
        homes: &[HomeCleanupActionV1],
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let mut seen = std::collections::BTreeSet::new();
        if temporaries.iter().any(|(node, _)| !seen.insert(*node)) {
            return Err(freeze("expression/temporary-order"));
        }
        let mut pending = temporaries
            .iter()
            .rev()
            .map(|(_, temporary)| temporary.end_operation().into())
            .collect::<Vec<_>>();
        pending.extend(homes.iter().cloned());
        Ok(pending)
    }

    /// A Fault-only suffix: no Normal End, and a Fault of the guarded operation closes every entry.
    pub(in crate::mir::builder) fn unwind(
        private_prefix: Vec<HomeCleanupActionV1>,
        homes: Vec<HomeCleanupActionV1>,
    ) -> Self {
        let acquisition = (0..private_prefix.len() + homes.len()).collect();
        Self::from_residuals(Vec::new(), private_prefix, homes, Vec::new(), acquisition, &[])
    }

    /// The Fault-only suffix in front of one fallible operation of an expression.
    pub(in crate::mir::builder) fn pending(
        temporaries: &[(usize, ExpressionOwnedTemporaryV1)],
        private_prefix: &[HomeCleanupActionV1],
        homes: &[HomeCleanupActionV1],
    ) -> Result<Self, String> {
        Ok(Self::unwind(Self::owed_operations(temporaries, private_prefix)?, homes.to_vec()))
    }

    /// An expression statement: the temporaries end on the Normal edge; a Fault closes the
    /// temporaries and then the Homes. `entry_fault` adds the Fault of the statement's own Invoke.
    pub(in crate::mir::builder) fn temporaries_then_homes(
        temporaries: &[(usize, ExpressionOwnedTemporaryV1)],
        private_prefix: &[HomeCleanupActionV1],
        homes: &[HomeCleanupActionV1],
        entry_fault: bool,
    ) -> Result<Self, String> {
        let normal = Self::owed_operations(temporaries, &[])?;
        let private = Self::owed_operations(temporaries, private_prefix)?;
        Self::from_normal_prefix(normal, private, homes.to_vec(), if entry_fault { None } else { Some(Vec::new()) })
    }

    /// Normal Ends over one operation. A Fault of the operation closes the Normal Ends
    /// and the unwind; a Fault after Normal also closes the cancellation of the result.
    pub(in crate::mir::builder) fn operation(
        normal_ends: Vec<InvokeOperation>,
        cancellation: &[HomeCleanupActionV1],
        private_prefix: Vec<HomeCleanupActionV1>,
        homes: Vec<HomeCleanupActionV1>,
    ) -> Result<Self, String> {
        let normal_ends: Vec<_> = normal_ends
            .into_iter()
            .map(HomeCleanupActionV1::from)
            .collect();
        let mut private = normal_ends.clone();
        private.extend_from_slice(cancellation);
        private.extend(private_prefix);
        let acquisition = (0..normal_ends.len()).chain(
            (normal_ends.len() + cancellation.len())..private.len() + homes.len()
        ).collect();
        Self::from_normal_prefix(normal_ends, private, homes, Some(acquisition))
    }

    /// An acquisition owes exactly one End: reject a plan that ends one value twice.
    pub(in crate::mir::builder) fn reject_duplicate_acquisition(&self) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for action in &self.fault {
            let value = match action {
                HomeCleanupActionV1::Invoke(
                    InvokeOperation::String(Operation::End { value })
                    | InvokeOperation::DynamicCarrierEnd { carrier: value },
                )
                | HomeCleanupActionV1::GuardedInvoke {
                    operation: InvokeOperation::DynamicCarrierEnd { carrier: value }, ..
                }
                | HomeCleanupActionV1::ArrayRelease(value) => value,
                _ => continue,
            };
            if !seen.insert(*value) {
                return Err(freeze("call-argument/duplicate-acquisition"));
            }
        }
        Ok(())
    }

    /// An expression body ends its temporaries, then the previous acquisition.
    /// Each Fault keeps the unattempted entries of the same full order.
    pub(in crate::mir::builder) fn body(
        mut normal_indices: Vec<usize>,
        mut private_prefix: Vec<HomeCleanupActionV1>,
        homes: Vec<HomeCleanupActionV1>,
        displaced: Option<HomeCleanupActionV1>,
        moving: &[ValueId],
    ) -> Result<Self, String> {
        let private_len = private_prefix.len();
        private_prefix.extend(homes);
        let fault = private_prefix;
        if normal_indices.last().is_some_and(|index| *index >= fault.len())
            || normal_indices.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(freeze("expression/normal-cleanup-order"));
        }
        let mut unsettled = moving.to_vec();
        if let Some(old) = displaced {
            crate::mir::normal_callable_semantic_package::select_replacement_end_v2(
                &fault, &mut normal_indices, &old,
            )?;
            unsettled.extend(old.used_values());
        }
        let normal: Vec<_> = normal_indices.iter().map(|index| fault[*index].clone()).collect();
        let after_normal = (0..normal.len()).map(|step|
            crate::mir::normal_callable_semantic_package::fault_indices_after_normal_step_v2(fault.len(), &normal_indices, step))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::from_original_order(normal, fault, after_normal, Vec::new(), private_len, &unsettled))
    }

    /// The arguments of a `new`: the object's own cleanup first, then the argument Ends, then the Homes.
    pub(in crate::mir::builder) fn new_arguments(
        object_cleanup: Vec<InvokeOperation>,
        normal_ends: Vec<InvokeOperation>,
        inherited: &[HomeCleanupActionV1],
        homes: Vec<HomeCleanupActionV1>,
    ) -> Result<Self, String> {
        let normal_ends: Vec<_> = normal_ends
            .into_iter()
            .map(HomeCleanupActionV1::from)
            .collect();
        let mut object_cleanup: Vec<_> = object_cleanup
            .into_iter()
            .map(HomeCleanupActionV1::from)
            .collect();
        let first = object_cleanup.len();
        object_cleanup.extend(normal_ends.iter().cloned());
        object_cleanup.extend_from_slice(inherited);
        let fault_len = object_cleanup.len() + homes.len();
        let indices: Vec<_> = (first..first + normal_ends.len()).collect();
        let after_normal = (0..normal_ends.len())
            .map(|step| crate::mir::normal_callable_semantic_package::fault_indices_after_normal_step_v2(
                fault_len, &indices, step))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::from_residuals(normal_ends, object_cleanup, homes, after_normal, Vec::new(), &[]))
    }

    /// A plan whose residual Fault entries were already derived from the original source
    /// (the package derives them for a source loop; this builder does not recompute them).
    pub(in crate::mir::builder) fn from_residuals(
        normal: Vec<HomeCleanupActionV1>,
        mut private_prefix: Vec<HomeCleanupActionV1>,
        homes: Vec<HomeCleanupActionV1>,
        after_normal: Vec<Vec<usize>>,
        acquisition: Vec<usize>,
        unsettled: &[ValueId],
    ) -> Self {
        let private_len = private_prefix.len();
        private_prefix.extend(homes);
        Self::from_original_order(normal, private_prefix, after_normal, acquisition, private_len, unsettled)
    }

    fn from_original_order(
        normal: Vec<HomeCleanupActionV1>,
        fault: Vec<HomeCleanupActionV1>,
        after_normal: Vec<Vec<usize>>,
        acquisition: Vec<usize>,
        private_len: usize,
        unsettled: &[ValueId],
    ) -> Self {
        let mut unmatched: std::collections::BTreeSet<_> = unsettled.iter().copied().collect();
        let mut settled_from = private_len;
        for (index, action) in fault.iter().enumerate().rev() {
            if unmatched.is_empty() {
                break;
            }
            for value in action.used_values() {
                if unmatched.remove(&value) {
                    settled_from = settled_from.max(index + 1);
                }
            }
        }
        if !unmatched.is_empty() {
            settled_from = fault.len();
        }
        Self { normal, fault, after_normal, acquisition, settled_from }
    }

    /// `normal` is a prefix of `fault`; each step leaves the entries after it.
    fn from_normal_prefix(
        normal: Vec<HomeCleanupActionV1>,
        private_prefix: Vec<HomeCleanupActionV1>,
        homes: Vec<HomeCleanupActionV1>,
        acquisition: Option<Vec<usize>>,
    ) -> Result<Self, String> {
        let fault_len = private_prefix.len() + homes.len();
        let indices: Vec<_> = (0..normal.len()).collect();
        let after_normal = (0..normal.len())
            .map(|step| crate::mir::normal_callable_semantic_package::fault_indices_after_normal_step_v2(
                fault_len, &indices, step))
            .collect::<Result<Vec<_>, _>>()?;
        let acquisition = acquisition.unwrap_or_else(|| (0..fault_len).collect());
        Ok(Self::from_residuals(normal, private_prefix, homes, after_normal, acquisition, &[]))
    }
}
