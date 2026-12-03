use crate::mir::{MirInstruction, MirModule};

pub(crate) const OWNERSHIP_BACKEND_MISSING_TAG: &str =
    "[backend-missing-capability:owned-value-lifecycle-v1]";

pub(crate) fn enforce(module: &MirModule, backend: &str) -> Result<(), String> {
    for function in module.functions.values() {
        let has_ownership_ops = function.blocks.values().any(|block| {
            block.instructions.iter().any(|instruction| {
                matches!(
                    instruction,
                    MirInstruction::CopyOwned { .. } | MirInstruction::DestroyOwned { .. }
                )
            })
        });
        if !has_ownership_ops {
            continue;
        }
        if backend != "llvmlite-obj" {
            return Err(format!(
                "{OWNERSHIP_BACKEND_MISSING_TAG} backend={backend} function={}",
                function.signature.name
            ));
        }
        return Err(format!(
            "[freeze:contract][ownership-backend:missing-witness] backend={backend} function={}",
            function.signature.name
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::{BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirType, ValueId};

    fn module_with_owned_copy() -> MirModule {
        let mut function = MirFunction::new(
            FunctionSignature {
                name: "ownership/1".into(),
                params: vec![MirType::Box("OwnedTestBox".into())],
                return_type: MirType::Void,
                effects: EffectMask::WRITE,
            },
            BasicBlockId::new(0),
        );
        function
            .get_block_mut(BasicBlockId::new(0))
            .unwrap()
            .add_instruction(MirInstruction::CopyOwned {
                dst: ValueId::new(1),
                src: ValueId::new(0),
            });
        function
            .get_block_mut(BasicBlockId::new(0))
            .unwrap()
            .add_instruction(MirInstruction::DestroyOwned {
                value: ValueId::new(1),
            });
        function
            .get_block_mut(BasicBlockId::new(0))
            .unwrap()
            .set_terminator(MirInstruction::Return { value: None });
        let mut module = MirModule::new("ownership".into());
        module.add_function(function);
        module
    }

    #[test]
    fn unsupported_backends_reject_owned_copy() {
        let module = module_with_owned_copy();
        for backend in ["wasm", "wasm-v2", "pyvm-harness", "ny-llvmc-obj"] {
            assert!(enforce(&module, backend)
                .unwrap_err()
                .contains(OWNERSHIP_BACKEND_MISSING_TAG));
        }
        assert!(
            crate::mir::backend_capability::enforce_mir_backend_supported(&module, "wasm")
                .unwrap_err()
                .contains(OWNERSHIP_BACKEND_MISSING_TAG)
        );
    }

    #[test]
    fn missing_sealed_witness_is_rejected() {
        let module = module_with_owned_copy();
        assert!(enforce(&module, "llvmlite-obj")
            .unwrap_err()
            .contains("ownership-backend:missing-witness"));
        assert!(
            crate::mir::backend_capability::enforce_mir_backend_supported(&module, "llvmlite-obj")
                .unwrap_err()
                .contains("ownership-backend:missing-witness")
        );
    }
}
