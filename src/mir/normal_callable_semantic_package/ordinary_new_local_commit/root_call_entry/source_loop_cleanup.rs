//! Resolved exits use one ordered Home cleanup plan.
//! No root Return identity, execution permission or second Home registry.
use super::*;

use crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2 as Product;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use std::rc::Rc;

type SourceCleanupRowV2 = (
    Option<LiveHomeV1>,
    super::super::RootHomeReleaseSubjectV1,
    HomeCleanupActionV1,
);

#[derive(Debug)]
pub(in crate::mir) struct SourceCleanupPlanV2<Exit> {
    exit: Exit,
    owner: FunctionOwnerIdV1,
    full: Vec<SourceCleanupRowV2>,
    normal: Vec<usize>,
    residuals: Vec<Vec<usize>>,
}
impl<Exit> SourceCleanupPlanV2<Exit> {
    fn new(
        exit: Exit,
        owner: FunctionOwnerIdV1,
        full: Vec<SourceCleanupRowV2>,
        normal: Vec<usize>,
    ) -> Result<Self, String> {
        // The Normal continuation can retain an outer Home, while Fault
        // still owes it an End. The published Text checker has no evidence
        // for skipping a younger concrete Text Home on a Normal End.
        let mut retained_text = false;
        for (index, (home, subject, _)) in full.iter().enumerate() {
            if !(matches!(home, Some(LiveHomeV1::Text(_))) ||
                home.is_none() && matches!(subject, super::super::RootHomeReleaseSubjectV1::TextCarrier(_)))
            {
                continue;
            }
            if !normal.contains(&index) {
                retained_text = true;
            } else if retained_text {
                return Err(freeze("root-cleanup-order/retained-text-order-unavailable"));
            }
        }
        let residuals = (0..normal.len())
            .map(|step| super::super::fault_indices_after_normal_step_v2(full.len(), &normal, step))
            .collect::<Result<_, _>>()?;
        Ok(Self { exit, owner, full, normal, residuals })
    }
    pub(in crate::mir) fn normal_operations(&self) -> Vec<HomeCleanupActionV1> {
        self.normal
            .iter()
            .map(|index| self.full[*index].2.clone())
            .collect()
    }
    pub(in crate::mir) fn fault_operations(&self) -> Vec<HomeCleanupActionV1> {
        self.full.iter().map(|row| row.2.clone()).collect()
    }
    pub(in crate::mir) fn transferred_dynamic_carriers_v2(&self) -> std::collections::BTreeSet<ValueId> {
        self.full.iter().filter_map(|(home, subject, operation)| match (home, subject, operation) {
            (_, _, HomeCleanupActionV1::GuardedInvoke {
                operation: InvokeOperation::DynamicCarrierEnd { carrier }, ..
            })
            | (None, super::super::RootHomeReleaseSubjectV1::Binding(_),
                HomeCleanupActionV1::Invoke(InvokeOperation::DynamicCarrierEnd { carrier })) => Some(*carrier),
            _ => None,
        }).collect()
    }
    pub(in crate::mir) fn residuals(&self) -> &[Vec<usize>] {
        &self.residuals
    }
    pub(in crate::mir) fn normal_is_empty(&self) -> bool {
        self.normal.is_empty()
    }
    /// Borrow the same root path algorithm with the original exit’s continuation. The
    /// caller must also corroborate all retained Invoke loans and exact census.
    pub(in crate::mir) fn validate_paths_v2(
        &self,
        function: &MirFunction,
        entry: BasicBlockId,
        continuation: BasicBlockId,
        frame: Option<ValueId>,
        text_arrays: &std::collections::BTreeSet<ValueId>,
        resolve: &mut impl FnMut(
            BasicBlockId,
            &HomeCleanupActionV1,
        ) -> Result<HomeCleanupActionV1, String>,
    ) -> Result<(), String> {
        let residuals = self
            .residuals
            .iter()
            .map(|indices| {
                indices
                    .iter()
                    .map(|index| self.full[*index].2.clone())
                    .collect()
            })
            .collect::<Vec<Vec<_>>>();
        super::super::super::root_cleanup_graph::ordered_paths::validate_to_continuation_v2(
            function,
            entry,
            continuation,
            &self.normal_operations(),
            &residuals,
            frame,
            resolve,
            text_arrays,
            &mut |_, _, _| Ok(true),
            None,
        ).map(drop)
    }
}

