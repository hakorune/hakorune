#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_support::with_env_vars;

    #[test]
    fn compat_method_table_maps_known_entries() {
        assert_eq!(
            resolve_method_id_from_file("StringBox", "concat").unwrap(),
            102
        );
        assert_eq!(
            resolve_method_id_from_file("StringBox", "upper").unwrap(),
            103
        );
        assert_eq!(
            resolve_method_id_from_file("CounterBox", "inc").unwrap(),
            102
        );
        assert_eq!(
            resolve_method_id_from_file("CounterBox", "get").unwrap(),
            103
        );
    }

    #[test]
    fn compat_method_table_rejects_unknown_entries() {
        assert!(matches!(
            resolve_method_id_from_file("StringBox", "missing"),
            Err(BidError::InvalidMethod)
        ));
        assert!(matches!(
            resolve_method_id_from_file("UnknownBox", "concat"),
            Err(BidError::InvalidMethod)
        ));
    }

    #[test]
    fn compat_method_policy_respects_vm_fallback_flag() {
        with_env_vars(
            &[("NYASH_FAIL_FAST", Some("0")), ("NYASH_VM_USE_FALLBACK", Some("1"))],
            || {
                let got =
                    resolve_method_id_with_compat_policy("StringBox", "concat").expect("compat");
                assert_eq!(got, 102);
            },
        );
        with_env_vars(
            &[("NYASH_FAIL_FAST", Some("0")), ("NYASH_VM_USE_FALLBACK", Some("0"))],
            || {
                let got = resolve_method_id_with_compat_policy("StringBox", "concat");
                assert!(matches!(got, Err(BidError::InvalidMethod)));
            },
        );
    }
}
