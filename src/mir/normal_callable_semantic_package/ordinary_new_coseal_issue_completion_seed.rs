//! Plain Completion seed issuance inside the original co-seal source loan.
use super::super::super::physical_header::CallablePhysicalHeaderIssueV1;
use super::super::lexical_instance_call::BorrowedResultCohortV1;
use super::*;
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_control_flow::verify_function_completion_v1;
use crate::mir::resolved_control_flow::{
    FunctionCompletionVerificationErrorV1, VerifiedFunctionCompletionV1,
};
use crate::mir::resolved_semantics::home_new_prefix::issue_terminal_integer_literal_return_from_completion_v1;

pub(super) fn issue_plain_completion(
    input: ResolvedOwnerLoweringInputV1<'_>,
    declaration: VerifiedResolvedCallableSemanticDeclarationRefV1<'_>,
    selected: &VerifiedSelectedCallableBatchMapV1,
    seed_completion: bool,
    app_main_integer_result: bool,
    scalar_results: &BorrowedResultCohortV1,
    object_origins: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::result_class_claim::OrdinaryNewResultClassClaimsV1,
    seeds: &mut super::super::super::result_contract::VerifiedCallableResultContractBuilderV1,
    root_completion: &mut Option<
        Result<Rc<VerifiedFunctionCompletionV1>, FunctionCompletionVerificationErrorV1>,
    >,
    root_terminal_relation: &mut BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
    take_no_displaced_homes: impl FnOnce() -> Vec<crate::mir::resolved_control_flow::NoDisplacedHomeV1>,
) -> Result<(), OrdinaryNewCoSealIssueV1> {
    let batch_slot = declaration.batch_slot();
    if seed_completion || app_main_integer_result {
        let mut completion = verify_function_completion_v1(input).map_err(|issue| {
            OrdinaryNewCoSealIssueV1::CompletionSeed(CallablePhysicalHeaderIssueV1::Completion {
                _batch_slot: batch_slot,
                _issue: issue,
            })
        })?;
        let relation = if app_main_integer_result {
            issue_terminal_integer_literal_return_from_completion_v1(input, &completion)
                .map_err(OrdinaryNewCoSealIssueV1::RootTerminalSource)?
        } else {
            None
        };
        completion.attach_no_displaced_homes(take_no_displaced_homes());
        let completion = Rc::new(completion);
        if app_main_integer_result && !completion.returns_value() {
            *root_completion = Some(Ok(Rc::clone(&completion)));
        }
        if let Some(relation) = relation {
            *root_completion = Some(Ok(Rc::clone(&completion)));
            root_terminal_relation.insert(
                relation.return_site().clone(),
                TerminalRelationV1::IntegerLiteral(relation),
            );
        }
        if seed_completion {
            seeds
                .push_completion_with_scalar_results(
                    declaration,
                    selected,
                    Rc::clone(&completion),
                    BTreeMap::new(),
                    Some(scalar_results),
                    Some(object_origins),
                )
                .map_err(OrdinaryNewCoSealIssueV1::CompletionSeed)?;
        }
    }
    Ok(())
}
