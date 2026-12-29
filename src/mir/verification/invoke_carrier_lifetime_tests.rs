use super::{check_carrier_lifetime, FunctionVerificationGeometry};
use crate::mir::instruction::{DynamicMaterializationOperandV1, FaultFrameMode, InvokeOperation};
use crate::mir::{
    BasicBlock, BasicBlockId as Block, ConstValue, EffectMask, MirFunction, MirInstruction as Row,
    MirType, ValueId as Value,
};

fn function() -> MirFunction {
    let mut function = crate::mir::test_support::function(
        "carrier_lifetime".into(),
        vec![MirType::Bool],
        MirType::Void,
        EffectMask::CONTROL,
        Block(0),
    );
    function.params = vec![Value(9)];
    function
}

fn block(function: &mut MirFunction, id: u32, rows: Vec<Row>, terminal: Row) {
    let mut block = BasicBlock::new(Block(id));
    for row in rows {
        block.add_instruction(row);
    }
    block.set_terminator(terminal);
    function.add_block(block);
}

fn replace(function: &mut MirFunction, id: u32, terminal: Row) {
    function
        .blocks
        .get_mut(&Block(id))
        .unwrap()
        .set_terminator(terminal);
}

fn invoke(operation: InvokeOperation, normal: u32, fault: u32) -> Row {
    Row::Invoke {
        operation,
        fault_frame: Value(0),
        normal_landing: Block(normal),
        fault_landing: Block(fault),
    }
}

fn origin() -> Vec<Row> {
    vec![
        Row::FaultFrameEnter {
            dst: Value(0),
            mode: FaultFrameMode::RootOwned,
        },
        Row::Const {
            dst: Value(1),
            value: ConstValue::Integer(7),
        },
    ]
}

fn acquire(normal: u32, fault: u32) -> Row {
    invoke(
        InvokeOperation::DynamicMaterializeBorrowed {
            operand: DynamicMaterializationOperandV1::I64(Value(1)),
        },
        normal,
        fault,
    )
}

fn end(carrier: u32, normal: u32, fault: u32) -> Row {
    invoke(
        InvokeOperation::DynamicCarrierEnd {
            carrier: Value(carrier),
        },
        normal,
        fault,
    )
}

fn jump(target: u32) -> Row {
    Row::Jump {
        target: Block(target),
        edge_args: None,
    }
}
fn branch(condition: u32, yes: u32, no: u32) -> Row {
    Row::Branch {
        condition: Value(condition),
        then_bb: Block(yes),
        else_bb: Block(no),
        then_edge_args: None,
        else_edge_args: None,
    }
}
fn ret() -> Row {
    Row::Return { value: None }
}
fn fault() -> Row {
    Row::ReturnFault {
        fault_frame: Value(0),
    }
}
fn projected(invoke: u32, dst: u32) -> Row {
    Row::InvokeNormalResult {
        invoke_block: Block(invoke),
        dst: Value(dst),
    }
}
fn phi(dst: u32, edges: &[(u32, u32)], kind: MirType) -> Row {
    Row::Phi {
        dst: Value(dst),
        inputs: edges.iter().map(|&(b, v)| (Block(b), Value(v))).collect(),
        type_hint: Some(kind),
    }
}

fn check(function: &mut MirFunction) -> Result<(), (Block, &'static str)> {
    function.update_cfg();
    check_carrier_lifetime(&FunctionVerificationGeometry::new(function))
}

fn require_rejection(function: &mut MirFunction, expected: &'static str) {
    let (_, actual) = check(function).expect_err("the carrier mutation must be rejected in Rust");
    assert_eq!(actual, expected);
}

fn linear() -> MirFunction {
    let mut function = function();
    block(&mut function, 0, origin(), acquire(1, 3));
    block(&mut function, 1, vec![projected(0, 2)], end(2, 2, 3));
    block(&mut function, 2, vec![], ret());
    block(&mut function, 3, vec![], fault());
    function
}

