//! Physical consumption state inside the existing New ledger, not a new issuer.
//! Installed is visible to later-New cleanup before whole-emission validation.
use super::*;

#[derive(Debug)]
pub(super) enum NewEmissionProgress {
    Unprepared,
    RetainedUnavailable {
        progress: UnavailableLocalProgress,
    },
    Prepared {
        operands: Vec<HomeCleanupActionV1>,
        reclaim: Option<ReclaimUnpublishedOriginV1>,
    },
    Emitting,
    Emitted {
        result: ValueId,
        arguments: Box<[EmittedNewArgumentV1]>,
        argument_cleanup: Option<NewArgumentCleanupV1>,
        reclaim: Option<ReclaimUnpublishedEmissionV1>,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        progress: EmittedLocalProgress,
    },
}

#[derive(Debug)]
pub(super) enum EmittedLocalProgress {
    PendingExpression,
    ExpressionCompleted,
    Installed { local: ValueId },
    Checked { local: ValueId },
}

#[derive(Debug)]
pub(super) enum UnavailableLocalProgress {
    PendingExpression,
    ExpressionCompleted { initializer: ValueId },
    Installed { local: ValueId },
}

impl NewEmissionProgress {
    pub(super) fn local(&self) -> Option<ValueId> {
        match self {
            Self::Emitted {
                progress:
                    EmittedLocalProgress::Installed { local } | EmittedLocalProgress::Checked { local },
                ..
            }
            | Self::RetainedUnavailable {
                progress: UnavailableLocalProgress::Installed { local },
            } => Some(*local),
            _ => None,
        }
    }

    pub(super) fn is_complete(&self) -> bool {
        matches!(
            self,
            Self::Emitted {
                progress: EmittedLocalProgress::Checked { .. },
                ..
            } | Self::RetainedUnavailable {
                progress: UnavailableLocalProgress::Installed { .. }
            }
        )
    }

    pub(super) fn completed_initializer(&self) -> Option<ValueId> {
        match self {
            Self::Emitted {
                result,
                progress: EmittedLocalProgress::ExpressionCompleted,
                ..
            } => Some(*result),
            Self::RetainedUnavailable {
                progress: UnavailableLocalProgress::ExpressionCompleted { initializer },
            } => Some(*initializer),
            _ => None,
        }
    }

    pub(super) fn complete_expression(&mut self, value: ValueId) -> Result<(), String> {
        if self.completed_initializer().is_some() || self.local().is_some() {
            return Err(freeze("duplicate-expression-completion"));
        }
        match self {
            Self::Emitted {
                result, progress, ..
            } if *result == value => {
                *progress = EmittedLocalProgress::ExpressionCompleted;
            }
            Self::RetainedUnavailable { progress } => {
                *progress = UnavailableLocalProgress::ExpressionCompleted { initializer: value };
            }
            _ => return Err(freeze("expression-before-emission-or-result-drift")),
        }
        Ok(())
    }

    /// Called only after every local in the statement has passed preflight.
    pub(super) fn install(&mut self, local: ValueId) {
        match self {
            Self::Emitted { progress, .. }
                if matches!(progress, EmittedLocalProgress::ExpressionCompleted) =>
            {
                *progress = EmittedLocalProgress::Installed { local };
            }
            Self::RetainedUnavailable { progress }
                if matches!(
                    progress,
                    UnavailableLocalProgress::ExpressionCompleted { .. }
                ) =>
            {
                *progress = UnavailableLocalProgress::Installed { local };
            }
            _ => unreachable!("local batch preflight establishes expression completion"),
        }
    }

    /// All emitted rows have been validated before this non-fallible batch update.
    pub(super) fn mark_checked(&mut self) {
        if let Self::Emitted { progress, .. } = self {
            let local = match *progress {
                EmittedLocalProgress::Installed { local }
                | EmittedLocalProgress::Checked { local } => local,
                _ => unreachable!("emission validation establishes local installation"),
            };
            *progress = EmittedLocalProgress::Checked { local };
        }
    }

    /// Result-position rows install no local: validation checks the emitted
    /// object value itself and marks it `Checked` in place.
    pub(super) fn mark_result_checked(&mut self) {
        if let Self::Emitted {
            result, progress, ..
        } = self
        {
            if matches!(progress, EmittedLocalProgress::ExpressionCompleted) {
                *progress = EmittedLocalProgress::Checked { local: *result };
            }
        }
    }
}

/// A retained value has the same binding before and after local installation.
#[derive(Debug)]
pub(super) enum EmittedValueProgress<Detail> {
    Emitting,
    Emitted {
        result: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        phase: EmittedValuePhase,
        detail: Detail,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmittedValuePhase {
    ExpressionCompleted,
    Installed,
    Checked,
}

impl<Detail> EmittedValueProgress<Detail> {
    pub(super) fn emitted(
        result: ValueId,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        detail: Detail,
    ) -> Self {
        Self::Emitted { result, bindings, phase: EmittedValuePhase::ExpressionCompleted, detail }
    }

    pub(super) fn initializer(&self) -> Option<ValueId> {
        match self {
            Self::Emitted { result, phase: EmittedValuePhase::ExpressionCompleted, .. } => Some(*result),
            _ => None,
        }
    }

    pub(super) fn local(&self) -> Option<ValueId> {
        match self {
            Self::Emitted { result, phase: EmittedValuePhase::Installed | EmittedValuePhase::Checked, .. } => Some(*result),
            _ => None,
        }
    }

    pub(super) fn install(&mut self, local: ValueId, preflight: &'static str) {
        match self {
            Self::Emitted { result, phase, .. }
                if *result == local && *phase == EmittedValuePhase::ExpressionCompleted =>
            {
                *phase = EmittedValuePhase::Installed;
            }
            _ => unreachable!("{preflight}"),
        }
    }

    pub(super) fn mark_checked(&mut self, require_install: bool, preflight: &'static str) {
        match self {
            Self::Emitted { phase, .. }
                if !require_install || *phase != EmittedValuePhase::ExpressionCompleted =>
            {
                *phase = EmittedValuePhase::Checked;
            }
            _ => unreachable!("{preflight}"),
        }
    }

    pub(super) fn is_complete(&self) -> bool {
        matches!(self, Self::Emitted { phase: EmittedValuePhase::Checked, .. })
    }

    /// More bindings of the same expression, before its local installation.
    pub(super) fn extend_expression(&mut self, more: Vec<(BasicBlockId, MirInstruction)>) -> bool {
        match self {
            Self::Emitted { bindings, phase: EmittedValuePhase::ExpressionCompleted, .. } => {
                bindings.extend(more);
                true
            }
            _ => false,
        }
    }

    pub(super) fn emitted_bindings(&self) -> &[(BasicBlockId, MirInstruction)] {
        match self {
            Self::Emitted { bindings, .. } => bindings,
            Self::Emitting => &[],
        }
    }

    pub(super) fn checked_bindings(
        &self,
        unchecked: &'static str,
    ) -> Result<&[(BasicBlockId, MirInstruction)], String> {
        if self.is_complete() {
            Ok(self.emitted_bindings())
        } else {
            Err(freeze(unchecked))
        }
    }
}
