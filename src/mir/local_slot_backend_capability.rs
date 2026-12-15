use crate::mir::type_contracts::local_slot::validate_local_slot_contracts;
use crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites;
use crate::mir::{BasicBlockId, MirInstruction, MirModule};

pub(crate) const LOCAL_SLOT_BACKEND_CAPABILITY_MISSING_TAG: &str =
    "[type/backend_local_contract_capability_missing]";

pub(crate) fn enforce_local_slot_backend_supported(
    module: &MirModule,
    backend: &str,
    proofs: Option<&VerifiedLocalSlotWrites<'_>>,
) -> Result<(), String> {
    let empty = VerifiedLocalSlotWrites::default();
    let (rows, fit) = local_slot_report_v1(module, proofs.unwrap_or(&empty))?;
    if rows == 0 || backend == "mir-interpreter" {
        return Ok(());
    }
    if matches!(backend, "ny-llvmc-exe" | "ny-llvmc-obj")
        && proofs.is_some()
        && matches!(fit, LocalSlotFitV1::NoRequirement | LocalSlotFitV1::Ready)
    {
        return Ok(());
    }
    Err(format!(
        "{} backend={} contract_rows={} require=local_slot_exact_numeric",
        LOCAL_SLOT_BACKEND_CAPABILITY_MISSING_TAG, backend, rows
    ))
}

/// Whether the physical consumer can realize every local write of the module
/// with the fresh verification of that same module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LocalSlotFitV1 {
    /// No local write is issued: nothing is required of the consumer.
    NoRequirement,
    /// Every local write has its exact proof.
    Ready,
    /// A valid write the consumer cannot elide: the first such site.
    Outside { function: String, block: BasicBlockId, index: usize, requirement: &'static str },
}

/// Contract breakage and a proof answered for another function or row are
/// errors. They are checked across the whole module even after a write
/// outside the consumer's range is found, so breakage always wins.
pub(crate) fn local_slot_fit_v1(
    module: &MirModule,
    proofs: &VerifiedLocalSlotWrites<'_>,
) -> Result<LocalSlotFitV1, String> {
    local_slot_report_v1(module, proofs).map(|(_, fit)| fit)
}

/// Before placement, only whether some contract permits eliding a write:
/// the candidate the final module's fit later answers for.
pub(crate) fn has_elidable_local_write_contract_v1(module: &MirModule) -> bool {
    module.functions.values().any(|function| {
        function.metadata.local_slot_contracts.iter().any(|contract| contract.proof_elision_allowed)
    })
}

/// The number of local slot contracts and the fit, from one validation pass.
fn local_slot_report_v1(
    module: &MirModule,
    proofs: &VerifiedLocalSlotWrites<'_>,
) -> Result<(usize, LocalSlotFitV1), String> {
    use crate::mir::verification::local_slot_writes::LocalWriteProofV1 as Proof;
    let mut contract_rows = 0usize;
    let mut writes = 0usize;
    let mut outside = None;
    for (name, function) in &module.functions {
        validate_local_slot_contracts(function)?;
        contract_rows += function.metadata.local_slot_contracts.len();
        for (&block, body) in &function.blocks {
            for (index, row) in body.instructions.iter().enumerate() {
                if !matches!(row, MirInstruction::LocalContractWrite { .. }) {
                    continue;
                }
                writes += 1;
                match proofs.write_proof_v1(function, block, index, row) {
                    Proof::Proven { .. } => {}
                    Proof::Unproven => {
                        outside.get_or_insert_with(|| LocalSlotFitV1::Outside {
                            function: name.clone(),
                            block,
                            index,
                            requirement: "local_slot_exact_numeric",
                        });
                    }
                    Proof::Foreign => {
                        return Err(format!(
                            "[freeze:contract][local-slot/foreign-proof] function={name} block={block:?} index={index}"
                        ));
                    }
                }
            }
        }
    }
    Ok((contract_rows, match (writes, outside) {
        (0, _) => LocalSlotFitV1::NoRequirement,
        (_, Some(outside)) => outside,
        (_, None) => LocalSlotFitV1::Ready,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::function::{LocalContractWriteKind, LocalSlotContract};
    use crate::mir::{
        BasicBlockId, LocalSlotId, MirFunction, MirInstruction,
        MirType, ValueId,
    };

    fn module_with_contract() -> MirModule {
        let mut function = crate::mir::test_support::pure_function(
            "Main.local/0".to_string(),
            Vec::new(),
            MirType::Void,
        );
        let slot = LocalSlotId::from(crate::mir::BindingId::new(0));
        function
            .metadata
            .local_slot_contracts
            .push(LocalSlotContract {
                contract_id: "local-slot:0".to_string(),
                local_slot_id: slot,
                diagnostic_source_name: "x".to_string(),
                declared_type_name: "u8".to_string(),
                runtime_check_required: true,
                proof_elision_allowed: false,
                backend_capability_required: "local_slot_exact_numeric".to_string(),
            });
        function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .unwrap()
            .instructions
            .push(MirInstruction::LocalContractWrite {
                dst: ValueId::new(1),
                src: ValueId::new(0),
                local_slot_id: slot,
                write_kind: LocalContractWriteKind::Init,
            });
        let mut module = MirModule::new("local-contract".to_string());
        module.add_function(function);
        module
    }

    #[test]
    fn local_slot_fit_separates_no_requirement_outside_and_breakage() {
        let empty = MirModule::new("no-local-contract".to_string());
        assert_eq!(
            local_slot_fit_v1(&empty, &VerifiedLocalSlotWrites::verify(&empty)),
            Ok(LocalSlotFitV1::NoRequirement)
        );

        let unproven = module_with_contract();
        let proofs = VerifiedLocalSlotWrites::verify(&unproven);
        assert_eq!(
            local_slot_fit_v1(&unproven, &proofs),
            Ok(LocalSlotFitV1::Outside {
                function: "Main.local/0".to_string(),
                block: BasicBlockId::new(0),
                index: 0,
                requirement: "local_slot_exact_numeric",
            })
        );

        // A duplicated contract in a second function wins over the first
        // function's write that is merely outside the consumer's range.
        let mut broken = module_with_contract();
        let mut second = module_with_contract().functions.remove("Main.local/0").unwrap();
        second.signature.name = "Main.other/0".to_string();
        let duplicate = second.metadata.local_slot_contracts[0].clone();
        second.metadata.local_slot_contracts.push(duplicate);
        broken.add_function(second);
        let proofs = VerifiedLocalSlotWrites::verify(&broken);
        let error = local_slot_fit_v1(&broken, &proofs).unwrap_err();
        assert!(error.contains("Main.other/0"), "{error}");
    }

    #[test]
    fn only_reference_interpreter_supports_first_slice() {
        let module = module_with_contract();
        assert!(enforce_local_slot_backend_supported(&module, "mir-interpreter", None).is_ok());
        for backend in ["ny-llvmc-exe", "llvmlite-obj", "wasm"] {
            let error = enforce_local_slot_backend_supported(&module, backend, None).unwrap_err();
            assert!(error.contains(LOCAL_SLOT_BACKEND_CAPABILITY_MISSING_TAG));
        }
    }
}
