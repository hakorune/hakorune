#![recursion_limit = "256"]

//! Runtime boxes, provider policy, registries, and host ABI types.

pub mod abi {
    pub mod dynamic_call_slot_wire;
    pub mod fault_abi_v1;
    pub mod text_scan_aot_export_facts;
}
pub mod bid;
pub mod box_arithmetic {
    pub use crate::boxes::arithmetic::{
        AddBox, CompareBox, DivideBox, ModuloBox, MultiplyBox, SubtractBox,
    };
}
pub mod box_callable;
pub mod box_factory;
pub mod box_operators {
    pub use crate::boxes::operators::*;
}
#[path = "boxes/box_trait.rs"]
pub mod box_trait;
pub mod boxes;
pub mod config;
pub mod debug;
#[path = "core/finalization.rs"]
pub mod finalization;
#[path = "core/instance_v2.rs"]
pub mod instance_v2;
pub mod numeric_contract;
#[path = "boxes/operator_traits.rs"]
pub mod operator_traits;
pub mod providers;
pub mod runtime;
pub mod test_support;
pub mod type_abi;
#[path = "core/type_box.rs"]
pub mod type_box;
pub mod typed_array_contract_spec;
#[path = "core/value.rs"]
pub mod value;
pub use box_trait::{BoolBox, IntegerBox, NyashBox, StringBox, VoidBox};
pub use boxes::math_box::FloatBox;
pub use value::NyashValue;
