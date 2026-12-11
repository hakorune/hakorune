use super::*;
use crate::mir::{BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirType};

fn function_with_return(declared: Option<&str>) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "Main.value/0".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.metadata.declared_return_type_name = declared.map(str::to_string);
    function
}

#[test]
fn refresh_builds_only_explicit_exact_numeric_return_contracts() {
    let mut exact = function_with_return(Some("u8"));
    refresh_function_return_exit_contract(&mut exact);
    let contract = exact.metadata.return_exit_contract.as_ref().unwrap();
    assert_eq!(contract.declared_type_name, "u8");
    assert!(contract.runtime_check_required);
    assert!(!contract.proof_elision_allowed);
    assert!(validate_return_exit_contract(&exact).is_ok());

    let mut dynamic = function_with_return(Some("String"));
    refresh_function_return_exit_contract(&mut dynamic);
    assert!(dynamic.metadata.return_exit_contract.is_none());
    assert_selected_usize_target_range();
}

#[test]
fn validation_rejects_missing_extra_and_drifted_carriers() {
    let mut function = function_with_return(Some("u8"));
    refresh_function_return_exit_contract(&mut function);
    let expected = function.metadata.return_exit_contract.clone().unwrap();

    function.metadata.return_exit_contract = None;
    assert!(validate_return_exit_contract(&function)
        .unwrap_err()
        .contains(RETURN_CONTRACT_CARRIER_MISSING_TAG));

    function.metadata.return_exit_contract = Some(expected.clone());
    function.metadata.declared_return_type_name = None;
    assert!(validate_return_exit_contract(&function)
        .unwrap_err()
        .contains(RETURN_CONTRACT_CARRIER_DRIFT_TAG));

    function.metadata.declared_return_type_name = Some("u8".to_string());
    let mut drifted = expected;
    drifted.declared_type_name = "i8".to_string();
    function.metadata.return_exit_contract = Some(drifted);
    assert!(validate_return_exit_contract(&function)
        .unwrap_err()
        .contains(RETURN_CONTRACT_CARRIER_DRIFT_TAG));
}

fn assert_selected_usize_target_range() {
    use hakorune_runtime::numeric_contract::exact_values::{
        exact_numeric_value_from_dynamic_integer as check, ExactNumericConversionError as Error,
    };
    use hakorune_runtime::numeric_contract::target::NumericResolvedWidth;
    let contract = selected_usize_return_contract("usize").unwrap();
    for name in ["u8", "u16", "u32", "u64", "isize"] {
        assert!(selected_usize_return_contract(name).is_none(), "{name}");
    }
    for (width, last) in [
        (NumericResolvedWidth::Bits32, i64::from(u32::MAX)),
        (NumericResolvedWidth::Bits64, i64::MAX),
    ] {
        let target = NumericTarget::from_pointer_width(width).unwrap();
        let ty = selected_usize_return_numeric_type(&contract, target).unwrap();
        assert!(check(0, &ty).is_ok());
        assert!(check(536_870_911, &ty).is_ok());
        assert!(check(last, &ty).is_ok());
        assert!(matches!(check(-1, &ty), Err(Error::NegativeToUnsigned { .. })));
        if let Some(next) = last.checked_add(1) {
            assert!(matches!(check(next, &ty), Err(Error::OutOfRange { .. })));
        }
    }
}
