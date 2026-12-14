use super::super::source_loop_v2::{
    branch_acquisition_input_v1, dynamic_branch_value_v1, producer_value_v2, text_producer_value_v2,
};
use super::*;

struct NormalBranch<'a> {
    block: &'a LoopRecipeBlockV2,
    position: &'a mut usize,
    source_if: LoopItemKeyV1,
    available: &'a BTreeSet<LoopValueKeyV1>,
    then_values: Option<&'a BTreeSet<LoopValueKeyV1>>,
    else_values: Option<&'a BTreeSet<LoopValueKeyV1>>,
}

impl ScheduleCheck<'_, '_> {
    pub(super) fn verify_normal_branch_joins(
        &mut self,
        block: &LoopRecipeBlockV2,
        position: &mut usize,
        source_if: LoopItemKeyV1,
        site: &SourceStmtSiteV1,
        then_values: Option<&BTreeSet<LoopValueKeyV1>>,
        else_values: Option<&BTreeSet<LoopValueKeyV1>>,
        available: &BTreeSet<LoopValueKeyV1>,
        joins: &[SourceLoopBranchPhiV2],
        text_joins: &[SourceLoopTextBranchPhiV2],
        dynamic_joins: &[SourceLoopDynamicBranchPhiV2],
    ) -> Result<(), String> {
        let mut branch = NormalBranch {
            block,
            position,
            source_if,
            available,
            then_values,
            else_values,
        };
        for join in joins {
            let reason = || reject("schedule-operation-source");
            let [(_, _, then_source), (_, _, else_source)] = join.source.incoming() else {
                return Err(reason());
            };
            let value = |source| {
                producer_value_v2(
                    source,
                    self.source,
                    self.recipe,
                    self.values,
                    self.bindings,
                    self.draft,
                )
                .ok_or_else(reason)
            };
            let incoming = (value(then_source)?, value(else_source)?);
            if !join.source.corroborates_original() || join.source.site() != site {
                return Err(reason());
            }
            self.verify_branch_phi(&mut branch, join, incoming, None)
                .ok_or_else(reason)?;
            self.verify_branch_write(
                &mut branch,
                join,
                join.source.binding(),
                LoopValueClassV2::I64,
            )
            .ok_or_else(reason)?;
        }
        for join in text_joins {
            let reason = || reject("schedule-text-operation-source");
            let (then_source, else_source) = join.source.normal_producers();
            let value = |source| {
                text_producer_value_v2(
                    source,
                    self.source,
                    self.recipe,
                    self.values,
                    self.bindings,
                    self.draft,
                )
                .ok_or_else(reason)
            };
            let incoming = (value(then_source)?, value(else_source)?);
            if !join.source.corroborates_original() || join.source.site() != site {
                return Err(reason());
            }
            self.verify_branch_phi(&mut branch, join, incoming, Some(LoopValueClassV2::Text))
                .ok_or_else(reason)?;
            self.verify_branch_write(
                &mut branch,
                join,
                join.source.binding(),
                LoopValueClassV2::Text,
            )
            .ok_or_else(reason)?;
        }
        for entry in dynamic_joins {
            let reason = || reject("schedule-operation-source");
            let join = &entry.phi;
            let incoming = |arm: usize| {
                if let Some((_, result)) = entry.acquisitions[arm] {
                    return Some(result);
                }
                let producer = join.source.incoming()[arm].2.carrier()?;
                dynamic_branch_value_v1(producer, self.values, self.draft.dynamic_joins_v2())
            };
            if !join.source.corroborates_original()
                || join.source.site() != site
                || join.binding.is_some()
                || join.write_item.is_some()
            {
                return Err(reason());
            }
            self.verify_branch_phi(
                &mut branch,
                join,
                (incoming(0).ok_or_else(reason)?, incoming(1).ok_or_else(reason)?),
                Some(LoopValueClassV2::Dynamic),
            )
            .ok_or_else(reason)?;
        }
        Ok(())
    }

