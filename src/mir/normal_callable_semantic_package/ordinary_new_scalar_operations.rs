//! Same scalar source evidence joined to its original ordinary Binary append.
//! This is physical correspondence, not execution or derived-reuse authority.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1 as Source;
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, MirFunction, MirInstruction, ValueId};

use crate::mir::builder::LocalSsaPhysicalRelationV1;

type Binding = (BasicBlockId, MirInstruction);

pub(super) type ScalarConsumerObservationV1 =
    (Rc<OriginalScalarAppendV1>, Rc<LocalSsaPhysicalRelationV1>);

/// Lower's emission table for scalar operations and fixed null comparisons:
/// each original Binary append, the same-frame consumers of one owner, and the
/// NullCompare emitted where Resolve fixed the result. The callers validate
/// source, SSA and positions before recording; the table keeps the rows and
/// their one-time rules and never reaches back to the ledger.
#[derive(Debug, Default)]
pub(in crate::mir) struct ScalarEmissionTableV1 {
    appends: RefCell<BTreeMap<OwnedExprSiteV1, Rc<OriginalScalarAppendV1>>>,
    /// An owner with a row was handed off once (possibly with no consumer);
    /// an owner without a row was not.
    consumers: RefCell<BTreeMap<FunctionOwnerIdV1, Vec<ScalarConsumerObservationV1>>>,
    /// A site emitted twice differently keeps `None`, which the final check
    /// refuses as a conflict.
    null_comparisons: RefCell<BTreeMap<OwnedExprSiteV1, Option<Binding>>>,
}

impl ScalarEmissionTableV1 {
    /// The already recorded append of this exact source law. No MIR search or
    /// equal-shaped source can substitute for the original affine receipt.
    pub(in crate::mir) fn original_v1(
        &self,
        source: &Rc<Source>,
    ) -> Result<Rc<OriginalScalarAppendV1>, String> {
        let site = OwnedExprSiteV1::new(source.owner(), source.binary().site().clone());
        let rows = self.appends.borrow();
        let row = rows.get(&site).ok_or_else(|| reject("append-missing"))?;
        if !Rc::ptr_eq(row.source(), source) {
            return Err(reject("source-membership"));
        }
        Ok(Rc::clone(row))
    }

    pub(in crate::mir) fn visit_originals_v1(
        &self,
        mut visit: impl FnMut(&Rc<OriginalScalarAppendV1>) -> Result<(), String>,
    ) -> Result<(), String> {
        for row in self.appends.borrow().values() {
            visit(row)?;
        }
        Ok(())
    }

    fn holds_append_v1(&self, site: &OwnedExprSiteV1, row: &Rc<OriginalScalarAppendV1>) -> bool {
        self.appends
            .borrow()
            .get(site)
            .is_some_and(|recorded| Rc::ptr_eq(recorded, row))
    }

    fn record_append_v1(
        &self,
        site: OwnedExprSiteV1,
        row: OriginalScalarAppendV1,
    ) -> Result<Rc<OriginalScalarAppendV1>, String> {
        let mut appends = self.appends.borrow_mut();
        if appends.contains_key(&site) {
            return Err(reject("duplicate-original"));
        }
        let row = Rc::new(row);
        appends.insert(site, Rc::clone(&row));
        Ok(row)
    }

    fn record_consumers_v1(
        &self,
        owner: FunctionOwnerIdV1,
        rows: Vec<ScalarConsumerObservationV1>,
    ) -> Result<(), String> {
        let mut consumers = self.consumers.borrow_mut();
        if consumers.contains_key(&owner) {
            return Err(reject("duplicate-consumer-handoff"));
        }
        consumers.insert(owner, rows);
        Ok(())
    }

    /// `None` when this owner was never handed off.
    fn visit_consumers_v1(
        &self,
        owner: FunctionOwnerIdV1,
        visit: &mut impl FnMut(
            &Rc<OriginalScalarAppendV1>,
            &Rc<LocalSsaPhysicalRelationV1>,
        ) -> Result<(), String>,
    ) -> Option<Result<(), String>> {
        let consumers = self.consumers.borrow();
        let rows = consumers.get(&owner)?;
        Some(rows.iter().try_for_each(|(original, relation)| visit(original, relation)))
    }

