use super::*;
use hakorune_runtime::box_callable::providers::plugin_declarations::selected_plugin_declarations_v1;
use hakorune_runtime::box_callable::BoxCallableKey;
use crate::mir::instruction::FaultFrameMode;
use crate::mir::{BasicBlock, ConstValue, EffectMask, MirModule};
use std::sync::Arc;

fn graph() -> MirFunction {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hako.toml");
    std::fs::write(
        dir.path().join("nyash_box.toml"),
        include_str!("../../../plugins/nyash-counter-plugin/nyash_box.toml"),
    )
    .unwrap();
    std::fs::write(
        &path,
        r#"
        [libraries.counter]
        boxes = ["CounterBox"]
        path = "counter.so"
        [libraries.counter.CounterBox]
        type_id = 7
        [libraries.counter.CounterBox.methods]
        birth = { method_id = 0 }
        inc = { method_id = 1 }
        get = { method_id = 2 }
        fini = { method_id = 4294967295 }
    "#,
    )
    .unwrap();
    let registry = Arc::new(selected_plugin_declarations_v1(&path).unwrap());
    let path = Arc::new(path.canonicalize().unwrap());
    let invoke = |role, name, receiver, normal, fault| {
        let declaration = registry
            .get_entry(&BoxCallableKey::new("CounterBox", role, name, 0))
            .unwrap()
            .plugin_declaration
            .as_ref()
            .unwrap()
            .clone();
        Inst::Invoke {
            operation: InvokeOperation::PluginInvoke(PluginInvokeV1 {
                config: path.clone(),
                registry: registry.clone(),
                declaration: Arc::new(declaration),
                receiver,
            }),
            fault_frame: ValueId(0),
            normal_landing: BasicBlockId(normal),
            fault_landing: BasicBlockId(fault),
        }
    };
    let project = |dst, from| Inst::InvokeNormalResult {
        dst: ValueId(dst),
        invoke_block: BasicBlockId(from),
    };
    let mut function = crate::mir::test_support::function(
        "main".into(),
        vec![],
        MirType::Integer,
        EffectMask::CONTROL,
        BasicBlockId(0),
    );
    let handle = Some(ValueId(1));
    let fault = Inst::ReturnFault {
        fault_frame: ValueId(0),
    };
    for (id, rows, term) in [
        (
            0,
            vec![Inst::FaultFrameEnter {
                dst: ValueId(0),
                mode: FaultFrameMode::RootOwned,
            }],
            invoke(Role::Birth, "birth", None, 1, 7),
        ),
        (
            1,
            vec![
                project(1, 0),
                Inst::Const {
                    dst: ValueId(3),
                    value: ConstValue::Integer(0),
                },
            ],
            invoke(Role::Method, "get", handle, 2, 4),
        ),
        (
            2,
            vec![project(2, 1)],
            invoke(Role::Fini, "fini", handle, 3, 7),
        ),
        (
            3,
            vec![],
            Inst::Return {
                value: Some(ValueId(2)),
            },
        ),
        (4, vec![], invoke(Role::Fini, "fini", handle, 5, 6)),
        (5, vec![], fault.clone()),
        (6, vec![], fault.clone()),
        (7, vec![], fault),
    ] {
        let id = BasicBlockId(id);
        let mut block = BasicBlock::new(id);
        for row in rows {
            block.add_instruction(row);
        }
        block.set_terminator(term);
        function.blocks.insert(id, block);
    }
    function
        .metadata
        .value_types
        .insert(ValueId(1), MirType::Box("CounterBox".into()));
    function
        .metadata
        .value_types
        .insert(ValueId(2), MirType::Integer);
    function
}

fn verify(function: MirFunction) -> Result<(), Vec<crate::mir::VerificationError>> {
    let mut module = MirModule::new("plugin-verification".into());
    module.add_function(function);
    crate::mir::MirVerifier::new().verify_module(&module)
}

fn operation(function: &mut MirFunction, id: u32) -> &mut PluginInvokeV1 {
    let Some(Inst::Invoke {
        operation: InvokeOperation::PluginInvoke(call),
        ..
    }) = &mut function
        .blocks
        .get_mut(&BasicBlockId(id))
        .unwrap()
        .terminator
    else {
        panic!("checked call")
    };
    call
}

