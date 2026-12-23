//! Script typed-array source rows, kept for their first refusal only.
//! A Script-root `return` is refused in Resolve, so no typed-array Script
//! completes its root terminal: the rows name the first unavailable local in
//! source order, else the missing root terminal. No recipe, consumption state
//! or physical instruction is issued.

use crate::mir::resolved_semantics::{
    BodyExpressionShapeV1, ResolvedInitializerRelationV1, ResolvedLexicalRefV1,
    ResolvedLiteralSourceV1, ScriptRootSemanticDispositionV1, SourceBindingSiteV1,
    SourceNodeSiteV1, SourcePathSegmentV1, VerifiedResolvedScriptV1,
    VerifiedScriptRootDemandWindowV1,
};
use hakorune_runtime::typed_array_contract_spec::parse_annotation;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::mir::builder) struct ArraySourceLifecycleRows {
    /// Each root typed-array local and its unavailable reason, if any.
    rows: BTreeMap<SourceNodeSiteV1, Option<&'static str>>,
}

impl ArraySourceLifecycleRows {
    pub(super) fn issue(
        product: &VerifiedResolvedScriptV1,
        window: &VerifiedScriptRootDemandWindowV1,
    ) -> Result<Self, &'static str> {
        let mut result = Self::default();
        let mut aliases = BTreeSet::new();
        let mut prefix_available = true;
        let source = &product.core().data().expression_source;
        for entry in window.entries() {
            if matches!(
                entry.semantic(),
                ScriptRootSemanticDispositionV1::Transparent(_)
            ) {
                continue;
            }
            let locals = source
                .initializers()
                .filter(|relation| {
                    matches!(
                        relation.declaration_site(),
                        SourceBindingSiteV1::Local { statement, .. } if statement == entry.site()
                    )
                })
                .collect::<Vec<_>>();
            let [relation] = locals.as_slice() else {
                // Includes reassignments, opaque statements, scope/control boundaries
                // and runtime work: never skip them to reuse a stale initializer.
                prefix_available = false;
                continue;
            };
            if relation.binding().owner() != product.core().data().owner {
                return Err("foreign-local-owner");
            }
            let spec = relation
                .declared_type_name()
                .map(parse_annotation)
                .transpose()
                .map_err(|_| "invalid-array-annotation")?
                .flatten();
            if spec.is_some() {
                let unavailable = if !prefix_available {
                    Some("caller-prefix-capability")
                } else {
                    array_capability(product, relation).err()
                };
                let available = unavailable.is_none();
                if result
                    .rows
                    .insert(entry.site().node().clone(), unavailable)
                    .is_some()
                {
                    return Err("duplicate-array-local");
                }
                if available {
                    aliases.insert(relation.binding());
                } else {
                    prefix_available = false;
                }
                continue;
            }
            let known = relation.initializer_site().is_some_and(|site| {
                primitive(source.literal(site))
                    || matches!(
                        product.core().data().variable_uses.get(site),
                        Some(ResolvedLexicalRefV1::Local(binding)) if aliases.contains(binding)
                    )
            });
            if !known {
                prefix_available = false;
            } else if let Some(site) = relation.initializer_site() {
                if matches!(product.core().data().variable_uses.get(site),
                    Some(ResolvedLexicalRefV1::Local(binding)) if aliases.contains(binding))
                {
                    aliases.insert(relation.binding());
                }
            }
        }
        Ok(result)
    }

    /// The first refusal of a Script with root typed-array locals: the first
    /// unavailable local in source order, else the root terminal that no
    /// Script-root `return` can issue. No typed-array local: Ok.
    pub(super) fn refuse_selected(&self) -> Result<(), String> {
        if let Some(reason) = self.rows.values().find_map(|reason| *reason) {
            return Err(format!(
                "[freeze:contract][script-array/source-lifecycle-unavailable] {reason}"
            ));
        }
        if self.rows.is_empty() {
            Ok(())
        } else {
            Err(freeze("root-terminal-unissued"))
        }
    }

    /// A Script local reaching lowering: an untyped local passes; a typed one
    /// has no root row (a selected Script was refused before lowering).
    pub(super) fn refuse_unselected_local(
        &self,
        relation: &ResolvedInitializerRelationV1,
    ) -> Result<(), String> {
        let spec = relation
            .declared_type_name()
            .map(parse_annotation)
            .transpose()?
            .flatten();
        let SourceBindingSiteV1::Local {
            statement,
            ordinal: 0,
        } = relation.declaration_site()
        else {
            return Err(freeze("local-site"));
        };
        match (spec, self.rows.get(statement.node())) {
            (None, None) => Ok(()),
            (None, Some(_)) => Err(freeze("annotation-drift")),
            (Some(_), None) => Err(freeze("missing-row")),
            (Some(_), Some(Some(reason))) => Err(format!(
                "[freeze:contract][script-array/source-lifecycle-unavailable] {reason}"
            )),
            (Some(_), Some(None)) => Err(freeze("root-terminal-unissued")),
        }
    }
}

fn primitive(literal: Option<&ResolvedLiteralSourceV1>) -> bool {
    matches!(
        literal,
        Some(
            ResolvedLiteralSourceV1::Integer(_)
                | ResolvedLiteralSourceV1::Bool(_)
                | ResolvedLiteralSourceV1::Float(_)
        )
    )
}

/// Whether a typed-array initializer is a literal of primitive elements in
/// source order; the first failed condition names the unavailable reason.
fn array_capability(
    product: &VerifiedResolvedScriptV1,
    relation: &ResolvedInitializerRelationV1,
) -> Result<(), &'static str> {
    let site = relation.initializer_site().ok_or("missing-initializer")?;
    let shape = product.body_shape();
    let element_count = shape
        .expressions()
        .iter()
        .find_map(|expression| match expression {
            BodyExpressionShapeV1::ArrayLiteral {
                site: candidate,
                element_count,
            } if candidate == site => Some(*element_count),
            _ => None,
        })
        .ok_or("nonliteral-initializer")?;
    let mut elements = shape
        .relations()
        .iter()
        .filter(|row| row.parent() == site.node())
        .collect::<Vec<_>>();
    if elements.len() != element_count as usize {
        return Err("element-cardinality");
    }
    elements.sort_by_key(|row| row.role());
    for (index, element) in elements.iter().enumerate() {
        if element.role() != &SourcePathSegmentV1::Element(index as u32) {
            return Err("element-order");
        }
        if !primitive(
            product
                .core()
                .data()
                .expression_source
                .literal(element.child()),
        ) {
            return Err("child-capability");
        }
    }
    Ok(())
}

fn freeze(reason: &str) -> String {
    format!("[freeze:contract][script-array/source-lifecycle-{reason}]")
}

#[cfg(test)]
#[path = "normal_script_array_source_lifecycle_tests.rs"]
mod tests;