    /// Record one emitted NullCompare. The same row again is accepted; a
    /// different row turns the site into a conflict for good.
    pub(super) fn record_null_comparison_v1(&self, site: OwnedExprSiteV1, original: Binding) {
        let mut emitted = self.null_comparisons.borrow_mut();
        let same = emitted
            .get(&site)
            .map(|previous| previous.as_ref() == Some(&original));
        match same {
            None => {
                emitted.insert(site, Some(original));
            }
            Some(true) => {}
            Some(false) => {
                emitted.insert(site, None);
            }
        }
    }

    pub(super) fn null_comparisons_v1(&self) -> BTreeMap<OwnedExprSiteV1, Option<Binding>> {
        self.null_comparisons.borrow().clone()
    }
}

#[derive(Debug)]
pub(in crate::mir) struct OriginalScalarAppendV1 {
    source: Rc<Source>,
    children: (ValueId, ValueId),
    original: Binding,
    operand_relations: [Rc<LocalSsaPhysicalRelationV1>; 2],
    divisor: Option<Binding>,
}

impl OriginalScalarAppendV1 {
    #[cfg(test)]
    pub(in crate::mir) fn fixture_for_correspondence_test(
        builder: &mut crate::mir::builder::MirBuilder,
        left: ValueId,
    ) -> Rc<Self> {
        let (ledger, sources) = Self::source_inventory_for_correspondence_test();
        let source = sources
            .into_iter()
            .find(|source| source.positive_divisor().is_some())
            .unwrap();
        let operator = match source_operator(&source).unwrap() {
            BinaryOp::Sub => crate::ast::BinaryOperator::Subtract,
            BinaryOp::Div => crate::ast::BinaryOperator::Divide,
            _ => unreachable!("scalar source fixture"),
        };
        let right = crate::mir::builder::emission::constant::emit_integer(builder, 4).unwrap();
        let (completed, relations) = builder
            .build_source_scalar_with_divisor_from_values_recorded(operator, left, right, None)
            .unwrap();
        let entry = builder.current_block_for_test().unwrap();
        let mut function = crate::mir::test_support::function(
            "correspondence/0".into(),
            vec![],
            crate::mir::MirType::Integer,
            crate::mir::EffectMask::PURE,
            entry,
        );
        function.blocks.get_mut(&entry).unwrap().instructions =
            builder.instructions_for_test();
        ledger
            .record_scalar_operation_append_v1(
                source,
                (left, right),
                relations,
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                &function,
            )
            .unwrap()
    }

    #[cfg(test)]
    pub(in crate::mir) fn source_inventory_for_correspondence_test(
    ) -> (Rc<OrdinaryNewClaimLedgerV1>, Vec<Rc<Source>>) {
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(include_str!(
            "../../../lang/src/hako_alloc/memory/size_class_box.hako"
        )).unwrap();
        let ledger = Rc::clone(&package.ordinary_new_claim_ledger);
        // The scalar sources of each owner, as the ledger's source inventory
        // observes them for correspondence; not the root flow's record.
        let sources = package
            .batch()
            .declarations()
            .flat_map(|declaration| {
                ledger
                    .scalar_operation_sources_v1(declaration.owner())
                    .expect("scalar source inventory")
            })
            .collect();
        (ledger, sources)
    }

