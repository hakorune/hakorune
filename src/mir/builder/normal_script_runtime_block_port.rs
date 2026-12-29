//! Owned selected-Script block descent and exact statement-source installation.

#[path = "normal_script_enum_declaration_completion.rs"]
mod enum_declaration_completion;

use super::module_lifecycle::RootCallableCapturePortV1;
use super::normal_script_direct_statement_owner::{
    lower_direct_fastmem_region_v1, lower_direct_port_aware_expression_v1, lower_direct_print_v1,
    lower_direct_selected_unsupported_statement_v1,
    lower_direct_static_const_runtime_completion_v1,
};
use super::normal_script_program_item_admission::NormalScriptProgramItemAdmissionV1;
use super::normal_script_runtime_work::{
    complete_instance_declaration_v1, lower_cataloged_nonmain_static_box_v1,
    lower_static_main_compatibility_v1, reject_sync_box_at_runtime_v1,
    PreparedNormalScriptRuntimeInputV1,
};
use super::recursive_child_lowering::drive_legacy_statement_v1;
use super::stmts::block_driver::LegacyBlockDescentPortV1;
use super::stmts::block_stmt::build_statement_with_port_v1;
use super::MirBuilder;
use crate::ast::ASTNode;
use crate::mir::resolved_semantics::{SourceBodyKindV1, SourcePathV1};
use crate::mir::{BasicBlockId, ValueId};
use enum_declaration_completion::lower_direct_enum_declaration_runtime_completion_v1;

pub(super) struct NormalScriptRuntimeBlockPortV1<'port, Port> {
    rows: std::vec::IntoIter<PreparedNormalScriptRuntimeInputV1>,
    /// The last row is the Script's tail expression.
    tail_is_result: bool,
    port: &'port mut Port,
    previous: Option<usize>,
}

impl<'port, Port> NormalScriptRuntimeBlockPortV1<'port, Port>
where
    Port: RootCallableCapturePortV1,
{
    pub(super) fn new(
        rows: Box<[PreparedNormalScriptRuntimeInputV1]>,
        tail_is_result: bool,
        port: &'port mut Port,
    ) -> Self {
        Self {
            rows: rows.into_vec().into_iter(),
            tail_is_result,
            port,
            previous: None,
        }
    }

    /// Lower one statement with its exact source position installed.
    fn sourced<T>(
        &mut self,
        statement: ASTNode,
        source_statement_index: usize,
        lower: impl FnOnce(&mut Port, ASTNode) -> Result<T, String>,
    ) -> Result<T, String> {
        let source = self
            .port
            .prepare_body_statement_source_v1(&statement, source_statement_index)?;
        self.port
            .with_prepared_child_source_v1(source, |port| lower(port, statement))
    }
}

impl<Port> LegacyBlockDescentPortV1 for NormalScriptRuntimeBlockPortV1<'_, Port>
where
    Port: RootCallableCapturePortV1,
{
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn statement_boundary(&mut self, _index: usize, point: (BasicBlockId, usize)) -> Result<(), String> {
        let root = SourcePathV1::program_body().node();
        let item = |index| super::raw_invocation_source_item_site::body_item_site(SourceBodyKindV1::Program, &root, index);
        let next = self.rows.as_slice().first().map(|row| item(row.source_statement_index));
        self.port.record_statement_boundary(self.previous.map(item), next, point)
    }

    fn finish_before_result(&mut self, builder: &mut MirBuilder, last: Option<ValueId>) -> Result<(), String> {
        self.port.close_script_runtime_body_v1(builder, last.filter(|_| self.tail_is_result))
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        _index: usize,
    ) -> Result<Option<ValueId>, String> {
        use NormalScriptProgramItemAdmissionV1 as Kind;
        let PreparedNormalScriptRuntimeInputV1 {
            source_statement_index: index,
            statement,
            kind,
        } = self
            .rows
            .next()
            .expect("script runtime block index stays within owned statements");
        self.previous = Some(index);
        match kind {
            Kind::DirectPrint => self.sourced(statement, index, |port, statement| {
                lower_direct_print_v1(builder, port, statement).map(Some)
            }),
            Kind::DirectIfStatement => self.sourced(statement, index, |port, statement| {
                build_statement_with_port_v1(builder, port, statement)
            }),
            Kind::DirectFastMemRegion => self.sourced(statement, index, |port, statement| {
                lower_direct_fastmem_region_v1(builder, port, statement)
            }),
            Kind::DirectPortAwareExpression => self.sourced(statement, index, |port, statement| {
                lower_direct_port_aware_expression_v1(builder, port, statement).map(Some)
            }),
            Kind::DirectStaticConstRuntimeCompletion => {
                self.sourced(statement, index, |_, statement| {
                    lower_direct_static_const_runtime_completion_v1(builder, &statement).map(Some)
                })
            }
            Kind::DirectEnumDeclarationRuntimeCompletion => {
                self.sourced(statement, index, |_, statement| {
                    lower_direct_enum_declaration_runtime_completion_v1(builder, &statement).map(Some)
                })
            }
            Kind::DirectSelectedUnsupportedStatement => {
                self.sourced(statement, index, |_, statement| {
                    lower_direct_selected_unsupported_statement_v1(builder, &statement).map(Some)
                })
            }
            Kind::RawCompatibility => drive_legacy_statement_v1(builder, self.port, statement),
            Kind::CatalogedNonMainStaticBox => {
                lower_cataloged_nonmain_static_box_v1(builder, self.port, &statement).map(Some)
            }
            Kind::StaticMainCompatibility => {
                lower_static_main_compatibility_v1(builder, self.port, &statement)
            }
            Kind::SyncBoxRejection => reject_sync_box_at_runtime_v1(&statement).map(Some),
            Kind::InstancePrefixCompatibility | Kind::NonPlainInstanceFullLifecycle => {
                complete_instance_declaration_v1(builder, &statement).map(Some)
            }
        }
    }
}
