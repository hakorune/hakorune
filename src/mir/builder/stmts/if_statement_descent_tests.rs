use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::builder::vars::lexical_scope::LexicalScopeGuard;
use crate::mir::function::{FastMemRegionMetadata, FastMemRegionOrigin};
use crate::mir::instruction::{FastMemRegionId, MemOpKind};
use crate::mir::{BasicBlockId, MirBuilder, MirInstruction, ValueId};

use super::super::recursive_child_lowering::RecursiveChildLoweringPortV1;
use super::if_statement_descent::{
    drive_if_statement_v1, IfStatementDescentPortV1, IfStatementSyntaxViewV1,
    RawLegacyIfStatementInputV1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BranchKindV1 {
    Then,
    Else,
}

struct BranchBodyInputV1 {
    kind: BranchKindV1,
    statements: Vec<ASTNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailAtV1 {
    ConditionLower,
    ThenInput,
    ElseInput,
    ThenLower,
    ElseLower,
}

struct RecordingIfPortV1 {
    events: RefCell<Vec<&'static str>>,
    fail_at: Option<FailAtV1>,
    condition_value: Option<ValueId>,
}

impl RecordingIfPortV1 {
    fn new(fail_at: Option<FailAtV1>) -> Self {
        Self {
            events: RefCell::new(Vec::new()),
            fail_at,
            condition_value: None,
        }
    }

    fn with_condition_value(mut self, value: ValueId) -> Self {
        self.condition_value = Some(value);
        self
    }

    fn record(&self, event: &'static str) {
        self.events.borrow_mut().push(event);
    }

    fn events(&self) -> Vec<&'static str> {
        self.events.borrow().clone()
    }

    fn fail_if(&self, stage: FailAtV1) -> Result<(), String> {
        if self.fail_at == Some(stage) {
            Err(format!("[if-statement-descent-test/{stage:?}]"))
        } else {
            Ok(())
        }
    }
}

impl RecursiveChildLoweringPortV1 for RecordingIfPortV1 {
    type BodyInput = BranchBodyInputV1;
    type StatementInput = ASTNode;
    type ExpressionInput = ASTNode;

    fn lower_body(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::BodyInput,
    ) -> Result<Option<ValueId>, String> {
        match input.kind {
            BranchKindV1::Then => {
                self.record("then-lower");
                self.fail_if(FailAtV1::ThenLower)?;
            }
            BranchKindV1::Else => {
                self.record("else-lower");
                self.fail_if(FailAtV1::ElseLower)?;
            }
        }
        with_raw_script_port(|raw_port| raw_port.lower_body(builder, input.statements))
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::StatementInput,
    ) -> Result<Option<ValueId>, String> {
        with_raw_script_port(|raw_port| raw_port.lower_statement(builder, input))
    }

    fn lower_expression(
        &mut self,
        builder: &mut MirBuilder,
        input: Self::ExpressionInput,
    ) -> Result<ValueId, String> {
        self.record("condition-lower");
        self.fail_if(FailAtV1::ConditionLower)?;
        match self.condition_value {
            Some(value) => Ok(value),
            None => with_raw_script_port(|raw_port| raw_port.lower_expression(builder, input)),
        }
    }
}

impl IfStatementDescentPortV1 for RecordingIfPortV1 {
    type IfInput = RawLegacyIfStatementInputV1;

    fn if_syntax<'input>(
        &self,
        input: &'input Self::IfInput,
    ) -> Result<IfStatementSyntaxViewV1<'input>, String> {
        self.record("syntax");
        let raw = super::if_statement_descent::raw_syntax_for_tests(input);
        Ok(raw)
    }

    fn if_condition_expression_input(
        &self,
        input: &Self::IfInput,
    ) -> Result<Self::ExpressionInput, String> {
        self.record("condition-input");
        Ok(super::if_statement_descent::raw_condition_for_tests(input))
    }

    fn if_then_body_input(&self, input: &Self::IfInput) -> Result<Self::BodyInput, String> {
        self.record("then-input");
        self.fail_if(FailAtV1::ThenInput)?;
        Ok(BranchBodyInputV1 {
            kind: BranchKindV1::Then,
            statements: super::if_statement_descent::raw_then_body_for_tests(input),
        })
    }

    fn if_else_body_input(&self, input: &Self::IfInput) -> Result<Self::BodyInput, String> {
        self.record("else-input");
        self.fail_if(FailAtV1::ElseInput)?;
        Ok(BranchBodyInputV1 {
            kind: BranchKindV1::Else,
            statements: super::if_statement_descent::raw_else_body_for_tests(input)
                .ok_or_else(|| "[if-statement-descent-test/else-missing]".to_string())?,
        })
    }
}

