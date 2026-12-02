//! Phase 191: LoopForm Variable Models
//!
//! Responsibility: Type definitions for LoopForm variable representations
//! - CarrierVariable: Loop-carried dependencies (modified in loop)
//! - PinnedVariable: Loop-invariant parameters

use crate::mir::ValueId;

/// A carrier variable: modified within the loop (loop-carried dependency)
///
/// Represents a variable that is updated in the loop body.
/// Flow: init_value → preheader_copy → header_phi → latch_value
#[derive(Debug, Clone)]
pub struct CarrierVariable {
    pub name: String,
    pub init_value: ValueId, // Initial value from preheader (local variable)
    pub preheader_copy: ValueId, // Copy allocated in preheader block
    pub header_phi: ValueId, // PHI node allocated in header block
    pub latch_value: ValueId, // Updated value computed in latch (set during sealing)
}

/// A pinned variable: not modified in loop body (loop-invariant, typically parameters)
///
/// Represents a variable that remains constant throughout loop iterations.
/// Flow: param_value → preheader_copy → header_phi (with same value)
#[derive(Debug, Clone)]
pub struct PinnedVariable {
    pub name: String,
    pub param_value: ValueId, // Original parameter or loop-invariant value
    pub preheader_copy: ValueId, // Copy allocated in preheader block
    pub header_phi: ValueId,  // PHI node allocated in header block
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_carrier_variable_creation() {
        let carrier = CarrierVariable {
            name: "x".to_string(),
            init_value: ValueId(0),
            preheader_copy: ValueId(1),
            header_phi: ValueId(2),
            latch_value: ValueId(3),
        };
        assert_eq!(carrier.name, "x");
        assert_eq!(carrier.init_value.0, 0);
    }

    #[test]
    fn test_pinned_variable_creation() {
        let pinned = PinnedVariable {
            name: "param".to_string(),
            param_value: ValueId(0),
            preheader_copy: ValueId(1),
            header_phi: ValueId(2),
        };
        assert_eq!(pinned.name, "param");
        assert_eq!(pinned.param_value.0, 0);
    }
}
