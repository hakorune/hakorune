//! Associated-input owner for live raw/default variable-name assignments.
//!
//! The target selector remains outside this box. Its input contains only one
//! already-selected variable name plus an RHS carrier. This box preserves the
//! existing declared-binding preflight, requests the RHS once, and delegates
//! completion to the existing from-value Assignment owner.

use crate::ast::ASTNode;
use crate::mir::{MirBuilder, ValueId};

use super::super::recursive_child_lowering::{
    drive_legacy_expression_v1, RawAstChildLoweringPortV1, RecursiveChildLoweringPortV1,
};
use super::super::vars::assignment_resolver::AssignmentResolverBox;
use super::super::assignment_lowering::AssignmentDestination;
use super::variable_assignment_completion::RawNoDisplacedHomeV1;

pub(in crate::mir::builder) struct RawLegacyVariableAssignmentInputV1 {
    variable_name: String,
    value: ASTNode,
    no_displaced_home: Option<RawNoDisplacedHomeV1>,
}

impl RawLegacyVariableAssignmentInputV1 {
    pub(in crate::mir::builder) const fn new(variable_name: String, value: ASTNode) -> Self {
        Self {
            variable_name,
            value,
            no_displaced_home: None,
        }
    }

    pub(in crate::mir::builder) fn with_no_displaced_home(mut self, proof: Option<RawNoDisplacedHomeV1>) -> Self {
        self.no_displaced_home = proof;
        self
    }
}

pub(in crate::mir::builder) struct VariableAssignmentSyntaxViewV1<'input> {
    variable_name: &'input str,
    no_displaced_home: Option<&'input RawNoDisplacedHomeV1>,
}

impl<'input> VariableAssignmentSyntaxViewV1<'input> {
    #[cfg(test)]
    pub(in crate::mir::builder) const fn new(variable_name: &'input str) -> Self {
        Self { variable_name, no_displaced_home: None }
    }

    pub(in crate::mir::builder) const fn variable_name(&self) -> &'input str {
        self.variable_name
    }
}

pub(in crate::mir::builder) trait VariableAssignmentDescentPortV1:
    RecursiveChildLoweringPortV1
{
    type VariableAssignmentInput;

    fn variable_assignment_syntax<'input>(
        &self,
        input: &'input Self::VariableAssignmentInput,
    ) -> Result<VariableAssignmentSyntaxViewV1<'input>, String>;

    fn assignment_rhs_expression_input(
        &self,
        input: &Self::VariableAssignmentInput,
    ) -> Result<Self::ExpressionInput, String>;
}

impl<Port> VariableAssignmentDescentPortV1 for Port
where
    Port: RawAstChildLoweringPortV1,
{
    type VariableAssignmentInput = RawLegacyVariableAssignmentInputV1;

    fn variable_assignment_syntax<'input>(
        &self,
        input: &'input Self::VariableAssignmentInput,
    ) -> Result<VariableAssignmentSyntaxViewV1<'input>, String> {
        Ok(VariableAssignmentSyntaxViewV1 {
            variable_name: &input.variable_name,
            no_displaced_home: input.no_displaced_home.as_ref(),
        })
    }

    fn assignment_rhs_expression_input(
        &self,
        input: &Self::VariableAssignmentInput,
    ) -> Result<Self::ExpressionInput, String> {
        Ok(input.value.clone())
    }
}

pub(in crate::mir::builder) fn drive_variable_assignment_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::VariableAssignmentInput,
) -> Result<ValueId, String>
where
    Port: VariableAssignmentDescentPortV1,
{
    let syntax = port.variable_assignment_syntax(input)?;
    let variable_name = syntax.variable_name().to_string();

    AssignmentResolverBox::ensure_declared(builder, &variable_name)?;
    let destination = match syntax.no_displaced_home {
        Some(proof) => {
            proof.validate(builder, &variable_name)?;
            AssignmentDestination::NoDisplacedHome(proof)
        }
        None => AssignmentDestination::Legacy,
    };
    let rhs_input = port.assignment_rhs_expression_input(input)?;
    let rhs = drive_legacy_expression_v1(builder, port, rhs_input)?;
    builder.build_assignment_from_value_with_destination(variable_name, rhs, destination)
}