use crate::mir::test_support::ast::boolean as bool_lit;

use crate::mir::test_support::ast::integer as int_lit;

fn return_int(value: i64) -> ASTNode {
    ASTNode::Return {
        value: Some(Box::new(int_lit(value))),
        span: Span::unknown(),
    }
}

fn assignment(name: &str, value: i64) -> ASTNode {
    ASTNode::Assignment {
        target: Box::new(ASTNode::Variable {
            name: name.to_string(),
            span: Span::unknown(),
        }),
        value: Box::new(int_lit(value)),
        span: Span::unknown(),
    }
}

fn local(name: &str, value: i64) -> ASTNode {
    ASTNode::Local {
        variables: vec![name.to_string()],
        initial_values: vec![Some(Box::new(int_lit(value)))],
        declared_type_names: vec![None],
        span: Span::unknown(),
    }
}

fn if_input(
    then_body: Vec<ASTNode>,
    else_body: Option<Vec<ASTNode>>,
) -> RawLegacyIfStatementInputV1 {
    RawLegacyIfStatementInputV1::new(bool_lit(true), then_body, else_body)
}

fn builder(name: &str) -> MirBuilder {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn terminators(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("If driver function")
        .blocks
        .values()
        .filter_map(|block| block.terminator.clone())
        .collect()
}

fn cfg_snapshot(builder: &MirBuilder) -> Vec<String> {
    let mut rows: Vec<_> = builder
        .function_state
        .current_function
        .as_ref()
        .expect("If driver function")
        .blocks
        .iter()
        .map(|(id, block)| {
            format!(
                "{id:?}|{:?}|{:?}|{:?}",
                block.instructions, block.terminator, block.predecessors
            )
        })
        .collect();
    rows.sort();
    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IfCfgShapeSnapshotV1 {
    current_block: Option<BasicBlockId>,
    blocks: Vec<(BasicBlockId, String, BTreeSet<BasicBlockId>)>,
}

fn cfg_shape_snapshot(builder: &MirBuilder) -> IfCfgShapeSnapshotV1 {
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .expect("If driver function");
    IfCfgShapeSnapshotV1 {
        current_block: builder.function_state.current_block,
        blocks: {
            let mut blocks: Vec<_> = function
                .blocks
                .iter()
                .map(|(id, block)| {
                    (
                        *id,
                        format!("{:?}", block.terminator),
                        block.predecessors.clone(),
                    )
                })
                .collect();
            blocks.sort_by_key(|(id, _, _)| *id);
            blocks
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IfPartialStateSnapshotV1 {
    cfg: Vec<String>,
    current_block: Option<BasicBlockId>,
    variables: BTreeMap<String, ValueId>,
    lexical_scope_depth: usize,
    if_merge_stack: Vec<BasicBlockId>,
    debug_scope_stack: Vec<String>,
}

fn partial_state_snapshot(builder: &MirBuilder) -> IfPartialStateSnapshotV1 {
    IfPartialStateSnapshotV1 {
        cfg: cfg_snapshot(builder),
        current_block: builder.function_state.current_block,
        variables: builder.function_state.variable_ctx.variable_map.clone(),
        lexical_scope_depth: builder.function_state.scope.lexical_scope_stack.len(),
        if_merge_stack: builder.function_state.scope.if_merge_stack.clone(),
        debug_scope_stack: builder.scope_ctx.debug_scope_stack.clone(),
    }
}

fn assert_simple_if_termination_shape(
    builder: &MirBuilder,
    then_returns: bool,
    else_returns: bool,
) -> (BasicBlockId, BasicBlockId, Option<BasicBlockId>) {
    let function = builder.function_state.current_function.as_ref().unwrap();
    let (then_bb, else_bb) = function
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref() {
            Some(MirInstruction::Branch {
                then_bb, else_bb, ..
            }) => Some((*then_bb, *else_bb)),
            _ => None,
        })
        .expect("one If header Branch");
    let merge_bb = builder.function_state.current_block;
    assert_eq!(merge_bb.is_some(), !(then_returns && else_returns));

    for (label, block_id, returns) in [
        ("then", then_bb, then_returns),
        ("else", else_bb, else_returns),
    ] {
        let block = function.blocks.get(&block_id).expect("If branch block");
        if returns {
            assert!(
                matches!(block.terminator, Some(MirInstruction::Return { .. })),
                "{label}: {:?}",
                block.terminator
            );
        } else {
            assert!(
                matches!(block.terminator, Some(MirInstruction::Jump { target, .. }) if Some(target) == merge_bb),
                "{label}: {:?}",
                block.terminator
            );
        }
    }

    // Cached CFG predecessors describe every live merge edge, including
    // a one-sided join that does not need a result/variable Phi.
    let expected_predecessors = [(then_bb, then_returns), (else_bb, else_returns)]
        .into_iter().filter_map(|(block, returns)| (!returns).then_some(block)).collect();
    if let Some(merge_bb) = merge_bb {
        assert_eq!(function.blocks[&merge_bb].predecessors, expected_predecessors);
    }
    (then_bb, else_bb, merge_bb)
}

#[test]
fn if_driver_demands_condition_then_and_else_in_exact_order() {
    let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
    let mut port = RecordingIfPortV1::new(None);
    let mut builder = builder("if_driver_order/0");
    let _scope = LexicalScopeGuard::new(&mut builder);

    drive_if_statement_v1(&mut builder, &mut port, &input).unwrap();

    assert_eq!(
        port.events(),
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
            "else-input",
            "else-lower",
        ]
    );
    assert!(terminators(&builder)
        .iter()
        .any(|term| matches!(term, MirInstruction::Branch { .. })));
    assert_eq!(builder.recursion_depth, 0);
    // The armed observation uses the same IfForm writer, with pending identity
    // visible before branch bodies and the actual Branch only after emission.
    use crate::mir::builder::if_form::{IfConditionMaterializationV1, IfFormPhysicalObserverV1};
    struct Observer {
        pending: Option<std::rc::Rc<IfConditionMaterializationV1>>,
        phase: std::rc::Rc<std::cell::Cell<u8>>,
    }
    impl IfFormPhysicalObserverV1 for Observer {
        fn before_branches(&mut self, function: &crate::mir::MirFunction,
            pending: std::rc::Rc<IfConditionMaterializationV1>) -> Result<(), String> {
            assert!(self.pending.is_none());
            assert!(function.blocks[&pending.block()].terminator.is_none());
            pending.relation().verify(function)?;
            assert_eq!(pending.relation().values(), pending.values());
            assert_ne!(pending.arms().0, pending.arms().1);
            assert_ne!(pending.merge(), pending.block());
            assert!(pending.bindings().iter().all(|(id, row)|
                function.blocks[id].instructions.contains(row)));
            self.pending = Some(pending);
            self.phase.set(1);
            Ok(())
        }
        fn emitted_branch(&mut self, function: &crate::mir::MirFunction,
            pending: &std::rc::Rc<IfConditionMaterializationV1>,
            branch: (BasicBlockId, MirInstruction)) -> Result<(), String> {
            assert!(std::rc::Rc::ptr_eq(self.pending.as_ref().unwrap(), pending));
            assert_eq!(self.phase.get(), 1);
            assert_eq!(branch.0, pending.block());
            assert_eq!(function.blocks[&branch.0].terminator.as_ref(), Some(&branch.1));
            assert!(matches!(branch.1, MirInstruction::Branch { condition, then_bb, else_bb,
                then_edge_args: Some(ref then_args), else_edge_args: Some(ref else_args) }
                if condition == pending.values().1 && (then_bb, else_bb) == pending.arms()
                    && then_args.is_empty_carriers() && else_args.is_empty_carriers()));
            self.phase.set(2);
            Ok(())
        }
    }
    let mut observed = crate::mir::builder::MirBuilder::new();
    observed.enter_function_for_test("if_same_writer_observer".to_owned());
    let condition = crate::mir::builder::emission::constant::emit_bool(&mut observed, true).unwrap();
    let phase = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut observer = Observer { pending: None, phase: phase.clone() };
    observed.lower_if_form_with_physical_observer_v1(condition, None, true,
        |builder, _| { assert_eq!(phase.get(), 1);
            crate::mir::builder::emission::constant::emit_integer(builder, 1).map(Some) }, Some(&mut observer)).unwrap();
    assert_eq!(phase.get(), 2);
}

#[test]
fn if_driver_condition_failure_precedes_ifform_effects() {
    let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
    let mut port = RecordingIfPortV1::new(Some(FailAtV1::ConditionLower));
    let mut builder = builder("if_driver_condition_failure/0");
    let _scope = LexicalScopeGuard::new(&mut builder);
    let before = cfg_shape_snapshot(&builder);

    let error = drive_if_statement_v1(&mut builder, &mut port, &input).unwrap_err();

    assert!(error.contains("ConditionLower"), "{error}");
    assert_eq!(
        port.events(),
        vec!["syntax", "condition-input", "condition-lower"]
    );
    assert_eq!(cfg_shape_snapshot(&builder), before);
    assert_eq!(builder.recursion_depth, 0);
}

#[test]
fn if_driver_fastmem_failure_requests_no_branch_or_cfg() {
    let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
    let mut port = RecordingIfPortV1::new(None);
    let mut builder = builder("if_driver_fastmem_failure/0");
    let _scope = LexicalScopeGuard::new(&mut builder);
    builder.push_fastmem_region(FastMemRegionId(17));

    let error = drive_if_statement_v1(&mut builder, &mut port, &input).unwrap_err();

    assert!(error.contains("fastmem/branch_cfg_requires_owner_eq_condition"));
    assert_eq!(
        port.events(),
        vec!["syntax", "condition-input", "condition-lower"]
    );
    assert!(terminators(&builder).is_empty());
    assert_eq!(builder.recursion_depth, 0);
}

#[test]
fn if_driver_fastmem_success_branches_on_existing_owner_eq() {
    let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
    let mut builder = builder("if_driver_fastmem_success/0");
    let _scope = LexicalScopeGuard::new(&mut builder);
    let region = FastMemRegionId(0);
    builder
        .function_state
        .current_function
        .as_mut()
        .unwrap()
        .metadata
        .fastmem_regions
        .push(FastMemRegionMetadata {
            id: region,
            contract: "IfDriverFastMemV1".to_string(),
            source_span: Span::unknown(),
            origin: FastMemRegionOrigin::SourceFastMemBlock,
            body_statement_count: 1,
            emitted_memop_count: 0,
        });
    builder.push_fastmem_region(region);
    let lhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 1).unwrap();
    let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 1).unwrap();
    let condition_value = builder
        .emit_fastmem_value_memop(region, MemOpKind::OwnerEq, vec![lhs, rhs])
        .unwrap();
    let mut port = RecordingIfPortV1::new(None).with_condition_value(condition_value);

    drive_if_statement_v1(&mut builder, &mut port, &input).unwrap();

    assert_eq!(
        port.events(),
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
            "else-input",
            "else-lower",
        ]
    );
    let function = builder.function_state.current_function.as_ref().unwrap();
    let branch_condition = function
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref() {
            Some(MirInstruction::Branch { condition, .. }) => Some(*condition),
            _ => None,
        })
        .expect("a valid FastMem owner comparison must reach a branch");
    assert!(branch_condition == condition_value
        || function.blocks.values().any(|block| {
            block.instructions.iter().any(|instruction| matches!(instruction,
                MirInstruction::Copy { dst, src } if *dst == branch_condition && *src == condition_value))
        }));
}

