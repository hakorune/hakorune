//! The declared result contract of a function: absent, `void`, or an annotated type name, and the
//! one projection that asks whether an object result agrees with it (O2).

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DeclaredFunctionResultContractV1 {
    Unannotated,
    Void,
    Annotated(Box<str>),
}

impl DeclaredFunctionResultContractV1 {
    /// O2: reconcile a nominal declaration with complete, compatible object exits.
    /// No object class in the exit summary means every exit is proven null.
    pub(crate) fn match_object_result<'a>(
        declared: (&'a str, bool),
        exits: Option<(&str, bool)>,
    ) -> Option<(&'a str, bool)> {
        let (class, allows_null) = declared;
        let (exit_class, nullable) = exits.unwrap_or((class, true));
        (class == exit_class && (allows_null || !nullable)).then_some(declared)
    }

    pub(crate) fn agrees_with_object_result(&self, class: &str, nullable: bool) -> bool {
        match self {
            Self::Unannotated => true,
            Self::Annotated(name) => crate::mir::exact_trivial_scalar_abi::DeclaredResultKindV1::nominal_reference(name)
                .is_some_and(|(name, allows_null)| {
                    Self::match_object_result((&name, allows_null), Some((class, nullable))).is_some()
                }),
            Self::Void => false,
        }
    }
}

pub(super) fn declared_result_contract(declared_type_name: Option<&str>) -> DeclaredFunctionResultContractV1 {
    match declared_type_name {
        None => DeclaredFunctionResultContractV1::Unannotated,
        Some("void") => DeclaredFunctionResultContractV1::Void,
        Some(name) => DeclaredFunctionResultContractV1::Annotated(name.into()),
    }
}
