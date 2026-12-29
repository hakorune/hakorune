//! Ephemeral source/finished correspondence for Text carrier lifetimes.
//! No source authority is recovered from MIR types or descriptor tags.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
#[cfg_attr(test, derive(Clone))]
pub(super) struct TextSourceImage {
    pub(super) slots: BTreeMap<ValueId, ValueId>,
    pub(super) edges: BTreeMap<(BasicBlockId, BasicBlockId), Vec<(ValueId, ValueId)>>,
    copies: BTreeMap<ValueId, ValueId>,
    literals: BTreeSet<ValueId>,
    aliases: Vec<(BasicBlockId, MirInstruction)>,
    operations: Vec<(BasicBlockId, MirInstruction)>,
    normal_retained: BTreeMap<BasicBlockId, (MirInstruction, Vec<ValueId>)>,
}
#[derive(Clone, Copy)]
pub(super) enum Origin {
    Static,
    Slot(ValueId),
    Raw(ValueId),
}
impl TextSourceImage {
    pub(super) fn is_alias(&self, value: ValueId) -> bool {
        self.slots.contains_key(&value)
            || self.copies.contains_key(&value)
            || self.literals.contains(&value)
    }
    pub(super) fn origin(&self, mut value: ValueId) -> Option<Origin> {
        let mut seen = BTreeSet::new();
        loop {
            if !seen.insert(value) {
                return None;
            }
            if let Some(slot) = self.slots.get(&value) {
                return Some(Origin::Slot(*slot));
            }
            if self.literals.contains(&value) {
                return Some(Origin::Static);
            }
            match self.copies.get(&value) {
                Some(source) => value = *source,
                None => return Some(Origin::Raw(value)),
            }
        }
    }
    pub(super) fn permits_alias(&self, block: BasicBlockId, row: &MirInstruction) -> bool {
        self.aliases
            .iter()
            .any(|(owner, original)| *owner == block && original == row)
    }
    pub(super) fn permits_operation(&self, block: BasicBlockId, row: &MirInstruction) -> bool {
        self.operations
            .iter()
            .any(|(owner, original)| *owner == block && original == row)
    }
    pub(super) fn retained_for(&self, block: BasicBlockId, row: &MirInstruction) -> &[ValueId] {
        self.normal_retained
            .get(&block)
            .filter(|(original, _)| original == row)
            .map_or(&[], |(_, values)| values.as_slice())
    }
    pub(super) fn has_slot(&self, slot: ValueId) -> bool {
        self.slots.values().any(|value| *value == slot)
    }
}

