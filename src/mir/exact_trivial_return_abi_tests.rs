mod tests {
    use crate::mir::exact_trivial_scalar_abi::{DeclaredResultKindV1, ExactTrivialScalarAbiV1};
    use crate::mir::MirType;

    #[test]
    fn accepts_only_exact_i64_source_spelling() {
        assert_eq!(
            DeclaredResultKindV1::classify("i64"),
            Some(DeclaredResultKindV1::Scalar(ExactTrivialScalarAbiV1::I64))
        );
        for rejected in ["int", "Integer", "IntegerBox", "I64", " i64", "i64 "] {
            assert_eq!(DeclaredResultKindV1::classify(rejected), None);
        }
    }

    #[test]
    fn exact_i64_projects_to_existing_integer_representation() {
        let abi = DeclaredResultKindV1::classify("i64")
            .and_then(DeclaredResultKindV1::scalar_abi)
            .expect("exact Integer result");
        assert_eq!(abi.mir_type(), MirType::Integer);
        assert_eq!(abi.source_type_name(), "i64");
    }
}