pub(in super::super) fn check_carrier_lifetime_mutations() {
    let good = linear();
    assert_eq!(
        check(&mut good.clone()),
        Ok(()),
        "End also consumes on Fault"
    );

    let mut missing = good.clone();
    replace(&mut missing, 1, jump(2));
    require_rejection(&mut missing, "carrier/missing-end");
    let errors =
        super::super::check_function_with_geometry(&FunctionVerificationGeometry::new(&missing))
            .expect_err("the verifier must reject the leak before publication");
    assert!(errors.iter().any(|error| matches!(
        error, crate::mir::verification_types::VerificationError::ControlFlowError { reason, .. }
            if reason == "[freeze:contract][mir/invoke/carrier/missing-end]"
    )));

    let mut double = good.clone();
    replace(&mut double, 2, end(2, 4, 3));
    block(&mut double, 4, vec![], ret());
    require_rejection(&mut double, "carrier/use-not-live");

    let mut late_read = good.clone();
    replace(
        &mut late_read,
        2,
        invoke(
            InvokeOperation::DynamicCarrierInteger { carrier: Value(2) },
            4,
            3,
        ),
    );
    block(&mut late_read, 4, vec![projected(2, 3)], ret());
    require_rejection(&mut late_read, "carrier/use-not-live");

    let mut one_arm = good.clone();
    replace(&mut one_arm, 1, branch(9, 4, 5));
    block(&mut one_arm, 4, vec![], end(2, 2, 3));
    block(&mut one_arm, 5, vec![], ret());
    require_rejection(&mut one_arm, "carrier/missing-end");

    let mut fault_birth = good.clone();
    replace(&mut fault_birth, 3, end(2, 4, 5));
    block(&mut fault_birth, 4, vec![], fault());
    block(&mut fault_birth, 5, vec![], fault());
    require_rejection(&mut fault_birth, "carrier/use-not-live");

    let mut returned = good.clone();
    returned.signature.return_type = MirType::DynamicCarrier;
    replace(
        &mut returned,
        1,
        Row::Return {
            value: Some(Value(2)),
        },
    );
    assert_eq!(
        check(&mut returned),
        Ok(()),
        "ownership is handed to the caller"
    );
    replace(&mut returned, 1, end(2, 2, 3));
    replace(
        &mut returned,
        2,
        Row::Return {
            value: Some(Value(2)),
        },
    );
    require_rejection(&mut returned, "carrier/use-not-live");

    let mut orphan = function();
    block(&mut orphan, 0, origin(), end(1, 1, 2));
    block(&mut orphan, 1, vec![], ret());
    block(&mut orphan, 2, vec![], fault());
    require_rejection(&mut orphan, "carrier/end-origin");

    let mut joined = function();
    let mut entry = origin();
    entry.extend([
        Row::Const {
            dst: Value(4),
            value: ConstValue::Null,
        },
        Row::Const {
            dst: Value(5),
            value: ConstValue::Bool(true),
        },
        Row::Const {
            dst: Value(6),
            value: ConstValue::Bool(false),
        },
    ]);
    block(&mut joined, 0, entry, branch(9, 1, 3));
    block(&mut joined, 1, vec![], acquire(2, 8));
    block(&mut joined, 2, vec![projected(1, 2)], jump(4));
    block(&mut joined, 3, vec![], jump(4));
    block(
        &mut joined,
        4,
        vec![
            phi(7, &[(2, 2), (3, 4)], MirType::DynamicCarrier),
            phi(8, &[(2, 5), (3, 6)], MirType::Bool),
        ],
        branch(8, 5, 7),
    );
    block(&mut joined, 5, vec![], end(7, 6, 8));
    block(&mut joined, 6, vec![], jump(7));
    block(&mut joined, 7, vec![], ret());
    block(&mut joined, 8, vec![], fault());
    assert_eq!(check(&mut joined), Ok(()), "the null edge owes no End");
    let mut moved = joined.clone();
    replace(&mut moved, 0, jump(1));
    moved.blocks.remove(&Block(3));
    moved.blocks.get_mut(&Block(4)).unwrap().instructions = vec![
        phi(7, &[(2, 2)], MirType::DynamicCarrier),
        phi(8, &[(2, 5)], MirType::Bool),
    ];
    assert_eq!(
        check(&mut moved),
        Ok(()),
        "a PHI moves the owner, even with one incoming edge"
    );
    replace(&mut moved, 7, end(2, 10, 8));
    block(&mut moved, 10, vec![], ret());
    require_rejection(&mut moved, "carrier/use-not-live");

    let mut missing_on_owned = joined.clone();
    replace(&mut missing_on_owned, 4, branch(8, 10, 7));
    block(&mut missing_on_owned, 10, vec![], branch(9, 12, 11));
    block(&mut missing_on_owned, 12, vec![], branch(8, 5, 7));
    block(&mut missing_on_owned, 11, vec![], ret());
    require_rejection(&mut missing_on_owned, "carrier/missing-end");

    joined.blocks.get_mut(&Block(4)).unwrap().instructions[1] =
        phi(8, &[(2, 6), (3, 5)], MirType::Bool);
    require_rejection(&mut joined, "carrier/phi-ownership");

    let mut repeat = function();
    block(&mut repeat, 0, origin(), jump(1));
    block(&mut repeat, 1, vec![], branch(9, 2, 5));
    block(&mut repeat, 2, vec![], acquire(3, 6));
    block(&mut repeat, 3, vec![projected(2, 2)], end(2, 4, 6));
    block(&mut repeat, 4, vec![], jump(1));
    block(&mut repeat, 5, vec![], ret());
    block(&mut repeat, 6, vec![], fault());
    assert_eq!(
        check(&mut repeat),
        Ok(()),
        "a fresh obligation on every iteration"
    );
    replace(&mut repeat, 3, jump(1));
    // The backedge already disagrees with the entry at the loop header.
    require_rejection(&mut repeat, "carrier/missing-end");

    check_sequential_carrier_joins();
}

