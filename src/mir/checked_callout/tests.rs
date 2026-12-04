use super::CheckedCallOutSiteIdV1;
use crate::mir::{BasicBlockId, EffectMask, MirInstruction, ValueId};

#[test]
fn non_aot_backends_reject_checked_callout_by_name() {
    let term = MirInstruction::CheckedCallOut {
        site_id: CheckedCallOutSiteIdV1::from_test(1),
        receiver: ValueId::new(0),
        arguments: vec![],
        normal_landing: BasicBlockId::new(1),
        fault_landing: BasicBlockId::new(2),
        effects: EffectMask::READ,
    };
    assert_eq!(
        crate::mir::contracts::backend_core_ops::instruction_tag(&term),
        "CheckedCallOut"
    );
    assert!(crate::mir::contracts::backend_core_ops::is_supported_mir_json_terminator(&term));
    assert!(!crate::mir::contracts::backend_core_ops::is_supported_vm_terminator(&term));
    let op = crate::runner::mir_json_emit::emitted_fixture_op(term);
    assert_eq!(op, "checked_callout");
    assert!(!crate::mir::contracts::backend_core_ops::is_supported_llvm_json_op(&op));
}
