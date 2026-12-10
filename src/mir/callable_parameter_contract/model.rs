use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::exact_text_parameter_abi::ExactTextFormalAbiV1;
use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOriginV1, FunctionOwnerIdV1, HomeDemandV1,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CallableParameterContractKindV1 {
    OpaqueHandle,
    DeclaredHandle,
    /// A declared formal whose spelling resolves to an ordinary box of
    /// this package — the source's explicit declaration bound to the
    /// resolved class identity, never a field-set inference. The formal
    /// is an ordinary borrowed handle. Class membership alone neither
    /// transfers a Home at a call nor creates an owned return destination.
    DeclaredObject(Box<str>),
    /// A `: MapBox` declared formal under the checked-map argument
    /// contract: a synchronous read-only no-escape borrow of caller-owned
    /// map storage. The variant itself is the whole admitted contract —
    /// consume, mutable and escaping modes have no kind and stay rejected.
    Map,
    ExactTrivial(ExactTrivialParameterAbiV1),
    ExactText(ExactTextFormalAbiV1),
}

impl CallableParameterContractKindV1 {
    /// Source kinds sharing the ordinary borrowed lifetime. ABI activation
    /// still requires the selected full-use and incoming proofs.
    pub(crate) fn is_ordinary_borrowed_handle(&self) -> bool {
        matches!(self, Self::OpaqueHandle | Self::DeclaredObject(_))
    }

    pub(crate) fn is_exact_text_v1(&self) -> bool {
        matches!(self, Self::ExactText(_))
    }

    /// K21: an exact i64 formal; its actual needs no borrowed-formal use proof.
    pub(crate) fn is_i64_actual_v1(&self) -> bool {
        matches!(self, Self::ExactTrivial(abi) if abi.is_i64())
    }

    /// Declaration transfer selects demand here; callers retain error context.
    pub(super) fn home_demand_for_transfer_v1(&self,
        transfer: crate::parser::callable_parameter_source::ParserParameterTransferSyntaxV1,
    ) -> Option<HomeDemandV1> {
        if transfer.is_take() && matches!(self, Self::DeclaredObject(_)) { Some(HomeDemandV1::Home) }
        else { transfer.is_ordinary().then(|| self.home_demand()) }
    }

    pub(crate) fn home_demand(&self) -> HomeDemandV1 {
        match self {
            Self::OpaqueHandle
            | Self::DeclaredHandle
            | Self::DeclaredObject(_)
            | Self::Map => HomeDemandV1::Handle,
            Self::ExactTrivial(_) => HomeDemandV1::Trivial,
            Self::ExactText(_) => HomeDemandV1::Handle,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedCallableParameterContractV1 {
    ordinal: u32,
    binding: BindingRefV1,
    kind: CallableParameterContractKindV1,
    demand: HomeDemandV1,
    nullable_object: bool,
}

impl VerifiedCallableParameterContractV1 {
    pub(super) const fn new(
        ordinal: u32,
        binding: BindingRefV1,
        kind: CallableParameterContractKindV1,
        demand: HomeDemandV1,
        nullable_object: bool,
    ) -> Self {
        Self {
            ordinal,
            binding,
            kind,
            demand,
            nullable_object,
        }
    }

    pub(crate) const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub(crate) const fn binding(&self) -> BindingRefV1 {
        self.binding
    }

    pub(crate) fn kind(&self) -> CallableParameterContractKindV1 {
        self.kind.clone()
    }

    pub(crate) fn nullable_object(&self) -> bool {
        self.nullable_object
    }

    pub(crate) fn home_demand(&self) -> HomeDemandV1 {
        self.demand
    }
}

#[derive(Debug)]
pub(super) struct VerifiedCallableParameterContractDeclarationV1 {
    batch_slot: u32,
    owner: FunctionOwnerIdV1,
    function_origin: FunctionOriginV1,
    mode: CallableParameterDeclarationModeV1,
    parameters: Box<[VerifiedCallableParameterContractV1]>,
}

impl VerifiedCallableParameterContractDeclarationV1 {
    pub(super) const fn new(
        batch_slot: u32,
        owner: FunctionOwnerIdV1,
        function_origin: FunctionOriginV1,
        mode: CallableParameterDeclarationModeV1,
        parameters: Box<[VerifiedCallableParameterContractV1]>,
    ) -> Self {
        Self {
            batch_slot,
            owner,
            function_origin,
            mode,
            parameters,
        }
    }
}

#[derive(Debug)]
pub(crate) struct VerifiedCallableParameterContractCatalogV1<'batch> {
    _batch: &'batch VerifiedResolvedCallableSemanticBatchV1,
    declarations: Box<[VerifiedCallableParameterContractDeclarationV1]>,
}

impl<'batch> VerifiedCallableParameterContractCatalogV1<'batch> {
    pub(super) const fn new(
        batch: &'batch VerifiedResolvedCallableSemanticBatchV1,
        declarations: Box<[VerifiedCallableParameterContractDeclarationV1]>,
    ) -> Self {
        Self {
            _batch: batch,
            declarations,
        }
    }

    pub(crate) fn declarations(
        &self,
    ) -> impl ExactSizeIterator<Item = VerifiedCallableParameterContractDeclarationRefV1<'_>> {
        self.declarations
            .iter()
            .map(|declaration| VerifiedCallableParameterContractDeclarationRefV1 { declaration })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifiedCallableParameterContractDeclarationRefV1<'a> {
    declaration: &'a VerifiedCallableParameterContractDeclarationV1,
}

impl<'a> VerifiedCallableParameterContractDeclarationRefV1<'a> {
    pub(crate) const fn batch_slot(self) -> u32 {
        self.declaration.batch_slot
    }

    pub(crate) const fn owner(self) -> FunctionOwnerIdV1 {
        self.declaration.owner
    }

    pub(crate) const fn function_origin(self) -> FunctionOriginV1 {
        self.declaration.function_origin
    }

    pub(crate) const fn mode(self) -> CallableParameterDeclarationModeV1 {
        self.declaration.mode
    }

    pub(crate) fn parameters(self) -> &'a [VerifiedCallableParameterContractV1] {
        &self.declaration.parameters
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallableParameterDeclarationModeV1 {
    StaticBoxMethod,
    InstanceBoxMethod,
}
