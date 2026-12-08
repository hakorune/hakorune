use std::collections::{BTreeMap, BTreeSet};

use crate::mir::resolved_semantics::{SourceBindingSiteV1, SourceExprSiteV1};
use crate::mir::source_core_receiver::SourceCoreReceiverFactV1;

use super::expression_proof::I64ExpressionFactV1;
use super::{NormalIntegerComparisonV1, NormalReturnValueV1 as NormalValue};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct ReachingNormalValueV1 {
    pub(super) kind: NormalValue,
    pub(super) original_formal: Option<u32>,
    pub(super) comparison: Option<SourceExprSiteV1>,
}

impl ReachingNormalValueV1 {
    fn merge(&self, other: &Self) -> Option<Self> {
        let original_formal = self
            .original_formal
            .filter(|_| self.original_formal == other.original_formal);
        let kind = if self.kind == other.kind {
            self.kind
        } else if original_formal.is_some()
            && matches!(
                (self.kind, other.kind),
                (NormalValue::Borrowed, NormalValue::I64)
                    | (NormalValue::I64, NormalValue::Borrowed)
            )
        {
            // Both paths still hold the same argument. The unchecked path
            // prevents an I64 result, but the borrow can still be returned.
            NormalValue::Borrowed
        } else {
            return None;
        };
        let comparison = (kind == NormalValue::I64
            && original_formal.is_some()
            && self.comparison == other.comparison)
            .then(|| self.comparison.clone())
            .flatten();
        Some(Self {
            kind,
            original_formal,
            comparison,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ResultBindingV1 {
    Resolved(SourceBindingSiteV1),
    Name(String),
}

pub(super) type NormalBindingsV1 = BTreeMap<ResultBindingV1, ReachingNormalValueV1>;

pub(super) fn merge_normal_bindings(
    mut left: NormalBindingsV1,
    right: &NormalBindingsV1,
) -> NormalBindingsV1 {
    left.retain(|name, value| {
        let Some(joined) = right.get(name).and_then(|other| value.merge(other)) else {
            return false;
        };
        *value = joined;
        true
    });
    left
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ExpressionEnvironmentV1 {
    pub(super) i64_bindings: BTreeMap<ResultBindingV1, I64ExpressionFactV1>,
    pub(super) normal_bindings: NormalBindingsV1,
    pub(super) core_receiver_bindings: BTreeMap<ResultBindingV1, SourceCoreReceiverFactV1>,
}

impl ExpressionEnvironmentV1 {
    pub(super) fn merge(left: &Self, right: &Self) -> Self {
        let i64_bindings = left
            .i64_bindings
            .iter()
            .filter_map(|(name, left_fact)| {
                right.i64_bindings.get(name).map(|right_fact| {
                    (
                        name.clone(),
                        I64ExpressionFactV1::merge_paths(left_fact, right_fact),
                    )
                })
            })
            .collect();
        let core_receiver_bindings = left
            .core_receiver_bindings
            .iter()
            .filter_map(|(name, left_fact)| {
                right
                    .core_receiver_bindings
                    .get(name)
                    .filter(|right_fact| *right_fact == left_fact)
                    .map(|_| (name.clone(), *left_fact))
            })
            .collect();
        let normal_bindings =
            merge_normal_bindings(left.normal_bindings.clone(), &right.normal_bindings);
        Self {
            i64_bindings,
            normal_bindings,
            core_receiver_bindings,
        }
    }

    pub(super) fn discard_scope(&mut self, declarations: &[SourceBindingSiteV1]) {
        for declaration in declarations {
            let key = ResultBindingV1::Resolved(declaration.clone());
            self.i64_bindings.remove(&key);
            self.normal_bindings.remove(&key);
            self.core_receiver_bindings.remove(&key);
        }
    }

    pub(super) fn normal_integer_comparisons_v1(&self) -> Vec<NormalIntegerComparisonV1> {
        self.normal_bindings
            .values()
            .filter_map(|value| {
                let site = value.comparison.as_ref()?;
                let formal = value.original_formal?;
                (value.kind == NormalValue::I64).then(|| NormalIntegerComparisonV1 {
                    formal,
                    site: site.clone(),
                })
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub(super) fn binding_count(&self) -> usize {
        self.i64_bindings
            .len()
            .saturating_add(self.core_receiver_bindings.len())
    }
}
