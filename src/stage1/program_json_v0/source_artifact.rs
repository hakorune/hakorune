use crate::ast::{ASTNode, LiteralValue};
use std::collections::BTreeSet;
use crate::mir::core_method_result_kind::{
    lookup_core_method_result_row_v2, CoreMethodEffectV1, CoreMethodResultKindV1,
};

#[derive(Debug, Default)]
pub(crate) struct StringBoxSourceCollector {
    anchors: Vec<u32>,
}

impl StringBoxSourceCollector {
    fn validate_method_contract(selector: &str, arity: usize) -> Result<(), String> {
        let row = lookup_core_method_result_row_v2("StringBox", selector, arity as u32)
            .ok_or_else(|| {
                format!(
                    "[stage1/stringbox-source-artifact/contract-missing] {} / {}",
                    selector, arity
                )
            })?;
        if row.result_kind != CoreMethodResultKindV1::I64Value
            || row.effect != CoreMethodEffectV1::PureRead
        {
            return Err(format!(
                "[stage1/stringbox-source-artifact/contract-invalid] {} / {}",
                selector, arity
            ));
        }
        Ok(())
    }

    pub(crate) fn observe_method_call(
        &mut self,
        object: &ASTNode,
        method: &str,
        arguments: &[ASTNode],
    ) -> Result<Option<u32>, String> {
        if !matches!(method, "length" | "size") || !arguments.is_empty() {
            return Ok(None);
        }

        match object {
            ASTNode::Literal {
                value: LiteralValue::String(_),
                ..
            } => {}
            ASTNode::New {
                class,
                arguments,
                field_initializers,
                type_arguments,
                ..
            } if class == "StringBox"
                && arguments.len() == 1
                && matches!(
                    arguments.first(),
                    Some(ASTNode::Literal {
                        value: LiteralValue::String(_),
                        ..
                    })
                )
                && field_initializers.is_empty()
                && type_arguments.is_empty() => {}
            _ => return Ok(None),
        };

        Self::validate_method_contract(method, arguments.len())?;
        let anchor = self.anchors.len() as u32;
        self.anchors.push(anchor);
        Ok(Some(anchor))
    }

    pub(crate) fn finish(self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for anchor in self.anchors {
            if !seen.insert(anchor) {
                return Err(format!(
                    "[stage1/stringbox-source-artifact/duplicate] source relation {}",
                    format_args!("Main.main/0#stringbox-anchor-{anchor}")
                ));
            }
        }
        Ok(())
    }
}