pub(super) fn images_for_module(
    module: &crate::mir::MirModule,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
) -> Result<BTreeMap<String, TextSourceImage>, String> {
    let mut images = BTreeMap::<String, TextSourceImage>::new();
    let Some(source) = root.and_then(|root| root.root_source()) else {
        return Ok(images);
    };
    source.visit_finished_text_carriers_v2(module, |function, view| {
        let image = images.entry(function.signature.name.clone()).or_default();
        for (phi, predecessor, incoming) in &view.edges {
            let MirInstruction::Phi { dst, .. } = &phi.1 else {
                return Err("string-owned-escape".into());
            };
            if image
                .slots
                .insert(*dst, view.slot)
                .is_some_and(|old| old != view.slot)
            {
                return Err("string-owned-escape".into());
            }
            let edge = image.edges.entry((*predecessor, phi.0)).or_default();
            if edge.iter().any(|(slot, _)| *slot == view.slot) {
                return Err("string-owned-escape".into());
            }
            edge.push((view.slot, *incoming));
            if !image.aliases.contains(phi) {
                image.aliases.push(phi.clone());
            }
        }
        for binding in &view.dependencies {
            match &binding.1 {
                MirInstruction::Copy { dst, src } => {
                    if image
                        .copies
                        .insert(*dst, *src)
                        .is_some_and(|old| old != *src)
                    {
                        return Err("string-owned-escape".into());
                    }
                    if !image.aliases.contains(binding) {
                        image.aliases.push(binding.clone());
                    }
                }
                MirInstruction::Const {
                    dst,
                    value: crate::mir::ConstValue::String(_),
                } => {
                    image.literals.insert(*dst);
                }
                _ => {}
            }
        }
        for (binding, value) in &view.normal_ends {
            let (original, values) = image
                .normal_retained
                .entry(binding.0)
                .or_insert_with(|| (binding.1.clone(), Vec::new()));
            if original != &binding.1 {
                return Err("string-owned-escape".into());
            }
            if !values.contains(value) {
                values.push(*value);
            }
        }
        for binding in &view.operations {
            if !image.operations.contains(binding) {
                image.operations.push(binding.clone());
            }
        }
        Ok(())
    })?;
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::instruction::FaultFrameMode;
    use crate::mir::{BasicBlock, ConstValue, EffectMask, MirType};

    #[test]
    fn text_read_occurrences_follow_the_supplied_carrier_image_and_actual_end() {
        for comparison in [false, true] {
            // Isolate the independent consumer with a supplied image. This does
            // not claim that source lowering admits new loop-carried Text shapes.
            let mut function = crate::mir::test_support::function(
                "carrier_read".into(),
                vec![],
                if comparison {
                        MirType::Bool
                    } else {
                        MirType::Integer
                    },
                EffectMask::CONTROL,
                BasicBlockId(0),
            );
            let mut entry = BasicBlock::new(BasicBlockId(0));
            entry.add_instruction(MirInstruction::FaultFrameEnter {
                dst: ValueId(0),
                mode: FaultFrameMode::RootOwned,
            });
            entry.set_terminator(MirInstruction::Invoke {
                operation: InvokeOperation::String(Op::Materialize {
                    value: Operand::StaticText { utf8: "abc".into() },
                }),
                fault_frame: ValueId(0),
                normal_landing: BasicBlockId(1),
                fault_landing: BasicBlockId(4),
            });
            function.add_block(entry);
            let mut acquired = BasicBlock::new(BasicBlockId(1));
            acquired.add_instruction(MirInstruction::InvokeNormalResult {
                dst: ValueId(2),
                invoke_block: BasicBlockId(0),
            });
            acquired.add_instruction(MirInstruction::StringResidenceInstall {
                value: ValueId(2),
                replaces: None,
                returning: false,
            });
            acquired.set_terminator(MirInstruction::Jump {
                target: BasicBlockId(2),
                edge_args: None,
            });
            function.add_block(acquired);
            let phi = MirInstruction::Phi {
                dst: ValueId(3),
                inputs: vec![(BasicBlockId(1), ValueId(2))],
                type_hint: None,
            };
            let copy = MirInstruction::Copy {
                dst: ValueId(5),
                src: ValueId(3),
            };
            let read = if comparison {
                MirInstruction::StringCompare {
                    dst: ValueId(6),
                    op: crate::mir::CompareOp::Eq,
                    left: Operand::TextOperand(ValueId(5)),
                    right: Operand::TextOperand(ValueId(5)),
                }
            } else {
                MirInstruction::StringIndexOf {
                    dst: ValueId(6),
                    value: Operand::TextOperand(ValueId(5)),
                    needle: Operand::TextOperand(ValueId(5)),
                }
            };
            let end = MirInstruction::Invoke {
                operation: InvokeOperation::String(Op::EndIfOwned { value: ValueId(3) }),
                fault_frame: ValueId(0),
                normal_landing: BasicBlockId(3),
                fault_landing: BasicBlockId(4),
            };
            let mut body = BasicBlock::new(BasicBlockId(2));
            for row in [&phi, &copy, &read] {
                body.add_instruction(row.clone());
            }
            body.set_terminator(end.clone());
            function.add_block(body);
            let mut normal = BasicBlock::new(BasicBlockId(3));
            normal.set_terminator(MirInstruction::Return {
                value: Some(ValueId(6)),
            });
            function.add_block(normal);
            let mut fault = BasicBlock::new(BasicBlockId(4));
            fault.set_terminator(MirInstruction::ReturnFault {
                fault_frame: ValueId(0),
            });
            function.add_block(fault);
            let mut image = TextSourceImage::default();
            image.slots.insert(ValueId(3), ValueId(3));
            image.copies.insert(ValueId(5), ValueId(3));
            image.edges.insert(
                (BasicBlockId(1), BasicBlockId(2)),
                vec![(ValueId(3), ValueId(2))],
            );
            image.aliases = vec![(BasicBlockId(2), phi), (BasicBlockId(2), copy)];
            image.operations = vec![(BasicBlockId(2), read.clone()), (BasicBlockId(2), end)];
            assert_eq!(
                read.used_values()
                    .iter()
                    .filter(|v| **v == ValueId(5))
                    .count(),
                2
            );
            assert!(super::super::lifetime::check(
                &crate::mir::verification::geometry::FunctionVerificationGeometry::new(&function),
                Some(&image)
            )
            .is_ok());
            for side in [0, 1] {
                let mut ended = function.clone();
                let mut image = image.clone();
                let mut read = read.clone();
                if let MirInstruction::StringIndexOf {
                    value: left,
                    needle: right,
                    ..
                }
                | MirInstruction::StringCompare { left, right, .. } = &mut read
                {
                    if side == 0 {
                        *right = Operand::StaticText { utf8: "a".into() };
                    } else {
                        *left = Operand::StaticText { utf8: "a".into() };
                    }
                }
                ended
                    .blocks
                    .get_mut(&BasicBlockId(2))
                    .unwrap()
                    .instructions
                    .pop();
                ended
                    .blocks
                    .get_mut(&BasicBlockId(3))
                    .unwrap()
                    .instructions
                    .push(read.clone());
                image
                    .operations
                    .retain(|(_, row)| row.text_read_operands_v1().is_none());
                image.operations.push((BasicBlockId(3), read));
                assert!(matches!(
                    super::super::lifetime::check(
                        &crate::mir::verification::geometry::FunctionVerificationGeometry::new(
                            &ended
                        ),
                        Some(&image)
                    ),
                    Err((_, "string-borrow-not-live", _))
                ));
            }
        }
    }

    #[test]
    fn check_static_text_loop_slot() {
        use crate::mir::verification::geometry::FunctionVerificationGeometry;
        let [entry, header, after, normal, fault, backedge, retry_normal, retry_fault] =
            [0, 1, 2, 3, 4, 5, 6, 7].map(BasicBlockId);
        let [frame, literal, carried, exited, repeat, result] = [0, 1, 2, 3, 4, 5].map(ValueId);
        let mut function = crate::mir::test_support::function(
            "static_text_loop_slot".into(), vec![MirType::Bool], MirType::Void,
            EffectMask::CONTROL, entry,
        );
        function.params = vec![repeat];
        let jump = |target| MirInstruction::Jump { target, edge_args: None };
        let ret = MirInstruction::Return { value: None };
        let ret_fault = MirInstruction::ReturnFault { fault_frame: frame };
        let end = |normal_landing, fault_landing| MirInstruction::Invoke {
            operation: InvokeOperation::String(Op::EndIfOwned { value: exited }),
            fault_frame: frame,
            normal_landing,
            fault_landing,
        };
        let phi = |dst, inputs| MirInstruction::Phi { dst, inputs, type_hint: Some(MirType::String) };
        let carried_phi = phi(carried, vec![(entry, literal), (backedge, carried)]);
        let exited_phi = phi(exited, vec![(header, carried)]);
        for (id, rows, terminal) in [
            (entry, vec![
                MirInstruction::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned },
                MirInstruction::Const { dst: literal, value: ConstValue::String("".into()) },
            ], jump(header)),
            (header, vec![carried_phi.clone()], MirInstruction::Branch {
                condition: repeat, then_bb: backedge, else_bb: after,
                then_edge_args: None, else_edge_args: None,
            }),
            (backedge, vec![], jump(header)),
            (after, vec![exited_phi.clone()], end(normal, fault)),
            (normal, vec![], ret.clone()),
            (fault, vec![], ret_fault.clone()),
        ] {
            let mut block = BasicBlock::new(id);
            for row in rows {
                block.add_instruction(row);
            }
            block.set_terminator(terminal);
            function.add_block(block);
        }
        function.update_cfg();
        let image = TextSourceImage {
            slots: BTreeMap::from([(carried, carried), (exited, carried)]),
            edges: BTreeMap::from([
                ((entry, header), vec![(carried, literal)]),
                ((backedge, header), vec![(carried, carried)]),
                ((header, after), vec![(carried, carried)]),
            ]),
            literals: BTreeSet::from([literal]),
            aliases: vec![(header, carried_phi), (after, exited_phi)],
            operations: vec![(after, end(normal, fault))],
            ..Default::default()
        };
        let check = |function: &crate::mir::MirFunction, image: &TextSourceImage| {
            super::super::lifetime::check(&FunctionVerificationGeometry::new(function), Some(image))
                .map_err(|(_, reason, _)| reason)
        };
        assert_eq!(check(&function, &image), Ok(()), "zero iterations and the unchanged backedge");

        for (attempted, on_normal) in [(normal, ret), (fault, ret_fault.clone())] {
            let mut duplicate = function.clone();
            let mut approvals = image.clone();
            let retry = end(retry_normal, retry_fault);
            duplicate.blocks.get_mut(&attempted).unwrap().set_terminator(retry.clone());
            approvals.operations.push((attempted, retry));
            for (landing, terminal) in [(retry_normal, on_normal), (retry_fault, ret_fault.clone())] {
                let mut block = BasicBlock::new(landing);
                block.set_terminator(terminal);
                duplicate.add_block(block);
            }
            duplicate.update_cfg();
            assert_eq!(check(&duplicate, &approvals), Err("string-end-order-or-not-live"), "second End from {attempted:?}");
        }

        let mut late_read = function.clone();
        let mut approvals = image.clone();
        let read = MirInstruction::StringLength { dst: result, value: Operand::TextOperand(exited) };
        late_read.blocks.get_mut(&normal).unwrap().add_instruction(read.clone());
        approvals.operations.push((normal, read));
        assert_eq!(check(&late_read, &approvals), Err("string-borrow-not-live"));

        let mut overwrite = function;
        let mut approvals = image;
        let new_phi = phi(carried, vec![(entry, literal), (backedge, literal)]);
        overwrite.blocks.get_mut(&header).unwrap().instructions[0] = new_phi.clone();
        approvals.aliases[0] = (header, new_phi);
        approvals.edges.insert((backedge, header), vec![(carried, literal)]);
        assert_eq!(check(&overwrite, &approvals), Err("string-lifetime-join"));
    }

    #[test]
    fn text_phi_transfers_are_affine() {
        let [entry, acquired, joined, normal, fault] = [0, 1, 2, 3, 4].map(BasicBlockId);
        let [frame, lit_a, lit_b, a, b, after_a, after_b, result] =
            [0, 1, 2, 3, 4, 5, 6, 7].map(ValueId);
        let check = |incoming: &[(ValueId, ValueId, ValueId)], old_use: Option<bool>| {
            let mut function = crate::mir::test_support::function(
                "text_phi_transfer".into(), vec![], MirType::Void, EffectMask::CONTROL, entry,
            );
            let mut image = TextSourceImage::default();
            let mut phis = |from, target, inputs: &[(ValueId, ValueId, ValueId)]| {
                inputs.iter().map(|&(dst, slot, value)| {
                    let row = MirInstruction::Phi { dst, inputs: vec![(from, value)], type_hint: Some(MirType::String) };
                    image.slots.insert(dst, slot);
                    image.edges.entry((from, target)).or_default().push((slot, value));
                    image.aliases.push((target, row.clone()));
                    row
                }).collect::<Vec<_>>()
            };
            let first = phis(entry, acquired, &[(a, a, lit_a), (b, b, lit_b)]);
            let second = phis(acquired, joined, incoming);
            image.literals.extend([lit_a, lit_b]);

            let mut normal_rows = Vec::new();
            let jump = |target| MirInstruction::Jump { target, edge_args: None };
            let ret = MirInstruction::Return { value: None };
            let mut joined_end = jump(normal);
            match old_use {
                Some(false) => {
                    let read = MirInstruction::StringLength { dst: result, value: Operand::TextOperand(a) };
                    image.operations.push((normal, read.clone()));
                    normal_rows.push(read);
                }
                Some(true) => {
                    joined_end = MirInstruction::Invoke {
                        operation: InvokeOperation::String(Op::EndIfOwned { value: a }),
                        fault_frame: frame, normal_landing: normal, fault_landing: fault,
                    };
                    image.operations.push((joined, joined_end.clone()));
                }
                None => {}
            }
            for (id, rows, terminal) in [
                (entry, vec![
                    MirInstruction::FaultFrameEnter { dst: frame, mode: FaultFrameMode::RootOwned },
                    MirInstruction::Const { dst: lit_a, value: ConstValue::String("a".into()) },
                    MirInstruction::Const { dst: lit_b, value: ConstValue::String("b".into()) },
                ], jump(acquired)),
                (acquired, first, jump(joined)),
                (joined, second, joined_end),
                (normal, normal_rows, ret),
                (fault, vec![], MirInstruction::ReturnFault { fault_frame: frame }),
            ] {
                let mut block = BasicBlock::new(id);
                for row in rows { block.add_instruction(row); }
                block.set_terminator(terminal);
                function.add_block(block);
            }
            function.update_cfg();
            let geometry = crate::mir::verification::geometry::FunctionVerificationGeometry::new(&function);
            super::super::lifetime::check(&geometry, Some(&image)).map_err(|(_, reason, _)| reason)
        };

        assert_eq!(check(&[(after_a, after_a, a)], None), Ok(()), "affine move");
        assert_eq!(check(&[(after_a, after_a, a)], Some(false)), Err("string-borrow-not-live"), "read after move");
        assert_eq!(check(&[(after_a, after_a, a)], Some(true)), Err("string-end-order-or-not-live"), "End after move");
        assert_eq!(
            check(&[(after_a, after_a, a), (after_b, after_b, a)], None),
            Err("string-lifetime-join"), "two destinations for the same input",
        );
        assert_eq!(check(&[(after_a, b, a)], None), Err("string-lifetime-join"), "overwrite a live destination");
        assert_eq!(check(&[(after_a, b, a), (after_b, a, b)], None), Ok(()), "simultaneous exchange");
    }

}
