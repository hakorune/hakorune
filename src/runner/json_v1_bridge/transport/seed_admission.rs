//! The one owner of whether a read canonical document is an executable seed.
//!
//! The reader checks each version's grammar and every function's structure,
//! ownership and Fault exits, and returns the verified functions in document
//! order. This module alone decides whether that document is one executable
//! root, by its content, and seals the very function the reader verified.
//! The reader asks it at two fixed points: the whole document before any
//! function is decoded, and each decoded function before its structural and
//! ownership verification. Nothing here reads the document again, picks
//! another function or retries under another version.
use super::shape::{error, string, VersionV1};
use super::{objects::ObjectTable, Definitions, VerifiedSeedRootV1};
use crate::mir::MirFunction;
use serde_json::Value;

pub(super) struct SeedAdmissionV1 {
    _sealed: (),
}

impl SeedAdmissionV1 {
    /// The seed entry. The version line is the only rule that is not about
    /// the content: v2 alone runs until SEED-V3b removes this line, and the
    /// content rules below then decide a v3 document the same way.
    pub(super) fn for_entry(module: &Value) -> Result<Self, String> {
        if VersionV1::read(module) != Ok(VersionV1::Seed) {
            return Err(error("seed-version"));
        }
        Ok(Self { _sealed: () })
    }

    /// A v2 document is only ever an executable seed, so any reader of one
    /// asks this owner too; v1 and v3 keep their inspection-only reading.
    pub(super) fn implied_by(module: &Value) -> Option<Self> {
        VersionV1::read(module)
            .is_ok_and(VersionV1::seed)
            .then_some(Self { _sealed: () })
    }

    /// The content rules alone, for a document of any version.
    #[cfg(test)]
    pub(super) fn content_only() -> Self {
        Self { _sealed: () }
    }

    /// The whole document, before any function is decoded: exactly one
    /// function, `main`, no callable definition and, in v3, an empty
    /// declaration table. A document with any other function is refused
    /// here, whatever its position.
    pub(super) fn document(
        &self,
        functions: &[Value],
        definitions: &Definitions<'_>,
        objects: Option<&ObjectTable>,
    ) -> Result<(), String> {
        if functions.len() != 1
            || !definitions.is_empty()
            || objects.is_some_and(|table| !table.is_empty())
            || string(&functions[0], "name")? != "main"
        {
            return Err(error("string-program-root"));
        }
        Ok(())
    }

    /// The decoded root, before its structural and ownership verification:
    /// a relative source path, no declared parameter, the seed profile and
    /// its scalar operands.
    pub(super) fn function(&self, contract: &Value, function: &MirFunction) -> Result<(), String> {
        if contract["source_file"].as_str().is_some_and(|path| {
            path.contains(['\\', ':'])
                || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        }) {
            return Err(error("seed-source-path"));
        }
        if !crate::mir::public_seed_profile::supports(function)
            || !contract["declared_params"].as_array().is_some_and(Vec::is_empty)
        {
            return Err(error("string-program-profile"));
        }
        crate::mir::public_seed_profile::verify_scalar_operands(function)
    }

    /// The one function the reader verified under these rules, sealed as is.
    pub(super) fn root(self, mut functions: Vec<MirFunction>) -> Result<VerifiedSeedRootV1, String> {
        match (functions.pop(), functions.is_empty()) {
            (Some(function), true) => Ok(VerifiedSeedRootV1(function)),
            _ => Err(error("seed-root")),
        }
    }
}