#[derive(Debug)]
pub(in crate::mir) struct SourceLoopExitV2 {
    product: Rc<Product>,
    port: usize,
    carrier_reads: Vec<crate::mir::builder::BindingValueObservationV2>,
}

pub(in crate::mir) type SourceLoopCleanupPlanV2 = SourceCleanupPlanV2<SourceLoopExitV2>;

impl SourceLoopCleanupPlanV2 {
    pub(in crate::mir) fn product(&self) -> &Rc<Product> {
        &self.exit.product
    }

    pub(in crate::mir) fn port(&self) -> usize {
        self.exit.port
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn prepare_source_loop_port_cleanup_v2(
        &self,
        product: &Rc<Product>,
        port: usize,
        carrier_reads: Vec<crate::mir::builder::BindingValueObservationV2>,
        function: &MirFunction,
    ) -> Result<SourceLoopCleanupPlanV2, String> {
        CallValidationContextV1::Lowering(self).require_original_source_loop_v2(product)?;
        let original = self
            .retained_source_loop_recipe_v2(
                product.source.source.owner(),
                product.source.source.site(),
            )?
            .ok_or_else(|| freeze("source-loop/cleanup-product-missing"))?;
        if !Rc::ptr_eq(original, product) {
            return Err(freeze("source-loop/cleanup-product-drift"));
        }
        let exit = SourceLoopExitV2 { product: Rc::clone(product), port, carrier_reads };
        let context = CallValidationContextV1::Lowering(self);
        let (full, normal) = exit.cleanup_order_v2(context, function)?;
        SourceCleanupPlanV2::new(exit, product.source.source.owner(), full, normal)
    }
}

impl SourceLoopExitV2 {
    fn cleanup_order_v2(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<(Vec<SourceCleanupRowV2>, Vec<usize>), String> {
        let ledger = context.ledger();
        let source = self.product.source.ports.get(self.port)
            .ok_or_else(|| freeze("source-loop/cleanup-port"))?;
        let homes: Vec<_> = self.product.port_fault_homes_v2(self.port)?.into_iter().rev().collect();
        let (full, mut normal) = super::super::source_home_end_selection_v2(
            ledger, &ledger.local_commits.borrow(), &homes, source.normal_ends(),
        )?.ok_or_else(|| freeze("source-loop/cleanup-end-unavailable"))?;
        let mut full: Vec<_> = full.into_iter()
            .map(|(home, subject, operation)| (Some(home), subject, operation)).collect();
        let carriers = self.product.port_dynamic_carrier_fault_producers_v2(self.port)?;
        if carriers.len() != self.carrier_reads.len() || carriers.len() > 1 {
            return Err(freeze("source-loop/cleanup-carrier-order"));
        }
        for ((binding, producer), read) in carriers.iter().zip(&self.carrier_reads) {
            ExpressionReferenceReadV1::validate_loop_binding_v2(*binding, producer, read, context, function)?;
            let prior = self.product.source.condition.prior_homes();
            let at = full.iter().position(|(home, _, _)| home.as_ref().is_some_and(|home|
                prior.contains(home))).unwrap_or(full.len());
            let end = ledger.project_loop_carrier_end_v2(
                read, producer, "source-loop/cleanup-carrier-source", "source-loop/cleanup-carrier-end",
            )?.ok_or_else(|| freeze("source-loop/cleanup-carrier-end"))?;
            if let Some(displaced) = self.product.displaced_dynamic_entry_home_v2(*binding) {
                let mut matches = full.iter_mut().filter(|(home, _, _)| home.as_ref() == Some(&displaced));
                let row = matches.next().ok_or_else(|| freeze("source-loop/cleanup-carrier-source"))?;
                if matches.next().is_some() {
                    return Err(freeze("source-loop/cleanup-carrier-source"));
                }
                row.2 = end;
            } else {
                full.insert(at, (None, super::super::RootHomeReleaseSubjectV1::Binding(*binding), end));
                super::super::root_home::splice_cleanup_indices_v2(&mut normal, at, 1, false);
            }
        }
        Ok((full, normal))
    }
}

#[path = "source_loop_cleanup_validation.rs"]
mod validation;

#[path = "lexical_cleanup.rs"]
mod lexical_cleanup;
