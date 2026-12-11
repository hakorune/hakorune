use super::*;
use crate::mir::function::MirParamDecl;
#[allow(unused_imports)]
use crate::mir::{
    BinaryOp, CompareOp, ConstValue, EffectMask, MirModule, UserBoxFieldDecl,
};

fn module_with_fields(function: MirFunction) -> MirModule {
    let mut module = MirModule::new("exact_numeric_value_facts_test".to_string());
    module.metadata.user_box_field_decls.insert(
        "Page".to_string(),
        vec![
            UserBoxFieldDecl {
                name: "capacity".to_string(),
                declared_type_name: Some("usize".to_string()),
                is_weak: false,
            },
            UserBoxFieldDecl {
                name: "count".to_string(),
                declared_type_name: Some("u64".to_string()),
                is_weak: false,
            },
            UserBoxFieldDecl {
                name: "delta".to_string(),
                declared_type_name: Some("i64".to_string()),
                is_weak: false,
            },
        ],
    );
    module.add_function(function);
    module
}

fn page_function() -> MirFunction {
    crate::mir::test_support::function(
        "main".to_string(),
        vec![MirType::Box("Page".to_string())],
        MirType::Void,
        EffectMask::PURE,
        BasicBlockId::new(0),
    )
}

fn numeric_param_function() -> MirFunction {
    let mut function = crate::mir::test_support::function(
        "takes_size".to_string(),
        vec![MirType::Integer],
        MirType::Integer,
        EffectMask::PURE,
        BasicBlockId::new(0),
    );
    function.metadata.declared_param_decls = vec![MirParamDecl {
        name: "size".to_string(),
        declared_type_name: Some("usize".to_string()),
        implicit_receiver: false,
    }];
    function.metadata.declared_return_type_name = Some("u64".to_string());
    function
}

#[cfg(test)]
#[path = "tests/acceptance.rs"]
mod acceptance;

#[cfg(test)]
#[path = "tests/rejections.rs"]
mod rejections;

#[cfg(test)]
#[path = "tests/local_contract_write.rs"]
mod local_contract_write;
