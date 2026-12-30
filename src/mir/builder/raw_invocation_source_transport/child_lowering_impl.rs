use std::ops::ControlFlow;

use super::*;
use crate::mir::builder::recursive_child_lowering_port::{
    DeclaredInstanceReceiverIngressV1, ScriptDirectStaticClaimCompletionErrorV1,
};

impl RecursiveChildLoweringPortV1 for RawInvocationChildPortV1<'_, '_> {
    type BodyInput = Vec<ASTNode>;
    type StatementInput = ASTNode;
    type ExpressionInput = ASTNode;

    fn record_draft_point(&self, point: Option<(crate::mir::BasicBlockId, usize)>) -> Result<(), String> {
        use crate::mir::normal_callable_semantic_package::BranchPointRoleV1;
        if let (Some(claims), Some(owner), Some(site), Some(point)) = (
            &self.ordinary_new_claim_ledger, self.callable_owner_v1(), self.current_source_site_v1(), point,
        ) {
            claims.branch_emissions.record_point((site, owner), point, BranchPointRoleV1::ConditionEntry)?;
        }
        Ok(())
    }

    fn record_statement_boundary(&self, previous: Option<SourceNodeSiteV1>, next: Option<SourceNodeSiteV1>, point: (crate::mir::BasicBlockId, usize)) -> Result<(), String> {
        use crate::mir::normal_callable_semantic_package::BranchPointRoleV1;
        if let (Some(claims), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) {
            for (site, role) in [(previous, BranchPointRoleV1::StatementEnd), (next, BranchPointRoleV1::StatementEntry)] {
                if let Some(site) = site {
                    claims.branch_emissions.record_point((site, owner), point, role)?;
                }
            }
        }
        Ok(())
    }

    fn lower_checked_local_initializer_v1(&mut self, builder: &mut MirBuilder,
        source: &super::super::raw_structured_child_scope::PreparedRawChildSourceV1, statement: &ASTNode, ordinal: u32,
    ) -> Result<Option<super::super::ordinary_new_admission::selected::initializer_expression::PendingInitializerExpressionV1>, String> {
        self.emit_checked_local_initializer_v1(builder, source, statement, ordinal)
    }

