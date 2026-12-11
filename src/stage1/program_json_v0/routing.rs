//! Source-shape SSOT for phase-1 compatibility Program(JSON v0).

const RELAXED_KEEP_REASON_DEV_LOCAL_ALIAS_SUGAR: &str = "dev-local-alias-sugar";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProgramJsonV0SourceShape {
    StrictSafe,
    NeedsRelaxedCompat(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProgramJsonV0SourceShapeInfo {
    label: &'static str,
    relaxed_reason: Option<&'static str>,
}

impl ProgramJsonV0SourceShapeInfo {
    pub fn label(&self) -> &'static str {
        self.label
    }

    pub fn relaxed_reason(&self) -> Option<&'static str> {
        self.relaxed_reason
    }

    pub fn strict_authority_rejection(&self, consumer: &str) -> Option<String> {
        self.relaxed_reason().map(|reason| {
            format!(
                "{} rejects compat-only {} source shape ({})",
                consumer,
                self.label(),
                reason
            )
        })
    }
}

impl ProgramJsonV0SourceShape {
    pub fn label(&self) -> &'static str {
        match self {
            Self::StrictSafe => "strict-safe",
            Self::NeedsRelaxedCompat(_) => "relaxed-compat",
        }
    }

    pub fn relaxed_reason(&self) -> Option<&'static str> {
        match self {
            Self::NeedsRelaxedCompat(reason) => Some(*reason),
            Self::StrictSafe => None,
        }
    }

    fn info(&self) -> ProgramJsonV0SourceShapeInfo {
        ProgramJsonV0SourceShapeInfo {
            label: self.label(),
            relaxed_reason: self.relaxed_reason(),
        }
    }
}

fn classify_program_json_v0_source_shape_internal(source_text: &str) -> ProgramJsonV0SourceShape {
    if super::extract::has_dev_local_alias_sugar(source_text) {
        ProgramJsonV0SourceShape::NeedsRelaxedCompat(RELAXED_KEEP_REASON_DEV_LOCAL_ALIAS_SUGAR)
    } else {
        ProgramJsonV0SourceShape::StrictSafe
    }
}

pub(super) fn classify_program_json_v0_source_shape(
    source_text: &str,
) -> ProgramJsonV0SourceShapeInfo {
    classify_program_json_v0_source_shape_internal(source_text).info()
}

pub(super) fn strict_authority_program_json_v0_source_rejection(
    source_text: &str,
    consumer: &str,
) -> Option<String> {
    classify_program_json_v0_source_shape(source_text).strict_authority_rejection(consumer)
}
