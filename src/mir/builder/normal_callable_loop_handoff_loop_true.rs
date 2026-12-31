//! Literal-`true` LoopTrue binding contract.
//!
//! GenericLoop keeps its condition reads in the parent handoff. This sibling
//! records the LoopTrue body's reads and rebinds with the same receipt and
//! schedule types.

use super::*;

impl<'a> CallableLoopSourceProjectionV1<'a> {
    pub(in crate::mir::builder) fn project_loop_true_disposition(
        self,
        loop_site: SourceNodeSiteV1,
    ) -> Result<CallableLoopBindingProjectionDispositionV1, String> {
        let mut receipts = Vec::new();
        for (site, binding) in self.variables {
            let Some(relative) = relative_segments(&loop_site, site) else {
                continue;
            };
            let Some(first) = relative.first() else {
                continue;
            };
            let role = match first {
                SourcePathSegmentV1::LoopBodyRoot | SourcePathSegmentV1::LoopBody(_) => {
                    CallableLoopBindingRoleV1::BodyRead
                }
                _ => continue,
            };
            receipts.push(CallableLoopBindingReceiptV1::new(
                site.clone(),
                *binding,
                role,
            ));
        }
        for (site, binding) in self.assignments {
            let Some(relative) = relative_segments(&loop_site, site) else {
                continue;
            };
            let Some(first) = relative.first() else {
                continue;
            };
            if matches!(
                first,
                SourcePathSegmentV1::LoopBodyRoot | SourcePathSegmentV1::LoopBody(_)
            ) {
                receipts.push(CallableLoopBindingReceiptV1::new(
                    site.clone(),
                    *binding,
                    CallableLoopBindingRoleV1::BodyRebind,
                ));
            }
        }
        let local_declarations = self.local_declarations(&loop_site)?;
        Ok(CallableLoopBindingProjectionDispositionV1::Ready(
            VerifiedCallableSemanticLoopBindingScheduleV1::seal(
                self.owner,
                loop_site,
                receipts,
                local_declarations,
            )?,
        ))
    }
}
