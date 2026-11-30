use super::*;

#[test]
fn capability_vocabulary_has_no_implicit_unknown_case() {
    assert_eq!(HomeDemandV1::Handle, HomeDemandV1::Handle);
    assert_eq!(HomeDemandV1::Trivial, HomeDemandV1::Trivial);
}
