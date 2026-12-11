pub use hakorune_runtime::runtime::*;

pub mod host_api;

pub mod nyash_runtime {
    use crate::core::model::BoxDeclaration;

    pub type NyashRuntime = hakorune_runtime::runtime::NyashRuntime<BoxDeclaration>;
    pub type NyashRuntimeBuilder = hakorune_runtime::runtime::NyashRuntimeBuilder<BoxDeclaration>;
}

pub use nyash_runtime::{NyashRuntime, NyashRuntimeBuilder};
