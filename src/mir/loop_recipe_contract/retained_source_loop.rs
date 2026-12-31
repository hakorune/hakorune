//! Retains the original loop source, its preissued plan and the sealed recipe.

use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::SourceStmtSiteV1;

#[derive(Debug)]
pub(crate) struct RetainedSourceLoopProductV1 {
    source: Option<std::rc::Rc<crate::mir::builder::RetainedCallableLoopSourceV1>>,
    plan: std::cell::RefCell<
        Option<Result<crate::mir::builder::PreissuedCallableLoopSourcePlanV1, String>>,
    >,
    source_product: std::cell::OnceCell<
        Result<
            std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
            String,
        >,
    >,
    // Why the owner's walk made no product here; only names a later refusal.
    scan_refusal: std::cell::Cell<Option<&'static str>>,
}
impl RetainedSourceLoopProductV1 {
    pub(in crate::mir) fn issue(
        input: ResolvedOwnerLoweringInputV1<'_>,
        site: &SourceStmtSiteV1,
        policy: crate::mir::builder::LoopFactsPolicyFrameV1,
    ) -> std::rc::Rc<Self> {
        let plan =
            crate::mir::builder::issue_preissued_callable_loop_source_plan_v1(input, site, policy);
        if let Err(reason) = &plan {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[source-loop] owner={:?} site={site:?} original planner issuance failed: {reason}", input.owner());
            }
        }
        let source = plan
            .as_ref()
            .ok()
            .map(|plan| std::rc::Rc::clone(plan.original_source_v1()));
        std::rc::Rc::new(Self {
            source,
            plan: std::cell::RefCell::new(Some(plan)),
            source_product: std::cell::OnceCell::new(),
            scan_refusal: std::cell::Cell::new(None),
        })
    }
}
impl RetainedSourceLoopProductV1 {
    pub(crate) fn observation_source_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
    ) -> Option<std::rc::Rc<crate::mir::builder::RetainedCallableLoopSourceV1>> {
        let source = self.source.as_ref()?;
        source.condition_source_v1(input)?;
        Some(std::rc::Rc::clone(source))
    }
    /// Retain one consuming source projection in the SAME selected row. Source
    /// failure is terminal, and this logical product grants no Home After.
    pub(crate) fn retain_source_product_v2(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        pending: crate::mir::resolved_semantics::home_new_prefix::PendingSourceLoopScanV1,
    ) -> Result<
        std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        String,
    > {
        let source = self
            .source
            .as_ref()
            .ok_or("[freeze:contract][source-loop/row-source-missing]")?;
        if !std::rc::Rc::ptr_eq(source, &pending.summary.source) {
            return Err("[freeze:contract][source-loop/row-source-drift]".into());
        }
        if self.source_product.get().is_some() {
            return Err("[freeze:contract][source-loop/product-already-retained]".into());
        }
        // Recheck the original Resolve source after the body scan.
        if self
            .observation_source_v1(input)
            .as_ref()
            .is_none_or(|original| !std::rc::Rc::ptr_eq(source, original))
        {
            return Err("[freeze:contract][source-loop/row-plan-drift]".into());
        }
        let source_refusal = pending.summary.refused.clone();
        let product = crate::mir::loop_recipe_contract::produce_source_loop_product_v2(
            input, pending,
        )
        .map(std::rc::Rc::new)
        .map_err(|reason| {
            let issue = format!(
                "{reason}; owner={:?}; function={:?}; loop={:?}",
                input.owner(),
                crate::mir::resolved_semantics::CallableHeaderSyntaxViewV1::from_function_ast(
                    input.source().root()
                )
                .map(|header| header.name()),
                source.site()
            );
            let issue = match source_refusal {
                Some(refusal) => refusal.append_cause(issue, source.site()),
                None => issue,
            };
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[source-loop] original source Loop proof failed: {issue}");
            }
            issue
        });
        self.source_product
            .set(product)
            .map_err(|_| "[freeze:contract][source-loop/product-already-retained]".to_owned())?;
        self.source_product
            .get()
            .unwrap()
            .as_ref()
            .map(std::rc::Rc::clone)
            .map_err(Clone::clone)
    }
}

impl RetainedSourceLoopProductV1 {
    pub(in crate::mir) fn retained_source(&self) -> Option<&std::rc::Rc<crate::mir::builder::RetainedCallableLoopSourceV1>> {
        self.source.as_ref()
    }

    pub(in crate::mir) fn source_product(&self) -> Option<&Result<std::rc::Rc<super::VerifiedSourceLoopProductV2>, String>> {
        self.source_product.get()
    }

    pub(in crate::mir) fn note_scan_refusal_v1(&self, label: &'static str) {
        self.scan_refusal.set(Some(label));
    }

    /// The first recorded reason this loop has no usable source plan.
    pub(in crate::mir) fn refusal_cause_v1(&self) -> Option<String> {
        self.plan.borrow().as_ref().and_then(|plan| plan.as_ref().err().cloned())
            .or_else(|| self.source_product.get().and_then(|product| product.as_ref().err().cloned()))
            .or_else(|| self.scan_refusal.get().map(str::to_owned))
    }

    pub(in crate::mir) fn has_plan(&self) -> bool {
        self.plan.borrow().is_some()
    }

    pub(in crate::mir) fn take_plan_v2(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Result<crate::mir::builder::PreissuedCallableLoopSourcePlanV1, String> {
        let product = self
            .source_product
            .get()
            .map(|row| row.as_ref().map(std::rc::Rc::clone).map_err(Clone::clone))
            .transpose()?;
        let mut retained = self.plan.borrow_mut();
        let plan = retained
            .as_ref()
            .ok_or_else(|| "[freeze:contract][preissued-loop/already-taken]".to_owned())?
            .as_ref()
            .map_err(Clone::clone)?;
        if plan.owner() != owner
            || plan.site() != site
            || self.source.as_ref().is_none_or(|source| {
                !std::rc::Rc::ptr_eq(source, plan.original_source_v1())
            })
        {
            return Err("[freeze:contract][source-loop/plan-row-identity]".into());
        }
        if let Some(product) = &product {
            plan.validate_source_product_attachment_v2(product)?;
        }
        let mut plan = retained
            .take()
            .expect("checked affine slot")
            .expect("checked planner outcome");
        if let Some(product) = product {
            plan.attach_source_product_v2(product)?;
        }
        Ok(plan)
    }
}