    pub(in crate::mir) fn source(&self) -> &Rc<Source> {
        &self.source
    }
    pub(in crate::mir) fn children(&self) -> (ValueId, ValueId) {
        self.children
    }
    pub(in crate::mir) fn original(&self) -> &Binding {
        &self.original
    }
    pub(in crate::mir) fn operand_relations(&self) -> &[Rc<LocalSsaPhysicalRelationV1>; 2] {
        &self.operand_relations
    }
    /// Expression wrappers consume the same recorded operands and their SSA
    /// dependencies; direct arithmetic equality cannot erase a pinned Copy.
    pub(in crate::mir) fn validate_expression_operands_v1(
        &self,
        children: (ValueId, ValueId),
        destination: ValueId,
        bindings: &[Binding],
    ) -> Result<(), String> {
        if self.children != children
            || self.original.1.dst_value() != Some(destination)
            || !matches!(self.original.1, MirInstruction::BinOp { op, .. } if Some(op) == self.source.integer_operator_v1())
            || !bindings.contains(&self.original)
        {
            return Err(reject("operand-correspondence"));
        }
        for relation in &self.operand_relations {
            if relation
                .target_binding()
                .is_some_and(|target| !bindings.contains(target))
            {
                return Err(reject("operand-correspondence"));
            }
        }
        Ok(())
    }
    pub(in crate::mir) fn divisor(&self) -> Option<&Binding> {
        self.divisor.as_ref()
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn record_scalar_operation_append_v1(
        &self,
        source: Rc<Source>,
        children: (ValueId, ValueId),
        relations: [Rc<LocalSsaPhysicalRelationV1>; 2],
        completed: &crate::mir::builder::ops::CompletedOrdinaryBinaryV1,
        index: &crate::mir::builder::LocalSsaPhysicalIndexV1,
        function: &MirFunction,
    ) -> Result<Rc<OriginalScalarAppendV1>, String> {
        self.with_function_geometry_v1(function, |geometry| {
            let site = OwnedExprSiteV1::new(source.owner(), source.binary().site().clone());
            let current = self
                .prepare_scalar_operation_source_v1(
                    source.owner(),
                    &site,
                    Some(source_operator(&source)?),
                )?
                .ok_or_else(|| reject("source-missing"))?;
            if !Rc::ptr_eq(&source, &current) {
                return Err(reject("source-membership"));
            }
            let original = completed
                .arithmetic_original()
                .ok_or_else(|| reject("append-missing"))?;
            let MirInstruction::BinOp { dst, op, lhs, rhs } = &original.1 else {
                return Err(reject("append-shape"));
            };
            if *dst != completed.value()
                || *op != source_operator(&source)?
                || unique_definition(geometry, *dst)? != *original
            {
                return Err(reject("append-identity"));
            }
            if relations[0].values() != (children.0, *lhs)
                || relations[1].values() != (children.1, *rhs)
            {
                return Err(reject("operand-correspondence"));
            }
            for relation in &relations {
                index.require_member(relation)?;
                relation.verify_with_geometry(geometry)?;
            }
            let divisor = match source.positive_divisor() {
                Some(expected) => {
                    if expected <= 0 {
                        return Err(reject("divisor-producer"));
                    }
                    Some(
                        crate::mir::verification::utils::exact_integer_operand_origin(
                            geometry, children.1, original, expected,
                        )
                        .ok_or_else(|| reject("divisor-producer"))?,
                    )
                }
                None => None,
            };
            self.scalar_emissions.record_append_v1(
                site,
                OriginalScalarAppendV1 {
                    source,
                    children,
                    original: original.clone(),
                    operand_relations: relations,
                    divisor,
                },
            )
        })
    }

    /// Retain the complete same-frame consumer set only after all rows validate.
    pub(in crate::mir) fn record_scalar_operation_consumers_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        index: &crate::mir::builder::LocalSsaPhysicalIndexV1,
    ) -> Result<(), String> {
        self.with_function_geometry_v1(function, |geometry| {
            let expected = self.scalar_operation_sources_v1(owner)?;
            let originals: Vec<_> = index.scalar_originals().collect();
            if originals.len() != expected.len() {
                return Err(reject("original-coverage"));
            }
            let recorded = &self.scalar_emissions;
            let mut sites = BTreeSet::new();
            for original in originals {
                let source = original.source();
                if source.owner() != owner || !expected.iter().any(|row| Rc::ptr_eq(row, source)) {
                    return Err(reject("source-membership"));
                }
                let site = OwnedExprSiteV1::new(owner, source.binary().site().clone());
                if !sites.insert(site.clone()) || !recorded.holds_append_v1(&site, original) {
                    return Err(reject("original-membership"));
                }
                let value = original
                    .original()
                    .1
                    .dst_value()
                    .ok_or_else(|| reject("append-shape"))?;
                if unique_definition(geometry, value)? != *original.original() {
                    return Err(reject("append-identity"));
                }
                for relation in original.operand_relations() {
                    index.require_member(relation)?;
                    relation.verify_with_geometry(geometry)?;
                }
            }
            let mut targets = BTreeSet::new();
            let mut collected = Vec::new();
            for (original, relation) in index.scalar_observations() {
                let source = original.source();
                let site = OwnedExprSiteV1::new(owner, source.binary().site().clone());
                if source.owner() != owner || !recorded.holds_append_v1(&site, original) {
                    return Err(reject("derived-source-membership"));
                }
                index.require_member(relation)?;
                relation.verify_with_geometry(geometry)?;
                let (from, to) = relation.values();
                if from == to
                    || !targets.insert(to)
                    || !index
                        .scalar_source_for(from)
                        .is_some_and(|row| Rc::ptr_eq(row, original))
                    || !index
                        .scalar_source_for(to)
                        .is_some_and(|row| Rc::ptr_eq(row, original))
                {
                    return Err(reject("derived-target"));
                }
                collected.push((Rc::clone(original), Rc::clone(relation)));
            }
            index.validate_scalar_consumer_coverage(&targets)?;
            if expected.is_empty() && collected.is_empty() {
                return Ok(());
            }
            self.scalar_emissions.record_consumers_v1(owner, collected)
        })
    }

