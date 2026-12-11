//! One invocation-owned binding of issued physical input and selected runtime.
//! No source facts are issued here; binding precedes temporary files/artifacts.
use super::runtime_abi_descriptor::LifecycleRuntimeSessionV1;
use crate::mir::{
    PortableStringPhysicalInput, PublishedLifecyclePhysicalAbiInputV1,
    PublishedLifecycleRuntimeRequirementsV1,
};
use std::borrow::Cow;
use std::path::Path;

enum PhysicalInput<'module> {
    Published(PublishedLifecyclePhysicalAbiInputV1<'module>),
    PortableString(PortableStringPhysicalInput),
}

pub(super) struct LifecycleInvocationInputV1<'module, 'session> {
    physical: PhysicalInput<'module>,
    session: &'session LifecycleRuntimeSessionV1,
}

impl<'module, 'session> LifecycleInvocationInputV1<'module, 'session> {
    pub(super) fn bind(
        physical: PublishedLifecyclePhysicalAbiInputV1<'module>,
        session: &'session LifecycleRuntimeSessionV1,
    ) -> Result<Self, String> {
        session.require_input(
            physical.runtime_requirements(),
            physical.fault_abi_version(),
        )?;
        if physical.requires_counted_map_array_profile() {
            session.require_counted_map_array()?;
        }
        if physical.requires_counted_map_residence() {
            session.require_counted_map_residence()?;
        }
        Ok(Self {
            physical: PhysicalInput::Published(physical),
            session,
        })
    }

    pub(super) fn bind_portable_string(
        physical: PortableStringPhysicalInput,
        session: &'session LifecycleRuntimeSessionV1,
    ) -> Result<Self, String> {
        session.require_input(
            PublishedLifecycleRuntimeRequirementsV1::TypedObject { storage_profile: 1 },
            1,
        )?;
        Ok(Self {
            physical: PhysicalInput::PortableString(physical),
            session,
        })
    }

    pub(super) fn serialize(&self) -> Result<Cow<'_, str>, String> {
        match &self.physical {
            PhysicalInput::Published(physical) => {
                crate::mir::emit_lifecycle_physical_abi_json(physical).map(Cow::Owned)
            }
            PhysicalInput::PortableString(physical) => Ok(Cow::Borrowed(physical.json())),
        }
    }

    pub(super) fn session(&self) -> &'session LifecycleRuntimeSessionV1 {
        self.session
    }

    pub(super) fn runtime_archive(&self) -> &'session Path {
        self.session.runtime_archive()
    }
}