/// Match the three audit source shapes: independent replacements with only
/// the last result read, with all results read, and with a chained loan.
fn check_sequential_carrier_joins() {
    use std::fmt::Write;
    const BRANCHES: usize = 16;
    for (shape, read_all, chained) in [
        ("fa", false, false),
        ("fb", true, false),
        ("fc", false, true),
    ] {
        let mut source = String::from(
            r#"static box Sink {
  read(line, offset: i64) {
    local s = "" + line
    print(s)
    return offset
  }
}
static box Main {
  scan(src, mode: i64): i64 {
    local start = src.substring(0, 3)
"#,
        );
        for i in 0..BRANCHES {
            let prior = if chained && i > 0 {
                format!("t{}", i - 1)
            } else {
                "start".to_owned()
            };
            writeln!(source, "    local t{i} = {prior}").unwrap();
            writeln!(
                source,
                "    if mode > {i} {{\n      t{i} = start.substring(0, 2)\n    }}"
            )
            .unwrap();
        }
        if read_all {
            for i in 0..BRANCHES {
                writeln!(source, "    Sink.read(t{i}, 0)").unwrap();
            }
            source.push_str("    return 0\n");
        } else {
            writeln!(source, "    return Sink.read(t{}, 0)", BRANCHES - 1).unwrap();
        }
        source.push_str("  }\n  retain() { return me.scan(false, 0) }\n  main() {\n    return me.scan(\"abc\", 2)\n  }\n}\n");
        let request =
            crate::mir::test_support::callable_source_request(&source, "carrier_joins.hako")
                .for_closed_app_executable();
        let result = crate::mir::MirCompiler::with_options(true)
            .compile_normal_with_published(request, |view, verification| {
                verification.as_ref().expect("audit source verifies");
                let scan = view
                    .module()
                    .functions
                    .get("Main.scan/2")
                    .expect("audit scan is compiled");
                let visits = super::analyze(&FunctionVerificationGeometry::new(scan))
                    .unwrap_or_else(|failure| panic!("{shape} audit scan failed at {failure:?}"));
                let blocks = scan.blocks.len();
                assert!(
                    visits > BRANCHES && visits <= 4 * blocks,
                    "{shape}: {visits} visits over {blocks} blocks"
                );
                eprintln!("{shape}: {visits} visits over {blocks} blocks");
                Ok(())
            })
            .unwrap_or_else(|failure| panic!("{shape}: {failure}"));
        assert!(matches!(
            result,
            crate::mir::NormalPublishedCompileOutcome::Consumed(())
        ));
    }
}