    pub(super) fn scalar_operation_bindings_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Vec<Binding>, String> {
        let mut bindings = Vec::new();
        self.scalar_emissions.visit_originals_v1(|original| {
            if original.source().owner() == owner {
                bindings.push(original.original().clone());
                for relation in original.operand_relations() {
                    relation.append_required_bindings(&mut bindings);
                }
            }
            Ok(())
        })?;
        self.visit_scalar_operation_consumers_v1(owner, |_, relation| {
            relation.append_required_bindings(&mut bindings);
            Ok(())
        })?;
        Ok(bindings)
    }

    pub(super) fn verify_finished_scalar_operations_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut project: impl FnMut(&Binding) -> Result<Option<Binding>, String>,
    ) -> Result<(), String> {
        self.with_function_geometry_v1(function, |geometry| {
            self.scalar_emissions.visit_originals_v1(|original| {
                if original.source().owner() == owner {
                    let Some(mapped) = project(original.original())? else {
                        return Err(reject("mandatory-original-removed"));
                    };
                    let value = mapped.1.dst_value().ok_or_else(|| reject("append-shape"))?;
                    if unique_definition(geometry, value)? != mapped {
                        return Err(reject("finished-original-producer"));
                    }
                    for relation in original.operand_relations() {
                        relation.verify_projected_with_geometry(geometry, &mut project)?;
                    }
                    if let Some(divisor) = original.divisor() {
                        project(divisor)?;
                    }
                }
                Ok(())
            })?;
            self.visit_scalar_operation_consumers_v1(owner, |_, relation| {
                relation.verify_projected_with_geometry(geometry, &mut project)
            })
        })
    }

    pub(in crate::mir) fn visit_scalar_operation_consumers_v1(
        &self,
        owner: FunctionOwnerIdV1,
        mut visit: impl FnMut(
            &Rc<OriginalScalarAppendV1>,
            &Rc<LocalSsaPhysicalRelationV1>,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(visited) = self.scalar_emissions.visit_consumers_v1(owner, &mut visit) {
            return visited;
        }
        // Only an owner that was never handed off looks at its sources.
        if self.has_scalar_operation_source_v1(owner)? {
            return Err(reject("consumer-handoff-missing"));
        }
        Ok(())
    }
}

pub(super) fn source_operator(source: &Source) -> Result<BinaryOp, String> {
    source
        .integer_operator_v1()
        .ok_or_else(|| reject("source-operator"))
}

fn unique_definition(
    function: &crate::mir::verification::geometry::FunctionVerificationGeometry<'_>,
    value: ValueId,
) -> Result<Binding, String> {
    let (block, _, row) = function
        .definition(value)
        .ok_or_else(|| reject("producer-missing"))?;
    if function.instruction_definition_count(value) != 1 {
        return Err(reject("producer-duplicate"));
    }
    Ok((block, row.clone()))
}

pub(super) fn reject(reason: &str) -> String {
    format!("[freeze:contract][scalar-original/{reason}]")
}

#[cfg(test)]
#[path = "ordinary_new_scalar_operation_tests.rs"]
mod tests;
