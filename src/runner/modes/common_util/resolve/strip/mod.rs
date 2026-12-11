mod import_lineage;
mod merge;
mod preexpand;
mod prelude;
mod using;

pub(crate) use import_lineage::MergedSourceLineageV1;
#[cfg(test)]
pub(crate) use import_lineage::MergedSourceSegmentV1;
pub(crate) use merge::merge_prelude_text_with_imports_and_lineage;
pub use preexpand::preexpand_at_local;
pub use prelude::{resolve_normal_prelude_paths_profiled, resolve_prelude_paths_profiled};
pub use using::collect_using_and_strip;
