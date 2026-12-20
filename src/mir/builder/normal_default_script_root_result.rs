//! Connect the Lower completion to the finished Script root. The evidence
//! carries neither callable authority nor coverage of ownership operations.

use crate::mir::builder::program_root_lowering::ScriptNormalTailV1;
use crate::mir::builder::program_root_work_plan::ScriptTailV1;
use crate::mir::function::{FunctionSignature, RootOrdinaryNewObservation};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::verification::utils::copy_chain_to_root_at;
use crate::mir::{
    BasicBlockId, ConstValue, MirFunction, MirInstruction, MirModule, MirType, ValueId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FinalizedScriptNormalResultV1 {
    I64,
    Unit,
    NoNormal,
    Outside,
}

#[derive(Debug)]
pub(in crate::mir::builder) struct ScriptRootResultCheckV1 {
    signature: FunctionSignature,
    entry: BasicBlockId,
    normal: FinalizedScriptNormalResultV1,
    exits: ScriptExitImageV1,
}

#[derive(Debug)]
pub(crate) struct FinalizedScriptRootV1(ScriptRootResultCheckV1);

#[derive(Debug, PartialEq)]
struct ScriptExitImageV1 {
    normal: Vec<Option<(ValueId, FinalizedScriptNormalResultV1)>>,
    fault: Vec<MirInstruction>,
    uses_fault_frame: bool,
}

impl ScriptRootResultCheckV1 {
    pub(in crate::mir::builder) fn bind(
        root: &MirFunction,
        tail: Option<ScriptNormalTailV1>,
    ) -> Result<Self, String> {
        let exits = ScriptExitImageV1::inspect(root)?;
        let normal = match &exits.normal[..] {
            [] => FinalizedScriptNormalResultV1::NoNormal,
            [Some((value, result))] => match tail {
                Some(tail) if tail.value == *value => match (tail.selection, result) {
                    (ScriptTailV1::Expression(_), _) | (_, FinalizedScriptNormalResultV1::Unit) => {
                        *result
                    }
                    _ => FinalizedScriptNormalResultV1::Outside,
                },
                Some(_) => return Err(fault("normal-value-drift")),
                None => FinalizedScriptNormalResultV1::Outside,
            },
            _ => FinalizedScriptNormalResultV1::Outside,
        };
        Ok(Self {
            signature: root.signature.clone(),
            entry: root.entry_block,
            normal,
            exits,
        })
    }

    fn validate(&self, root: &MirFunction) -> Result<(), String> {
        if self.signature != root.signature
            || self.entry != root.entry_block
            || !root.params.is_empty()
            || !matches!(
                root.root_ordinary_new_observation(),
                RootOrdinaryNewObservation::NotIssued
            )
        {
            return Err(fault("root-owner-drift"));
        }
        let actual = ScriptExitImageV1::inspect(root)?;
        if actual.normal != self.exits.normal {
            return Err(fault("normal-value-drift"));
        }
        if actual.fault != self.exits.fault
            || actual.uses_fault_frame != self.exits.uses_fault_frame
        {
            return Err(fault("fault-exit-drift"));
        }
        Ok(())
    }

    pub(super) fn finish(self, root: &MirFunction) -> Result<FinalizedScriptRootV1, String> {
        self.validate(root)?;
        Ok(FinalizedScriptRootV1(self))
    }
}

impl FinalizedScriptRootV1 {
    pub(crate) fn bind(&self, module: &MirModule) -> Result<(), String> {
        let root = module
            .functions
            .get(self.key())
            .ok_or_else(|| fault("root-missing"))?;
        self.0.validate(root)
    }

    pub(crate) fn key(&self) -> &str {
        &self.0.signature.name
    }

    pub(crate) fn entry(&self) -> BasicBlockId {
        self.0.entry
    }

    pub(crate) fn normal_result(&self) -> FinalizedScriptNormalResultV1 {
        self.0.normal
    }
}

impl ScriptExitImageV1 {
    fn inspect(root: &MirFunction) -> Result<Self, String> {
        let geometry = FunctionVerificationGeometry::new(root);
        let mut normal = Vec::new();
        let mut fault_exits = Vec::new();
        for (&block, body) in &root.blocks {
            if !geometry.reachable().contains(&block) {
                continue;
            }
            match body.terminator.as_ref() {
                Some(MirInstruction::Return { value }) => {
                    normal.push(
                        value
                            .map(|value| {
                                let chain = copy_chain_to_root_at(
                                    &geometry,
                                    value,
                                    block,
                                    body.instructions.len(),
                                )
                                .ok_or_else(|| fault("normal-definition-drift"))?;
                                let (_, origin) = chain
                                    .last()
                                    .ok_or_else(|| fault("normal-definition-drift"))?;
                                let result = classify_result(root, value, origin);
                                Ok::<_, String>((value, result))
                            })
                            .transpose()?,
                    );
                }
                Some(
                    row @ (MirInstruction::ReturnFault { .. }
                    | MirInstruction::CheckedCallOutFault { .. }),
                ) => {
                    fault_exits.push(row.clone());
                }
                _ => {}
            }
        }
        Ok(Self {
            normal,
            fault: fault_exits,
            uses_fault_frame: root
                .blocks
                .values()
                .flat_map(|block| block.all_instructions())
                .any(MirInstruction::requires_fault_frame_v1),
        })
    }
}

fn classify_result(
    root: &MirFunction,
    returned: ValueId,
    origin: &MirInstruction,
) -> FinalizedScriptNormalResultV1 {
    use FinalizedScriptNormalResultV1::{Outside, Unit, I64};

    let returned_type = root.metadata.value_types.get(&returned);
    match (returned_type, &root.signature.return_type) {
        (Some(MirType::Void), MirType::Void) => match origin {
            MirInstruction::Const {
                value: ConstValue::Void,
                ..
            } => Unit,
            _ => Outside,
        },
        (Some(MirType::Integer), MirType::Integer) => match origin {
            MirInstruction::Const {
                value: ConstValue::Integer(_),
                ..
            } => I64,
            MirInstruction::Const { .. } => Outside,
            _ if origin
                .dst_value()
                .and_then(|value| root.metadata.value_types.get(&value))
                == Some(&MirType::Integer) =>
            {
                I64
            }
            _ => Outside,
        },
        _ => Outside,
    }
}

fn fault(reason: &str) -> String {
    format!("[freeze:contract][script-source/{reason}]")
}