    /// The branch suffix contains precisely the checked calls from its source
    /// edge. Their typed Normal results are the inputs of the existing Phi.
    pub(super) fn verify_branch_acquisitions(
        &mut self,
        block: &LoopRecipeBlockV2,
        position: &mut usize,
        available: &mut BTreeSet<LoopValueKeyV1>,
        joins: &[SourceLoopDynamicBranchPhiV2],
        arm: usize,
        alive: bool,
    ) -> Result<(), String> {
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1 as Input;
        let reason = || reject("schedule-operation-source");
        for join in joins {
            let source = &join.phi.source;
            let input = &source.incoming()[arm].2;
            let Some((item, result)) = join.acquisitions[arm] else {
                if input.carrier().is_none() {
                    return Err(reason());
                }
                continue;
            };
            let Input::Acquire { definition, .. } = input else {
                return Err(reason());
            };
            let original = branch_acquisition_input_v1(definition, source.binding().owner(), self.source, self.recipe, self.values)
                .ok_or_else(reason)?;
            if !alive || !available.contains(&original)
                || block.items.get(*position) != Some(&item)
                || !self.items.insert(item) || self.draft.operations.contains_key(&item)
                || !matches!(self.recipe.items.get(item.raw() as usize).map(|row| &row.item),
                    Some(LoopRecipeItemV2::Operation { operation: LoopOperationV2::CallSlot {
                        receiver: None, args, result: Some(actual)
                    } }) if args.as_slice() == [original] && *actual == result)
                || !available.insert(result)
            {
                return Err(reason());
            }
            *position += 1;
        }
        Ok(())
    }

    fn verify_branch_phi<Source>(
        &mut self,
        branch: &mut NormalBranch<'_>,
        join: &SourceLoopBranchPhiV2<Source>,
        (then_value, else_value): (LoopValueKeyV1, LoopValueKeyV1),
        class: Option<LoopValueClassV2>,
    ) -> Option<()> {
        if branch.block.items.get(*branch.position) != Some(&join.item)
            || !self.items.insert(join.item)
            || self.draft.operations.contains_key(&join.item)
            || branch
                .then_values
                .is_none_or(|values| !values.contains(&then_value))
            || branch
                .else_values
                .is_none_or(|values| !values.contains(&else_value))
            || branch.available.contains(&join.result)
            || class.is_some_and(|class| {
                self.recipe
                    .values
                    .get(join.result.raw() as usize)
                    .is_none_or(|value| value.key != join.result || value.class != class)
            })
            || !matches!(self.recipe.items[join.item.raw() as usize].item,
                LoopRecipeItemV2::Operation { operation: LoopOperationV2::BranchPhi {
                    source_if, then_value: actual_then, else_value: actual_else, result
                } } if source_if == branch.source_if && actual_then == then_value
                    && actual_else == else_value && result == join.result)
        {
            return None;
        }
        *branch.position += 1;
        Some(())
    }

    fn verify_branch_write<Source>(
        &mut self,
        branch: &mut NormalBranch<'_>,
        join: &SourceLoopBranchPhiV2<Source>,
        source_binding: BindingRefV1,
        class: LoopValueClassV2,
    ) -> Option<()> {
        let (binding, write_item) = match (join.binding, join.write_item) {
            (Some(binding), Some(write_item)) => (binding, write_item),
            (None, None) => return Some(()),
            _ => return None,
        };
        let is_carrier = self.recipe.carriers.iter().any(|row| {
            row.owner_loop == self.recipe.root_loop && row.binding == binding && row.class == class
        });
        if self.bindings.get(&source_binding) != Some(&binding)
            || !self.source.headers.contains_key(&source_binding)
            || !is_carrier
            || branch.block.items.get(*branch.position) != Some(&write_item)
            || !self.items.insert(write_item)
            || self.draft.operations.contains_key(&write_item)
            || !matches!(self.recipe.items[write_item.raw() as usize].item,
                LoopRecipeItemV2::Operation { operation: LoopOperationV2::WriteBinding {
                    binding: actual_binding, value
                } } if actual_binding == binding && value == join.result)
        {
            return None;
        }
        *branch.position += 1;
        Some(())
    }
}
