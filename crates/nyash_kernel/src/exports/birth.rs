// Birth helpers for core boxes.

// ArrayBox birth shim for AOT/JIT handle-based creation
#[export_name = "nyash.array.birth_h"]
pub extern "C" fn nyash_array_birth_h_export() -> i64 {
    let arc: std::sync::Arc<dyn hakorune_runtime::box_trait::NyashBox> =
        std::sync::Arc::new(hakorune_runtime::boxes::array::ArrayBox::new());
    hakorune_runtime::runtime::global_hooks::gc_alloc(0);
    hakorune_runtime::runtime::host_handles::to_handle_arc(arc) as i64
}

// MapBox birth shim for AOT/JIT handle-based creation
#[export_name = "nyash.map.birth_h"]
pub extern "C" fn nyash_map_birth_h_export() -> i64 {
    let arc: std::sync::Arc<dyn hakorune_runtime::box_trait::NyashBox> =
        std::sync::Arc::new(hakorune_runtime::boxes::map_box::MapBox::new());
    hakorune_runtime::runtime::global_hooks::gc_alloc(0);
    hakorune_runtime::runtime::host_handles::to_handle_arc(arc) as i64
}
