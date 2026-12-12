use super::super::source_loop_v2::{
    dynamic_branch_value_v1, producer_value_v2, text_producer_value_v2,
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
            let incoming = [value(then_source)?, value(else_source)?];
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
            let [(_, _, then_source), (_, _, else_source)] = join.source.incoming() else {
                return Err(reason());
            };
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
            let incoming = [value(then_source)?, value(else_source)?];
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
        for join in dynamic_joins {
            let reason = || reject("schedule-operation-source");
            let [(_, _, then_source), (_, _, else_source)] = join.source.incoming() else {
                return Err(reason());
            };
            let then_value =
                dynamic_branch_value_v1(&then_source.producer, self.values).ok_or_else(reason)?;
            let else_value =
                dynamic_branch_value_v1(&else_source.producer, self.values).ok_or_else(reason)?;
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
                [then_value, else_value],
                Some(LoopValueClassV2::Dynamic),
            )
            .ok_or_else(reason)?;
        }
        Ok(())
    }

    fn verify_branch_phi<Source>(
        &mut self,
        branch: &mut NormalBranch<'_>,
        join: &SourceLoopBranchPhiV2<Source>,
        [then_value, else_value]: [LoopValueKeyV1; 2],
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
