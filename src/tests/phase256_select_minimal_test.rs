//! Basic ValueId consistency for the MIR Select instruction.

#[cfg(test)]
mod select_minimal_test {
    use crate::mir::{MirInstruction, ValueId};

    /// Test: Select instruction ValueId consistency
    ///
    /// Verifies that a Select instruction can be created with all required fields
    /// and that ValueIds are properly stored and retrievable.
    #[test]
    fn test_select_instruction_creation() {
        // Create Select instruction: %4 = select %3 ? %1 : %2
        let select_inst = MirInstruction::Select {
            dst: ValueId::new(4),
            cond: ValueId::new(3),
            then_val: ValueId::new(1),
            else_val: ValueId::new(2),
        };

        // Verify instruction can be matched and ValueIds extracted
        match select_inst {
            MirInstruction::Select {
                dst,
                cond,
                then_val,
                else_val,
            } => {
                assert_eq!(dst.0, 4, "dst ValueId should be 4");
                assert_eq!(cond.0, 3, "cond ValueId should be 3");
                assert_eq!(then_val.0, 1, "then_val ValueId should be 1");
                assert_eq!(else_val.0, 2, "else_val ValueId should be 2");

                eprintln!("[test] ✅ Select instruction created and verified:");
                eprintln!(
                    "[test]   dst: %{}, cond: %{}, then_val: %{}, else_val: %{}",
                    dst.0, cond.0, then_val.0, else_val.0
                );
            }
            _ => panic!("Expected Select instruction"),
        }
    }
}
