use super::*;
use hakorune_runtime::box_callable::providers::plugin_declarations::selected_plugin_declarations_v1;
use hakorune_runtime::box_callable::BoxCallableKey;
use crate::mir::instruction::FaultFrameMode;
use crate::mir::{BasicBlock, ConstValue, EffectMask, FunctionSignature, MirModule};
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
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "main".into(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::CONTROL,
        },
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

    let mut skipped_end = good;
    skipped_end
        .blocks
        .get_mut(&BasicBlockId(4))
        .unwrap()
        .set_terminator(Inst::ReturnFault {
            fault_frame: ValueId(0),
        });
    reject(skipped_end, "plugin/home-at-exit");
}