fn landing_pair(mut invoke: Inst, normal: u32, fault: u32) -> Inst {
    let Inst::Invoke { normal_landing, fault_landing, .. } = &mut invoke else {
        panic!("checked call")
    };
    *normal_landing = BasicBlockId(normal);
    *fault_landing = BasicBlockId(fault);
    invoke
}

fn two_homes(mut function: MirFunction) -> MirFunction {
    let terminal = |id| function.blocks[&BasicBlockId(id)].terminator.clone().unwrap();
    let birth = landing_pair(terminal(0), 8, 4);
    let method = landing_pair(terminal(1), 2, 10);
    let inner_end = landing_pair(terminal(2), 9, 4);
    let normal_end = landing_pair(terminal(2), 3, 7);
    let fault_inner_end = landing_pair(terminal(4), 11, 4);
    let fault_end = landing_pair(terminal(4), 12, 7);
    let fault_return = terminal(7);
    for (id, term) in [(1, birth), (2, inner_end)] {
        function.blocks.get_mut(&BasicBlockId(id)).unwrap().set_terminator(term);
    }
    let Inst::InvokeNormalResult { invoke_block, .. } =
        &mut function.blocks.get_mut(&BasicBlockId(2)).unwrap().instructions[0]
    else {
        panic!("method result")
    };
    *invoke_block = BasicBlockId(8);
    for (id, term) in [(8, method), (9, normal_end), (10, fault_inner_end), (11, fault_end), (12, fault_return)] {
        let mut block = BasicBlock::new(BasicBlockId(id));
        if id == 8 {
            block.add_instruction(Inst::InvokeNormalResult { dst: ValueId(4), invoke_block: BasicBlockId(1) });
        }
        block.set_terminator(term);
        function.add_block(block);
    }
    for id in [2, 8, 10] {
        operation(&mut function, id).receiver = Some(ValueId(4));
    }
    function.metadata.value_types.insert(ValueId(4), MirType::Box("CounterBox".into()));
    function
}

#[test]
fn rejects_changed_method_id_result_type_receiver_and_fault_cleanup() {
    let good = graph();
    assert!(verify(good.clone()).is_ok(), "{:?}", verify(good.clone()));
    let reject = |function, reason: &str| {
        let error = verify(function).unwrap_err();
        assert!(
            error.iter().any(|row| row.to_string().contains(reason)),
            "{error:?}"
        );
    };

    let mut changed_id = good.clone();
    Arc::make_mut(&mut operation(&mut changed_id, 1).declaration).method_id = 99;
    reject(changed_id, "plugin/declaration");

    let mut changed_type = good.clone();
    changed_type
        .metadata
        .value_types
        .insert(ValueId(2), MirType::Bool);
    reject(changed_type, "plugin/result-type");

    let mut wrong_receiver = good.clone();
    operation(&mut wrong_receiver, 1).receiver = Some(ValueId(3));
    reject(wrong_receiver, "plugin/receiver-origin");

    let nested = two_homes(good);
    assert!(verify(nested.clone()).is_ok(), "{:?}", verify(nested.clone()));
    for (inner, outer, exit) in [(2, 9, 3), (10, 11, 12)] {
        let mut skipped_end = nested.clone();
        skipped_end.blocks.get_mut(&BasicBlockId(outer)).unwrap().set_terminator(
            Inst::Jump { target: BasicBlockId(exit), edge_args: None },
        );
        reject(skipped_end, "plugin/home-at-exit");

        let mut double_end = nested.clone();
        let block = double_end.blocks.get_mut(&BasicBlockId(exit)).unwrap();
        let mut next = BasicBlock::new(BasicBlockId(13));
        next.set_terminator(block.terminator.clone().unwrap());
        let end = nested.blocks[&BasicBlockId(outer)].terminator.clone().unwrap();
        block.set_terminator(landing_pair(end, 13, 7));
        double_end.add_block(next);
        reject(double_end, "plugin/home-transition");

        let mut wrong_order = nested.clone();
        operation(&mut wrong_order, inner).receiver = Some(ValueId(1));
        operation(&mut wrong_order, outer).receiver = Some(ValueId(4));
        reject(wrong_order, "plugin/home-transition");
    }
}
