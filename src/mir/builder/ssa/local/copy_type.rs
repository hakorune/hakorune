//! Disconnected exact-type decisions for successful LocalSSA physical Copies.
//!
//! COPY0-S0 consumes the existing map-free `TypeFactDecisionV1`; it neither
//! reads nor writes `TypeContext`, allocates values, nor emits MIR.

use hakorune_mir_builder::lowering_facts::{
    PreparedTypeFactPublicationV1, TypeFactDecisionErrorV1, TypeFactDecisionV1,
};

use super::post_success::LocalSsaSourceTypeEntryV1;
use crate::mir::builder::type_context::TypeContext;
use crate::mir::{MirType, ValueId};

/// The physical-Copy-only decision prepared before a future successful commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PreparedLocalSsaPhysicalCopyTypeV1 {
    publication: PreparedTypeFactPublicationV1,
}

impl PreparedLocalSsaPhysicalCopyTypeV1 {
    /// Prepares an exact type fact for a physical Copy. Missing and
    /// StoredUnknown make no proposal.
    pub(super) fn prepare(
        source_type: &LocalSsaSourceTypeEntryV1,
        existing_destination: Option<&MirType>,
    ) -> Result<Self, TypeFactDecisionErrorV1> {
        let candidate = match source_type {
            LocalSsaSourceTypeEntryV1::Missing | LocalSsaSourceTypeEntryV1::StoredUnknown => None,
            LocalSsaSourceTypeEntryV1::Exact(ty) => Some(ty),
        };
        let publication = TypeFactDecisionV1::prepare(existing_destination, candidate)?;
        Ok(Self { publication })
    }

    /// Commits only an already-prepared exact physical-Copy publication.
    ///
    /// This is called after the physical `Copy` instruction succeeds. The
    /// StoredUnknown, origin, receiver fallback, and non-Copy lanes remain in
    /// the C-prime post-success owner.
    pub(super) fn commit(self, destination: ValueId, type_ctx: &mut TypeContext) {
        if let PreparedTypeFactPublicationV1::Publish(ty) = self.publication {
            type_ctx.set_type(destination, ty);
        }
    }

    #[cfg(test)]
    fn publication(&self) -> &PreparedTypeFactPublicationV1 {
        &self.publication
    }
}

#[cfg(test)]
mod tests {
    use super::PreparedLocalSsaPhysicalCopyTypeV1;
    use crate::mir::builder::ssa::local::post_success::LocalSsaSourceTypeEntryV1;
    use crate::mir::builder::type_context::TypeContext;
    use crate::mir::{MirType, ValueId};
    use hakorune_mir_builder::lowering_facts::{
        PreparedTypeFactPublicationV1, TypeFactDecisionErrorV1,
    };

    #[test]
    fn physical_copy_delegates_exact_types_to_the_existing_decision() {
        let prepared = PreparedLocalSsaPhysicalCopyTypeV1::prepare(
            &LocalSsaSourceTypeEntryV1::Exact(MirType::Integer),
            None,
        )
        .unwrap();
        assert_eq!(
            prepared.publication(),
            &PreparedTypeFactPublicationV1::Publish(MirType::Integer)
        );

        let idempotent = PreparedLocalSsaPhysicalCopyTypeV1::prepare(
            &LocalSsaSourceTypeEntryV1::Exact(MirType::Integer),
            Some(&MirType::Integer),
        )
        .unwrap();
        assert_eq!(
            idempotent.publication(),
            &PreparedTypeFactPublicationV1::Idempotent(MirType::Integer)
        );
    }

    #[test]
    fn missing_and_stored_unknown_do_not_propose_exact_type_facts() {
        for source in [
            LocalSsaSourceTypeEntryV1::Missing,
            LocalSsaSourceTypeEntryV1::StoredUnknown,
        ] {
            let prepared = PreparedLocalSsaPhysicalCopyTypeV1::prepare(&source, None).unwrap();
            assert_eq!(
                prepared.publication(),
                &PreparedTypeFactPublicationV1::NoPublication
            );
        }
    }

    #[test]
    fn failed_decision_has_no_publication_product() {
        let result = PreparedLocalSsaPhysicalCopyTypeV1::prepare(
            &LocalSsaSourceTypeEntryV1::Exact(MirType::Integer),
            Some(&MirType::String),
        );

        assert!(matches!(
            result,
            Err(TypeFactDecisionErrorV1::ConcreteFactConflict { .. })
        ));
    }

    #[test]
    fn commit_writes_only_the_prepared_exact_publication() {
        let destination = ValueId::new(90);
        let mut type_ctx = TypeContext::default();
        type_ctx.set_type(destination, MirType::Unknown);

        PreparedLocalSsaPhysicalCopyTypeV1::prepare(
            &LocalSsaSourceTypeEntryV1::Exact(MirType::Integer),
            type_ctx.get_type(destination),
        )
        .unwrap()
        .commit(destination, &mut type_ctx);
        assert_eq!(type_ctx.get_type(destination), Some(&MirType::Integer));

        PreparedLocalSsaPhysicalCopyTypeV1::prepare(
            &LocalSsaSourceTypeEntryV1::StoredUnknown,
            type_ctx.get_type(destination),
        )
        .unwrap()
        .commit(destination, &mut type_ctx);
        assert_eq!(type_ctx.get_type(destination), Some(&MirType::Integer));
    }
}
