use nyash_rust::mir::VerificationError;

pub(crate) const VM_DIRECT_EMIT_MIR_VERIFY_TAG: &str = "emit-mir/direct-verify";
pub(crate) const VM_DIRECT_EMIT_EXE_VERIFY_TAG: &str = "emit-exe/direct-verify";

pub(crate) fn format_vm_direct_emit_verify_freeze(
    contract_tag: &str,
    route: &str,
    error_count: usize,
) -> String {
    format!(
        "[freeze:contract][{}] route={} errors={}",
        contract_tag, route, error_count
    )
}

pub(crate) fn format_vm_direct_emit_verify_detail(
    contract_tag: &str,
    route: &str,
    detail: &str,
) -> String {
    format!("[{}] route={} detail={}", contract_tag, route, detail)
}

pub(crate) fn build_direct_emit_verify_lines(
    route: &str,
    contract_tag: &str,
    details: &[String],
) -> Vec<String> {
    let mut lines = Vec::with_capacity(details.len().saturating_add(1));
    lines.push(format_vm_direct_emit_verify_freeze(
        contract_tag,
        route,
        details.len(),
    ));
    for detail in details {
        lines.push(format_vm_direct_emit_verify_detail(
            contract_tag,
            route,
            detail.as_str(),
        ));
    }
    lines
}

pub(crate) fn enforce_direct_emit_verify_or_exit(
    verification_result: &Result<(), Vec<VerificationError>>,
    route: &str,
    contract_tag: &str,
) {
    let Err(errors) = verification_result else {
        return;
    };
    let details: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
    for line in build_direct_emit_verify_lines(route, contract_tag, details.as_slice()) {
        eprintln!("{}", line);
    }
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_vm_direct_emit_verify_freeze_is_stable() {
        assert_eq!(
            format_vm_direct_emit_verify_freeze(VM_DIRECT_EMIT_MIR_VERIFY_TAG, "vm", 3),
            "[freeze:contract][emit-mir/direct-verify] route=vm errors=3"
        );
    }

    #[test]
    fn format_vm_direct_emit_verify_detail_is_stable() {
        assert_eq!(
            format_vm_direct_emit_verify_detail(
                VM_DIRECT_EMIT_MIR_VERIFY_TAG,
                "vm",
                "dominance error"
            ),
            "[emit-mir/direct-verify] route=vm detail=dominance error"
        );
    }

    #[test]
    fn format_vm_direct_emit_exe_verify_freeze_is_stable() {
        assert_eq!(
            format_vm_direct_emit_verify_freeze(VM_DIRECT_EMIT_EXE_VERIFY_TAG, "vm", 1),
            "[freeze:contract][emit-exe/direct-verify] route=vm errors=1"
        );
    }

    #[test]
    fn build_direct_emit_verify_lines_contract_is_stable() {
        let lines = build_direct_emit_verify_lines(
            "mir",
            VM_DIRECT_EMIT_MIR_VERIFY_TAG,
            &["dominance A".to_string(), "dominance B".to_string()],
        );
        assert_eq!(
            lines,
            vec![
                "[freeze:contract][emit-mir/direct-verify] route=mir errors=2".to_string(),
                "[emit-mir/direct-verify] route=mir detail=dominance A".to_string(),
                "[emit-mir/direct-verify] route=mir detail=dominance B".to_string(),
            ]
        );
    }
}
