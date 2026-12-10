//! Parser-issued method provenance consumed by the raw loop entry.

use crate::parser::CallableMethodSourceObservationV1;

#[derive(Debug, Clone)]
pub(in crate::mir::builder) struct GenericLoopAdmissionObservationV1(
    CallableMethodSourceObservationV1,
);

impl GenericLoopAdmissionObservationV1 {
    pub(in crate::mir::builder) fn method_source(&self) -> &CallableMethodSourceObservationV1 {
        &self.0
    }
}

#[derive(Debug, Clone, Default)]
pub(in crate::mir::builder) struct GenericLoopAdmissionDiagnosticStateV1 {
    method_source: Option<CallableMethodSourceObservationV1>,
}

impl GenericLoopAdmissionDiagnosticStateV1 {
    pub(in crate::mir::builder) fn replace_method_source(
        &mut self,
        source: Option<CallableMethodSourceObservationV1>,
    ) -> Option<CallableMethodSourceObservationV1> {
        std::mem::replace(&mut self.method_source, source)
    }

    pub(in crate::mir::builder) fn method_source(&self) -> Option<&CallableMethodSourceObservationV1> {
        self.method_source.as_ref()
    }

    pub(in crate::mir::builder) fn issue_for_loop(&self) -> Option<GenericLoopAdmissionObservationV1> {
        if !crate::config::env::joinir_dev::debug_enabled() {
            return None;
        }
        self.method_source.clone().map(GenericLoopAdmissionObservationV1)
    }
}
