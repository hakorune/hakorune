use super::{canonicalize_callsites, canonicalize_for_site, CallsiteCanonicalizeScheduleSite};
use crate::ast::Span;
use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{
    BasicBlockId, Callee, EffectMask, FunctionSignature, MirFunction, MirInstruction, MirModule,
    MirType, UserBoxFieldDecl, ValueId,
};

mod array_read;
mod mcl;
mod ncl;
mod ucm;