    fn observe_borrowed_field_write_guard_binary_v1(&mut self, builder: &mut MirBuilder,
        children: (ValueId, ValueId), completed: &super::super::ops::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> { self.observe_completed_source_binary_v1(builder, children, completed) }
    fn prepare_borrowed_field_write_guard_observer_v1(&mut self)
        -> Result<Option<Box<dyn super::super::if_form::IfFormPhysicalObserverV1>>, String> {
        self.write_guard_observer_v1()
    }

    fn prepare_borrowed_field_write_v1(&mut self) -> Result<Option<crate::mir::normal_callable_semantic_package::FieldWriteSourceLoanV1>, String> {
        self.borrowed_field_write_source_v1()
    }
    fn read_borrowed_field_write_operand_v1(&mut self, builder: &mut MirBuilder, source: &crate::mir::normal_callable_semantic_package::FieldWriteSourceLoanV1,
        receiver: bool, input: ASTNode,
    ) -> Result<crate::mir::normal_callable_semantic_package::FieldWriteValueV1, String> { self.read_borrowed_field_write_source_v1(builder, source, receiver, input) }
    fn emit_borrowed_field_write_v1(&mut self, builder: &mut MirBuilder,
        source: crate::mir::normal_callable_semantic_package::FieldWriteSourceLoanV1, field: &str, reads: [crate::mir::normal_callable_semantic_package::FieldWriteValueV1; 2],
    ) -> Result<(), String> { self.emit_borrowed_field_write_source_v1(builder, source, field, reads) }

    fn prepare_borrowed_array_set_v1(&mut self, method: &str, arity: usize)
        -> Result<Option<crate::mir::normal_callable_semantic_package::BorrowedArraySetSourceLoanV1>, String> {
        self.borrowed_array_set_source_v1(method, arity)
    }
    fn complete_borrowed_array_set_v1(&mut self, builder: &mut MirBuilder,
        source: crate::mir::normal_callable_semantic_package::BorrowedArraySetSourceLoanV1,
        children: [ValueId; 3], write: crate::mir::builder::CompletedArrayElementWriteV1,
    ) -> Result<(), String> { self.complete_array_set_v1(builder, source, children, write) }

    fn prepare_field_array_read_v1(&mut self, method: &str, arity: usize) -> Result<Option<std::rc::Rc<crate::mir::normal_callable_semantic_package::FieldArrayReadRecipeV1>>, String> {
        let (Some(ledger), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) else { return Ok(None) };
        let Some(node) = self.current_source_site_v1() else { return Ok(None) };
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(owner, crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node));
        let recipe = ledger.field_array_read_recipe_v1(owner, &site)?;
        if recipe.as_ref().is_some_and(|recipe| hakorune_runtime::boxes::array::ArrayMethodId::from_name_and_arity(method, arity)
            != Some(if recipe.is_count() { hakorune_runtime::boxes::array::ArrayMethodId::Length } else { hakorune_runtime::boxes::array::ArrayMethodId::Get })) {
            return Err("[freeze:contract][named-array/read-call-shape]".into());
        }
        Ok(recipe)
    }
    fn complete_field_array_read_v1(&mut self, recipe: std::rc::Rc<crate::mir::normal_callable_semantic_package::FieldArrayReadRecipeV1>, read: crate::mir::ArrayReadSiteId, receiver: ValueId, operation: crate::mir::instruction::ArrayReadOperationV1, dst: ValueId) -> Result<(), String> {
        let node = self.current_source_site_v1().ok_or_else(|| "[freeze:contract][named-array/read-source-missing]".to_owned())?;
        if self.callable_owner_v1() != Some(recipe.owner()) || recipe.call_site() != &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node) { return Err("[freeze:contract][named-array/read-source-drift]".into()); }
        self.source_ledger.callable().ok_or_else(|| "[freeze:contract][named-array/read-state-missing]".to_owned())?.borrow_mut().record_field_array_read_v1(recipe, read, receiver, operation, dst)
    }

    fn emit_field_keys_count_v1(&mut self, builder: &mut MirBuilder, method: &str, arity: usize) -> Result<Option<ValueId>, String> {
        let (Some(ledger), Some(owner)) = (self.ordinary_new_claim_ledger.clone(), self.callable_owner_v1()) else { return Ok(None) };
        let Some(node) = self.current_source_site_v1() else { return Ok(None) };
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(owner, crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node));
        let Some(recipe) = ledger.field_keys_count_recipe_v1(owner, &site)? else { return Ok(None) };
        if hakorune_runtime::boxes::array::ArrayMethodId::from_name_and_arity(method, arity) != Some(hakorune_runtime::boxes::array::ArrayMethodId::Length) {
            return Err("[freeze:contract][named-array/read-call-shape]".into());
        }
        let state = self.source_ledger.callable().cloned().ok_or_else(|| "[freeze:contract][named-array/read-state-missing]".to_owned())?;
        let mut state = state.borrow_mut();
        super::super::ordinary_new_admission::selected::terminal_map_get::emit_keys_count(builder, &mut state, &ledger, &recipe).map(Some)
    }

    fn prepare_if_state_observer_v1(&mut self, _builder: &MirBuilder)
        -> Result<Option<Box<dyn super::super::if_form::IfFormPhysicalObserverV1>>, String> {
        self.if_state_observer_v1()
    }

    fn prepare_checked_bool_condition_v1(&mut self) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1>>, String> {
        self.source_bool_condition_frame_v1()
    }
    fn lower_checked_bool_condition_v1(&mut self, builder: &mut MirBuilder,
        frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1>, condition: ASTNode,
    ) -> Result<super::super::ordinary_new_admission::selected::bool_condition::LoweredBoolConditionV1, String> {
        self.lower_whole_bool_condition_v1(builder, frame, condition)
    }
    fn complete_ordinary_binary_expression_v1(
        &mut self, completed: &super::super::ops::CompletedOrdinaryBinaryV1,
        comparison: Option<crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1>,
    ) -> Result<(), String> {
        if let Some(loan) = comparison {
            let ledger = self
                .ordinary_new_claim_ledger
                .as_ref()
                .ok_or_else(|| "[freeze:contract][borrowed-compare/ledger-missing]".to_owned())?;
            if self.callable_owner_v1() != Some(loan.owner()) {
                return Err("[freeze:contract][borrowed-compare/owner-drift]".into());
            }
            let node = self
                .current_source_site_v1()
                .ok_or_else(|| "[freeze:contract][borrowed-compare/source-site-missing]".to_owned())?;
            if loan.site().site() != &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node)
            {
                return Err("[freeze:contract][borrowed-compare/source-site-drift]".into());
            }
            ledger.observe_comparison_append_v1(loan, completed)?;
        }
        self.observe_bool_binary_v1(completed)?;
        self.observe_null_comparison_v1(completed);
        self.observe_field_write_binary_v1(completed)
    }
    fn prepare_short_circuit_slots_v1(
        &self, builder: &MirBuilder,
    ) -> Result<Option<super::super::ops::ShortCircuitSourceSlotsV1>, String> {
        let Some(state) = self.source_ledger.callable() else { return Ok(None); };
        let visibility = self.lexical_branch_declarations_v1()?;
        let slots = state.borrow().visible_branch_slots_v1(
            &builder.function_state.variable_ctx.variable_map, visibility.as_deref(),
        )?;
        Ok(Some(super::super::ops::ShortCircuitSourceSlotsV1 { state: std::rc::Rc::clone(state), slots }))
    }

    fn complete_short_circuit_expression_v1(&mut self, completed: &super::super::ops::CompletedLogicalShortCircuitV1) -> Result<(), String> {
        if let (Some(claims), Some(owner), Some(site)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1(), self.current_source_site_v1())
        {
            let (block, arms) = completed.lhs_split;
            claims.branch_emissions.record_split((site, owner), (block, arms, Some(completed.merge()), Some(completed.rhs_entry())))?;
        }
        self.observe_bool_logical_v1(completed)
    }

    fn prepare_checked_print_expression_v1(&mut self) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1>>, String> {
        let (Some(ledger), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) else { return Ok(None) };
        let node = self.current_source_site_v1().ok_or_else(|| "[freeze:contract][print-expression/statement-site-missing]".to_owned())?;
        let statement = crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node);
        ledger.print_expression_frame_v1(owner, &statement)
    }
    fn lower_checked_print_value_v1(&mut self, builder: &mut MirBuilder,
        frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1>,
    ) -> Result<ValueId, String> {
        self.emit_checked_print_value_v1(builder, frame)
    }

    fn borrowed_integer_comparison_source(
        &self,
    ) -> Result<Option<crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1>, String> {
        self.borrowed_integer_comparison_at_site()
    }

    fn emit_borrowed_integer_comparison(
        &mut self,
        builder: &mut MirBuilder,
        source: crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1,
        children: (ValueId, ValueId),
    ) -> Result<std::sync::Arc<super::super::ops::CompletedOrdinaryComparisonV1>, String> {
        self.lower_borrowed_integer_comparison(builder, source, children)
    }

    fn comparison_source_v1(
        &mut self, operator: &crate::ast::BinaryOperator,
    ) -> Result<super::super::ops::ComparisonSourceV1, String> {
        let plan = self.source_comparison_plan_v1()?;
        let (Some(ledger), Some(owner)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1())
        else {
            return Ok(super::super::ops::ComparisonSourceV1 { plan, borrowed: None });
        };
        let Some(node) = self.current_source_site_v1() else {
            return if ledger.has_borrowed_compare_source_v1(owner) {
                Err("[freeze:contract][borrowed-compare/source-site-missing]".to_owned())
            } else {
                Ok(super::super::ops::ComparisonSourceV1 { plan, borrowed: None })
            };
        };
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            owner,
            crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node),
        );
        let operator =
            match super::super::ops::converters::convert_binary_operator(operator.clone())? {
                super::super::ops::converters::BinaryOpType::Comparison(operator) => Some(operator),
                super::super::ops::converters::BinaryOpType::Arithmetic(_) => None,
            };
        let borrowed = ledger.comparison_operands_at_site_v1(owner, &site, operator)?;
        Ok(super::super::ops::ComparisonSourceV1 { plan, borrowed })
    }

    fn prepare_ordinary_scalar_source_v1(
        &mut self, operator: &crate::ast::BinaryOperator,
    ) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1>>, String> {
        let (Some(ledger), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) else { return Ok(None); };
        if !ledger.has_scalar_operation_source_v1(owner)? { return Ok(None); }
        let node = self.current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][scalar-original/source-site-missing]".to_owned())?;
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(owner,
            crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node));
        let operator = match super::super::ops::converters::convert_binary_operator(operator.clone())? {
            super::super::ops::converters::BinaryOpType::Arithmetic(op) => Some(op),
            _ => None,
        };
        ledger.prepare_scalar_operation_source_v1(owner, &site, operator)
    }

    fn proven_divisor_at_current_site_v1(&mut self) -> Result<Option<i64>, String> {
        let (Some(input), Some(node)) = (self.source_input, self.current_source_site_v1()) else {
            return Ok(None);
        };
        Ok(crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1::proven_positive_divisor_at_v1(
            input.core(),
            &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node),
        ))
    }

    fn complete_ordinary_scalar_source_v1(
        &mut self, source: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1>, children: (ValueId, ValueId),
        relations: [std::rc::Rc<crate::mir::builder::ssa::local::LocalSsaPhysicalRelationV1>; 2],
        completed: &super::super::ops::CompletedOrdinaryBinaryV1,
        index: &crate::mir::builder::ssa::local::LocalSsaPhysicalIndexV1,
        function: &crate::mir::MirFunction,
    ) -> Result<std::rc::Rc<crate::mir::normal_callable_semantic_package::OriginalScalarAppendV1>, String> {
        let ledger = self.ordinary_new_claim_ledger.as_ref()
            .ok_or_else(|| "[freeze:contract][scalar-original/ledger-missing]".to_owned())?;
        let node = self.current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][scalar-original/source-site-missing]".to_owned())?;
        if self.callable_owner_v1() != Some(source.owner())
            || source.binary().site() != &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node) {
            return Err("[freeze:contract][scalar-original/source-site-drift]".into());
        }
        ledger.record_scalar_operation_append_v1(source, children, relations, completed, index, function)
    }

    fn prepare_borrowed_compare_operands_v1(
        &mut self,
        builder: &mut MirBuilder,
        source: &crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
        children: (ValueId, ValueId),
    ) -> Result<crate::mir::normal_callable_semantic_package::BorrowedCompareCarriers, String> {
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| "[freeze:contract][borrowed-compare/carrier-ledger]".to_owned())?;
        if self.callable_owner_v1() != Some(source.owner()) {
            return Err("[freeze:contract][borrowed-compare/carrier-owner]".into());
        }
        let loans = ledger.borrow_compare_carrier_operands_v1(source)?;
        super::super::ssa::local::checked_compare::comparison_carriers(
            builder, source, children, loans,
        )
    }

    fn prepare_borrowed_mul_source_v1(
        &mut self,
        operator: &crate::ast::BinaryOperator,
    ) -> Result<Option<crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1>, String>
    {
        let (Some(ledger), Some(owner)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1())
        else {
            return Ok(None);
        };
        if !ledger.has_borrowed_mul_source_v1(owner) {
            return Ok(None);
        }
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][borrowed-mul/source-site-missing]".to_owned())?;
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            owner,
            crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node),
        );
        let operator =
            match super::super::ops::converters::convert_binary_operator(operator.clone())? {
                super::super::ops::converters::BinaryOpType::Arithmetic(operator) => Some(operator),
                super::super::ops::converters::BinaryOpType::Comparison(_) => None,
            };
        ledger.prepare_borrowed_mul_source_v1(owner, &site, operator)
    }

    fn complete_borrowed_mul_source_v1(
        &mut self,
        loan: crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1,
        children: (ValueId, ValueId),
        completed: &super::super::ops::CompletedOrdinaryBinaryV1,
    ) -> Result<
        std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedMulMaterializationV1>,
        String,
    > {
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| "[freeze:contract][borrowed-mul/ledger-missing]".to_owned())?;
        if self.callable_owner_v1() != Some(loan.owner()) {
            return Err("[freeze:contract][borrowed-mul/owner-drift]".into());
        }
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][borrowed-mul/source-site-missing]".to_owned())?;
        if loan.site().site() != &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node)
        {
            return Err("[freeze:contract][borrowed-mul/source-site-drift]".into());
        }
        ledger.record_borrowed_mul_v1(loan, children, completed)
    }

    fn prepare_terminal_null_literal_v1(
        &mut self,
    ) -> Result<
        Option<crate::mir::normal_callable_semantic_package::TerminalNullReturnSourceLoanV1>,
        String,
    > {
        let (Some(ledger), Some(owner)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1())
        else {
            return Ok(None);
        };
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][terminal-null/source-site-missing]".to_owned())?;
        ledger.prepare_terminal_null_literal_v1(
            crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                owner,
                crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node),
            ),
        )
    }
    fn complete_terminal_null_literal_v1(
        &mut self,
        loan: crate::mir::normal_callable_semantic_package::TerminalNullReturnSourceLoanV1,
        completed: &crate::mir::builder::emission::constant::CompletedConstV1,
    ) -> Result<(), String> {
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| "[freeze:contract][terminal-null/ledger-missing]".to_owned())?;
        let owner = self
            .callable_owner_v1()
            .ok_or_else(|| "[freeze:contract][terminal-null/owner-missing]".to_owned())?;
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][terminal-null/source-site-missing]".to_owned())?;
        ledger.complete_terminal_null_literal_v1(
            loan,
            crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                owner,
                crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node),
            ),
            completed,
        )
    }

    fn prepare_compare_integer_literal_v1(
        &mut self,
        value: i64,
    ) -> Result<
        Option<crate::mir::normal_callable_semantic_package::BorrowedCompareIntegerLiteralLoanV1>,
        String,
    > {
        let (Some(ledger), Some(owner)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1())
        else {
            return Ok(None);
        };
        if !ledger.has_borrowed_compare_integer_literal_source_v1(owner) {
            return Ok(None);
        }
        let site = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][borrowed-literal/source-site-missing]".to_owned())?;
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            owner,
            crate::mir::resolved_semantics::SourceExprSiteV1::from_node(site),
        );
        ledger.prepare_borrowed_compare_integer_literal_v1(owner, &site, value)
    }

    fn complete_compare_integer_literal_v1(
        &mut self,
        loan: crate::mir::normal_callable_semantic_package::BorrowedCompareIntegerLiteralLoanV1,
        completed: &crate::mir::builder::emission::constant::CompletedConstV1,
    ) -> Result<std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedCompareIntegerLiteralMaterializationV1>, String>{
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| "[freeze:contract][borrowed-literal/ledger-missing]".to_owned())?;
        if self.callable_owner_v1() != Some(loan.owner()) {
            return Err("[freeze:contract][borrowed-literal/owner-drift]".into());
        }
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][borrowed-literal/source-site-missing]".to_owned())?;
        if loan.site().site() != &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(node)
        {
            return Err("[freeze:contract][borrowed-literal/source-site-drift]".into());
        }
        ledger.record_borrowed_compare_integer_literal_v1(loan, completed)
    }

    fn take_construction_store_v1(&mut self) -> Result<Option<crate::mir::builder::normal_callable_semantic_lowering_state::construction::TakenConstructionStore>, String>{
        let Some(ledger) = self.source_ledger.callable() else {
            return Ok(None);
        };
        let site = self
            .current_source_site_v1()
            .ok_or("[freeze:contract][construction-store/no-site]")?;
        ledger.borrow_mut().take_construction_store(&site)
    }

    fn emit_construction_store_v1(
        &mut self,
        builder: &mut MirBuilder,
        store: crate::mir::builder::normal_callable_semantic_lowering_state::construction::TakenConstructionStore,
        provider_value: Option<ValueId>,
    ) -> Result<ValueId, String> {
        let ledger = self
            .source_ledger.callable()
            .ok_or("[freeze:contract][construction-store/no-ledger]")?;
        if let crate::mir::normal_callable_semantic_package::ConstructionStoreRhsV1::ProviderConstruction {
            caller,
            arguments,
            ..
        } = store.rhs()
        {
            let has_call_argument = arguments.iter().any(|argument| {
                matches!(
                    argument.kind(),
                    crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1::QualifiedStaticCall { .. }
                )
            });
            if has_call_argument {
                let declarations = builder
                    .comp_ctx
                    .callable_declaration_catalog()
                    .map_err(|_| {
                        "[freeze:contract][construction-store/declarations-missing]"
                            .to_owned()
                    })?;
                for argument in arguments.iter() {
                    let crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1::QualifiedStaticCall {
                        target,
                        ..
                    } = argument.kind()
                    else {
                        continue;
                    };
                    // The sole consumption boundary for the sealed
                    // `(caller, site)` publication row: exactly one
                    // `Selected` handoff may ride into the ledger, and
                    // its target must equal the claim's sealed target.
                    let take = self
                        .module_port
                        .take_static_result_publication_handoff(
                            declarations,
                            caller,
                            argument.site(),
                        )
                        .map_err(|error| {
                            format!(
                                "[freeze:contract][construction-store/publication-take/{error:?}]"
                            )
                        })?;
                    let crate::mir::callable_result_representation::StaticCallResultPublicationTakeV1::Selected(
                        handoff,
                    ) = take
                    else {
                        return Err(
                            "[freeze:contract][construction-store/publication-not-selected]"
                                .to_owned(),
                        );
                    };
                    if handoff.target() != target || handoff.site() != argument.site() {
                        return Err(
                            "[freeze:contract][construction-store/publication-relation-drift]"
                                .to_owned(),
                        );
                    }
                    ledger
                        .borrow_mut()
                        .install_source_static_result_publication(
                            argument.site(),
                            handoff,
                        )?;
                }
            }
        }
        ledger
            .borrow_mut()
            .emit_construction_store(builder, store, provider_value)
    }

    fn complete_construction_stores_v1(&mut self, builder: &MirBuilder) -> Result<(), String> {
        let has_selected_scalar = builder.local_ssa_physical_correspondence_v1()
            .scalar_originals().next().is_some();
        if has_selected_scalar && self.ordinary_new_claim_ledger.is_none() {
            return Err("[freeze:contract][scalar-original/ledger-missing]".into());
        }
        let Some(ledger) = self.source_ledger.callable() else {
            if has_selected_scalar {
                return Err("[freeze:contract][scalar-original/entry-missing]".into());
            }
            if !builder.function_state.checked_mul_reuse.is_empty() {
                return Err("[freeze:contract][borrowed-mul/entry-missing]".into());
            }
            return Ok(());
        };
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or("[freeze:contract][construction-store/no-function]")?;
        builder
            .function_state
            .checked_compare_reuse
            .require_same_entry(ledger)?;
        builder
            .function_state
            .checked_compare_reuse
            .verify(builder)?;
        builder.function_state.checked_mul_reuse.verify(builder)?;
        let mut state = ledger.borrow_mut();
        state.complete_construction_stores(function)?;
        if let Some(news) = &self.ordinary_new_claim_ledger {
            news.verify_borrowed_mul_reuse_v1(
                state.owner(),
                builder.function_state.checked_mul_reuse.records(),
            )?;
            news.record_borrowed_mul_consumers_v1(
                state.owner(),
                builder.function_state.checked_mul_reuse.observations(),
            )?;
            news.record_borrowed_compare_carrier_consumers_v1(
                state.owner(),
                function,
                news.compare_carrier_observations(state.owner(), builder.local_ssa_physical_correspondence_v1(), function)?.into_iter(),
            )?;
            news.record_borrowed_compare_literal_consumers_v1(
                state.owner(),
                function,
                builder
                    .function_state
                    .checked_compare_reuse
                    .literal_observations(builder.local_ssa_physical_correspondence_v1()),
            )?;
            news.record_borrowed_compare_consumers_v1(
                state.owner(),
                function,
                builder.function_state.checked_compare_reuse.observations(builder.local_ssa_physical_correspondence_v1(), function),
            )?;
            news.record_scalar_operation_consumers_v1(state.owner(), function,
                builder.local_ssa_physical_correspondence_v1())?;
            news.complete_new_emissions(state.owner(), function)?;
        }
        Ok(())
    }

    fn script_direct_static_claim_ingress_v1(
        &mut self,
        _box_name: &str,
        _method: &str,
        _argument_count: usize,
    ) -> Result<ScriptDirectStaticClaimIngressV1, String> {
        self.script_direct_static_claim_ingress_inner_v1(_box_name, _method, _argument_count)
    }

    fn take_script_direct_static_claim_v1(
        &mut self,
        box_name: &str,
        method: &str,
        _receiver: &ASTNode,
        arguments: &[ASTNode],
    ) -> Result<ScriptDirectStaticClaimTakeV1, String> {
        self.take_script_direct_static_claim_inner_v1(box_name, method, _receiver, arguments)
    }

    fn complete_script_direct_static_claim_v1(
        &mut self,
        claimed: ScriptDirectStaticClaimedRowV1,
    ) -> Result<(), ScriptDirectStaticClaimCompletionErrorV1> {
        self.complete_script_direct_static_claim_inner_v1(claimed)
    }

    fn take_declared_instance_receiver_value_v1(
        &mut self,
        builder: &MirBuilder,
    ) -> Result<DeclaredInstanceReceiverIngressV1, String> {
        self.take_declared_instance_receiver_value_inner_v1(builder)
    }

    fn lower_me_expression_v1(&mut self, builder: &mut MirBuilder) -> Result<ValueId, String> {
        if self.source_ledger.callable().is_some() {
            return self.read_callable_variable_v1();
        }
        crate::mir::builder::stmts::variable_stmt::build_me_expression(builder)
    }

    fn lower_body(
        &mut self, builder: &mut MirBuilder, input: Self::BodyInput,
    ) -> Result<Option<ValueId>, String> {
        self.lower_body_with_result_v1(
            builder, input, None, crate::mir::builder::stmts::block_driver::legacy_block_value_v1,
        )
    }

    fn lower_body_for_effects_v1(
        &mut self, builder: &mut MirBuilder, input: Self::BodyInput,
    ) -> Result<(), String> {
        self.lower_body_with_result_v1(builder, input, None, |_, _| Ok(()))
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::StatementInput,
    ) -> Result<Option<ValueId>, String> {
        if self.active_source.is_none() {
            return Err(
                "[freeze:contract][raw-invocation/missing-statement-source-receipt]".to_owned(),
            );
        }
        if let Some(emitted) = self.emit_ledger_statement_v1(builder)? {
            return Ok(Some(emitted));
        }
        match self.lower_source_node_v1(builder, input, SourceNodePosition::Statement)? {
            ControlFlow::Break(value) => Ok(Some(value)),
            ControlFlow::Continue(input) => {
                if matches!(input, ASTNode::Program { .. }) {
                    let outcome = crate::mir::builder::raw_expression_dispatch::statement_surface::
                        lower_program_body_with_port_v1(builder, self, input)?;
                    // A closed block has no value for the following statement.
                    // The body driver sees the same terminated cursor.
                    return Ok(match outcome {
                        ControlFlow::Continue(value) | ControlFlow::Break(value) => value,
                    });
                }
                let input = match crate::mir::builder::raw_expression_dispatch::statement_surface::
                    lower_loop_surface_v1(builder, self, input)? {
                    ControlFlow::Break(result) => return Ok(result),
                    ControlFlow::Continue(input) => input,
                };
                if matches!(input, ASTNode::Break { .. } | ASTNode::Continue { .. }) {
                    use crate::mir::resolved_semantics::{SourceStmtSiteV1, source_value_flow::SourceValueEdgeV1 as Edge};
                    let edges = self.recursive_source_loop_edges.clone()
                        .ok_or("[freeze:contract][source-loop/driver/source-edge-port]")?;
                    let site = self.current_source_site_v1().ok_or("[freeze:contract][source-loop/driver/edge-source]")?;
                    let site = SourceStmtSiteV1::from_node(site);
                    let edge = if matches!(input, ASTNode::Break { .. }) { Edge::Break(site) } else { Edge::Continue(site) };
                    edges.borrow_mut().emit_edge(builder, self, edge)?;
                    return Ok(None);
                }
                crate::mir::builder::stmts::block_stmt::build_statement_with_port_v1(builder, self, input)
            }
        }
    }

    fn lower_expression(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::ExpressionInput,
    ) -> Result<ValueId, String> {
        self.lower_with_field_write_rhs_v1(builder, input)
    }

    fn try_lower_map_read_method_call_v1(
        &mut self,
        builder: &mut MirBuilder,
        receiver: &ASTNode,
        method: &str,
        arguments: &[ASTNode],
        receiver_source: PreparedRawChildSourceV1,
    ) -> Result<Option<ValueId>, String> {
        RawInvocationChildPortV1::try_lower_map_read_method_call_v1(
            self,
            builder,
            receiver,
            method,
            arguments,
            receiver_source,
        )
    }

    fn prepare_expression_child_source_v1(
        &self,
        parent: &ASTNode,
        role: ExprChildRoleV1,
    ) -> Result<PreparedRawChildSourceV1, String> {
        let context = self
            .current_source_context_v1()
            .ok_or_else(|| {
                "[freeze:contract][raw-invocation/missing-parent-expression-receipt]".to_owned()
            })?
            .child_expression(parent, role)?;
        Ok(PreparedRawChildSourceV1::Exact(context))
    }

    fn prepare_body_child_source_v1(
        &self,
        parent: &ASTNode,
        role: BodyChildRoleV1,
    ) -> Result<PreparedRawChildSourceV1, String> {
        let context = self
            .current_source_context_v1()
            .ok_or_else(|| {
                "[freeze:contract][raw-invocation/missing-parent-body-receipt]".to_owned()
            })?
            .child_body(parent, role)?;
        Ok(PreparedRawChildSourceV1::Exact(context))
    }

    fn prepare_body_statement_source_v1(
        &self,
        statement: &ASTNode,
        index: usize,
    ) -> Result<PreparedRawChildSourceV1, String> {
        let context = self
            .current_source_context_v1()
            .ok_or_else(|| {
                "[freeze:contract][raw-invocation/missing-parent-statement-receipt]".to_owned()
            })?
            .child_statement(statement, index)?;
        Ok(PreparedRawChildSourceV1::Exact(context))
    }

    fn with_prepared_child_source_v1<R>(
        &mut self,
        source: PreparedRawChildSourceV1,
        execute: impl FnOnce(&mut Self) -> R,
    ) -> R {
        match source {
            PreparedRawChildSourceV1::Preserve => execute(self),
            PreparedRawChildSourceV1::Exact(source) => {
                let parent = self.active_source.replace(source);
                let result = execute(self);
                self.active_source = parent;
                result
            }
        }
    }

    fn with_call_argument_source_v1<R>(
        &mut self,
        index: usize,
        execute: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let source = self
            .active_source
            .as_ref()
            .map(|source| source.child_call_argument(index));
        let parent = source.and_then(|source| self.active_source.replace(source));
        let result = execute(self);
        self.active_source = parent;
        result
    }
}

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lower_expression_unobserved_v1(&mut self, builder: &mut MirBuilder, input: ASTNode)
        -> Result<ValueId, String> {
        if self.active_source.is_none() {
            return Err(
                "[freeze:contract][raw-invocation/missing-expression-source-receipt]".to_owned(),
            );
        }
        match self.lower_source_node_v1(builder, input, SourceNodePosition::Expression)? {
            ControlFlow::Break(value) => Ok(value),
            ControlFlow::Continue(input) => {
                lower_raw_expression_with_recursion_guard_v1(builder, self, input)
            }
        }
    }
}
