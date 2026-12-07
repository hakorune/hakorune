//! Call handling (split from handlers/calls.rs)

use super::*;

mod externs;
mod global;
mod method;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::vm_types::VMError;
    use crate::mir::definitions::MirCall;
    use crate::mir::{BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirType};
    use hakorune_mir_defs::CanonicalGlobalTargetV1;
    use hakorune_mir_ir::{CalleeBoxKind, TypeCertainty};

    fn void_function(name: &str) -> MirFunction {
        let entry = BasicBlockId::new(0);
        let mut function = MirFunction::new(
            FunctionSignature {
                name: name.to_owned(),
                params: Vec::new(),
                return_type: MirType::Void,
                effects: EffectMask::PURE,
            },
            entry,
        );
        function
            .get_block_mut(entry)
            .expect("function entry exists")
            .add_instruction(MirInstruction::Return { value: None });
        function
    }

    #[test]
    fn canonical_print_call_executes_through_instruction_dispatch() {
        let mut interp = MirInterpreter::new();
        let arg = ValueId::new(1);
        interp.regs.insert(arg, VMValue::Integer(42));
        let instruction = MirInstruction::Call(MirCall::new(
            None,
            Callee::Global(CanonicalGlobalTargetV1::builtin_print()),
            vec![arg],
        ));

        interp
            .execute_instruction(&instruction)
            .expect("canonical Print must be handled by the instruction reader");
    }

    #[test]
    fn canonical_print_call_rejects_wrong_arity_before_dispatch() {
        let mut interp = MirInterpreter::new();
        let instruction = MirInstruction::Call(MirCall::new(
            None,
            Callee::Global(CanonicalGlobalTargetV1::builtin_print()),
            Vec::new(),
        ));

        let error = interp
            .execute_instruction(&instruction)
            .expect_err("Print/0 must fail before provider dispatch");
        assert!(error.to_string().contains("expects 1 arg"), "{error}");
    }

    #[test]
    fn canonical_missing_same_module_global_rejects_before_legacy_dispatch() {
        let mut interp = MirInterpreter::new();
        let target = CanonicalGlobalTargetV1::new_free_function("print".into(), 0)
            .expect("test free-function target must be valid");
        let instruction =
            MirInstruction::Call(MirCall::new(None, Callee::Global(target), Vec::new()));

        let error = interp
            .execute_instruction(&instruction)
            .expect_err("missing same-module target must fail closed");
        assert!(
            error
                .to_string()
                .contains("vm-reference/global-target/unsupported"),
            "{error}"
        );
    }

    #[test]
    fn canonical_free_function_call_executes_through_instruction_dispatch() {
        let mut interp = MirInterpreter::new();
        interp
            .functions
            .insert("free/0".to_owned(), void_function("free/0"));
        let target = CanonicalGlobalTargetV1::new_free_function("free".into(), 0)
            .expect("valid free-function target");
        let instruction =
            MirInstruction::call(None, Callee::Global(target), Vec::new(), EffectMask::PURE);

        interp
            .execute_instruction(&instruction)
            .expect("canonical FreeFunction must use the exact table key");
    }

    #[test]
    fn canonical_static_method_call_executes_through_instruction_dispatch() {
        let mut interp = MirInterpreter::new();
        interp
            .functions
            .insert("Helper.run/0".to_owned(), void_function("Helper.run/0"));
        let target =
            CanonicalGlobalTargetV1::new_static_box_method("Helper".into(), "run".into(), 0)
                .expect("valid static-method target");
        let instruction =
            MirInstruction::call(None, Callee::Global(target), Vec::new(), EffectMask::PURE);

        interp
            .execute_instruction(&instruction)
            .expect("canonical StaticBoxMethod must use the exact table key");
    }

    #[test]
    fn canonical_value_call_rejects_at_global_only_boundary() {
        let mut interp = MirInterpreter::new();
        let instruction = MirInstruction::call(
            None,
            Callee::Value(ValueId::new(42)),
            Vec::new(),
            EffectMask::PURE,
        );

        let error = interp
            .execute_instruction(&instruction)
            .expect_err("canonical Value call must stop before dynamic dispatch");
        assert!(
            error
                .to_string()
                .contains("[vm-reference/canonical-call] only Global targets are admitted"),
            "{error}"
        );
    }

    #[test]
    fn canonical_method_call_rejects_at_global_only_boundary() {
        // R6-S5: v0 boxcall ingress now mints this canonical carrier; it must
        // still stop at the Global-only interpreter boundary.
        let mut interp = MirInterpreter::new();
        let instruction = MirInstruction::call(
            None,
            Callee::Method {
                box_name: "ArrayBox".to_owned(),
                method: "get".to_owned(),
                receiver: Some(ValueId::new(1)),
                certainty: TypeCertainty::Known,
                box_kind: CalleeBoxKind::RuntimeData,
            },
            vec![ValueId::new(1)],
            EffectMask::READ,
        );

        let error = interp
            .execute_instruction(&instruction)
            .expect_err("canonical Method call must stop before dynamic dispatch");
        assert!(
            error
                .to_string()
                .contains("[vm-reference/canonical-call] only Global targets are admitted"),
            "{error}"
        );
    }
}