#[test]
fn if_driver_branch_failures_preserve_exact_demand_boundary() {
    fn failed_state(failure: FailAtV1) -> (Vec<&'static str>, IfPartialStateSnapshotV1) {
        let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
        let mut port = RecordingIfPortV1::new(Some(failure));
        let mut builder = builder(&format!("if_driver_branch_failure_{failure:?}/0"));
        let _scope = LexicalScopeGuard::new(&mut builder);

        let error = drive_if_statement_v1(&mut builder, &mut port, &input).unwrap_err();

        assert!(error.contains(&format!("{failure:?}")), "{error}");
        assert_eq!(builder.recursion_depth, 0);
        (port.events(), partial_state_snapshot(&builder))
    }

    let (then_input_events, then_input_state) = failed_state(FailAtV1::ThenInput);
    let (then_lower_events, then_lower_state) = failed_state(FailAtV1::ThenLower);
    assert_eq!(
        then_input_events,
        vec!["syntax", "condition-input", "condition-lower", "then-input"]
    );
    assert_eq!(
        then_lower_events,
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
        ]
    );
    assert_eq!(then_input_state, then_lower_state);
    // The parent Branch is emitted before the then arm, so a then failure
    // leaves the header's Branch and an empty else arm that was never entered
    // (its input is never requested, and no join or success is reported).
    assert_eq!(then_input_state.cfg.len(), 3);
    assert_eq!(
        then_input_state.cfg.iter().filter(|row| row.contains("Branch {")).count(),
        1
    );
    let then_row = format!("{:?}|", then_input_state.current_block.unwrap());
    assert_eq!(
        then_input_state
            .cfg
            .iter()
            .filter(|row| !row.starts_with(&then_row) && row.contains("|[]|None|"))
            .count(),
        1
    );
    assert!(then_input_state
        .debug_scope_stack
        .last()
        .is_some_and(|region| region.ends_with("/then")));
    assert!(then_input_state.if_merge_stack.is_empty());

    let (else_input_events, else_input_state) = failed_state(FailAtV1::ElseInput);
    let (else_lower_events, else_lower_state) = failed_state(FailAtV1::ElseLower);
    assert_eq!(
        else_input_events,
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
            "else-input",
        ]
    );
    assert_eq!(
        else_lower_events,
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
            "else-input",
            "else-lower",
        ]
    );
    assert_eq!(else_input_state, else_lower_state);
    assert_eq!(else_input_state.cfg.len(), 3);
    assert!(else_input_state
        .debug_scope_stack
        .last()
        .is_some_and(|region| region.ends_with("/else")));
    assert!(else_input_state.if_merge_stack.is_empty());
    assert_ne!(
        then_input_state.current_block,
        else_input_state.current_block
    );

    let input = if_input(vec![int_lit(1)], Some(vec![int_lit(2)]));
    let mut fresh_port = RecordingIfPortV1::new(None);
    let mut fresh_builder = builder("if_driver_fresh_after_failure/0");
    let _fresh_scope = LexicalScopeGuard::new(&mut fresh_builder);
    drive_if_statement_v1(&mut fresh_builder, &mut fresh_port, &input).unwrap();
    assert!(terminators(&fresh_builder)
        .iter()
        .any(|term| matches!(term, MirInstruction::Branch { .. })));
}

#[test]
fn if_driver_implicit_false_never_requests_else() {
    let input = if_input(vec![int_lit(1)], None);
    let mut port = RecordingIfPortV1::new(None);
    let mut builder = builder("if_driver_implicit_false/0");
    let _scope = LexicalScopeGuard::new(&mut builder);

    drive_if_statement_v1(&mut builder, &mut port, &input).unwrap();

    assert_eq!(
        port.events(),
        vec![
            "syntax",
            "condition-input",
            "condition-lower",
            "then-input",
            "then-lower",
        ]
    );
    let (then_bb, else_bb, merge_bb) = assert_simple_if_termination_shape(&builder, false, false);
    let merge_bb = merge_bb.expect("Both arms continue");
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert!(function.blocks[&then_bb].successors.contains(&merge_bb));
    assert!(function.blocks[&else_bb].successors.contains(&merge_bb));
}

#[test]
fn if_driver_preserves_termination_and_variable_phi_shapes() {
    for (label, then_body, else_body, then_returns, else_returns) in [
        (
            "both_fallthrough",
            vec![int_lit(1)],
            vec![int_lit(2)],
            false,
            false,
        ),
        (
            "then_return",
            vec![return_int(1)],
            vec![int_lit(2)],
            true,
            false,
        ),
        (
            "else_return",
            vec![int_lit(1)],
            vec![return_int(2)],
            false,
            true,
        ),
        (
            "both_return",
            vec![return_int(1)],
            vec![return_int(2)],
            true,
            true,
        ),
    ] {
        let input = if_input(then_body, Some(else_body));
        let mut port = RecordingIfPortV1::new(None);
        let mut builder = builder(&format!("if_driver_termination_{label}/0"));
        let _scope = LexicalScopeGuard::new(&mut builder);

        let continuation = drive_if_statement_v1(&mut builder, &mut port, &input).unwrap();
        assert_eq!(continuation.is_none(), then_returns && else_returns);

        let (_, _, merge_bb) =
            assert_simple_if_termination_shape(&builder, then_returns, else_returns);
        assert_eq!(
            terminators(&builder)
                .iter()
                .filter(|term| matches!(term, MirInstruction::Return { .. }))
                .count(),
            usize::from(then_returns) + usize::from(else_returns),
            "{label}: {:?}",
            cfg_snapshot(&builder)
        );
        if label == "both_fallthrough" {
            let function = builder.function_state.current_function.as_ref().unwrap();
            assert!(!function.blocks[&merge_bb.expect("Both arms continue")].instructions.iter()
                .any(|instruction| matches!(instruction, MirInstruction::Phi { .. })));
        }
    }

    {
        let mut builder = builder("closed_void_callable/0");
        let scope = LexicalScopeGuard::new(&mut builder);
        let unit = ASTNode::Return { value: None, span: Span::unknown() };
        let input = if_input(vec![unit.clone()], Some(vec![unit]));
        let mut port = RecordingIfPortV1::new(None);
        assert_eq!(drive_if_statement_v1(&mut builder, &mut port, &input).unwrap(), None);
        drop(scope);
        let draft = builder.finalize_function_draft_with_sources_v1(false, None, None).unwrap();
        assert_eq!(draft.signature.return_type, crate::mir::MirType::Void);
        assert_eq!(draft.blocks.values().filter(|block|
            matches!(block.terminator, Some(MirInstruction::Return { .. }))).count(), 2);
    }

    let mut builder = builder("if_driver_variable_phi/0");
    let _scope = LexicalScopeGuard::new(&mut builder);
    with_raw_script_port(|raw_port| raw_port.lower_statement(&mut builder, local("x", 0))).unwrap();
    let input = if_input(vec![assignment("x", 1)], Some(vec![assignment("x", 2)]));
    let mut port = RecordingIfPortV1::new(None);
    drive_if_statement_v1(&mut builder, &mut port, &input).unwrap();
    let x_value = builder.function_state.variable_ctx.variable_map["x"];
    let merge_bb = builder.function_state.current_block.unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let merge = &function.blocks[&merge_bb];
    let x_phi_inputs = merge
        .instructions
        .iter()
        .find_map(|instruction| match instruction {
            MirInstruction::Phi { dst, inputs, .. } if *dst == x_value => Some(inputs),
            _ => None,
        });
    let x_phi_inputs = x_phi_inputs.expect("merged x must be the merge-block Phi");
    assert_eq!(x_phi_inputs.len(), 2);
    assert_eq!(
        x_phi_inputs
            .iter()
            .map(|(predecessor, _)| *predecessor)
            .collect::<BTreeSet<_>>(),
        merge.predecessors
    );
}
