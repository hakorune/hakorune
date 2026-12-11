//! Typed read-only imports retain their explicit binding and wire relations.
use super::error::LoopRecipeRejectReasonV1 as Reject;
use super::ids::*;
use super::schema_v2::*;
use super::typed_schema_v2::{LoopRecipeV2RejectReason, LoopRecipeVerifierV2};

fn recipe() -> LoopRecipeV2 {
    let root = LoopNodeKeyV1::new(0);
    let classes = [LoopValueClassV2::I64, LoopValueClassV2::Text];
    LoopRecipeV2 {
        read_only_inputs: Vec::new(),
        root_loop: root,
        loops: vec![LoopNodeV2 {
            key: root,
            parent: None,
            condition: LoopConditionV2::Predicate {
                block: LoopBlockKeyV1::new(0),
                value: LoopValueKeyV1::new(2),
            },
            body: LoopBlockKeyV1::new(1),
        }],
        blocks: (0..2)
            .map(|index| LoopRecipeBlockV2 {
                key: LoopBlockKeyV1::new(index),
                owner_loop: root,
                items: vec![],
            })
            .collect(),
        items: vec![],
        bindings: classes
            .iter()
            .enumerate()
            .map(|(index, class)| LoopRecipeBindingV2 {
                key: LoopBindingKeyV1::new(index as u32),
                label: "same".into(),
                class: *class,
            })
            .collect(),
        values: classes
            .into_iter()
            .chain([LoopValueClassV2::Bool])
            .enumerate()
            .map(|(index, class)| LoopRecipeValueV2 {
                key: LoopValueKeyV1::new(index as u32),
                class,
            })
            .collect(),
        inputs: (0..3).map(LoopValueKeyV1::new).collect(),
        carriers: classes
            .iter()
            .enumerate()
            .map(|(index, class)| LoopRecipeCarrierV2 {
                key: LoopCarrierKeyV1::new(index as u32),
                owner_loop: root,
                binding: LoopBindingKeyV1::new(index as u32),
                class: *class,
                entry_value: LoopValueKeyV1::new(index as u32),
            })
            .collect(),
        exits: vec![],
    }
}

/// Same collection fixture, with real readonly reads in Header and Body.
/// The imported values have explicit binding relations, never spare carriers.
fn recipe_with_readonly_inputs() -> LoopRecipeV2 {
    let mut input = recipe();
    for (binding, entry, class) in [
        (2, 3, LoopValueClassV2::Text), (3, 4, LoopValueClassV2::I64),
    ] {
        input.bindings.push(LoopRecipeBindingV2 {
            key: LoopBindingKeyV1::new(binding), label: "same".into(), class,
        });
        input.values.push(LoopRecipeValueV2 { key: LoopValueKeyV1::new(entry), class });
        input.inputs.push(LoopValueKeyV1::new(entry));
        input.read_only_inputs.push(LoopRecipeReadOnlyInputV2 {
            owner_loop: input.root_loop, binding: LoopBindingKeyV1::new(binding),
            class, entry_value: LoopValueKeyV1::new(entry),
        });
    }
    for (key, class) in [(5, LoopValueClassV2::I64), (6, LoopValueClassV2::Bool), (7, LoopValueClassV2::Text)] {
        input.values.push(LoopRecipeValueV2 { key: LoopValueKeyV1::new(key), class });
    }
    input.loops[0].condition = LoopConditionV2::Predicate {
        block: LoopBlockKeyV1::new(0), value: LoopValueKeyV1::new(6),
    };
    input.blocks[0].items = (0..2).map(LoopItemKeyV1::new).collect();
    input.blocks[1].items = vec![LoopItemKeyV1::new(2)];
    input.items = [
        LoopOperationV2::ReadBinding { binding: LoopBindingKeyV1::new(3), result: LoopValueKeyV1::new(5) },
        LoopOperationV2::CompareI64 { op: LoopCompareI64OpV2::Less, left: LoopValueKeyV1::new(0),
            right: LoopValueKeyV1::new(5), result: LoopValueKeyV1::new(6) },
        LoopOperationV2::ReadBinding { binding: LoopBindingKeyV1::new(2), result: LoopValueKeyV1::new(7) },
    ].into_iter().enumerate().map(|(index, operation)| LoopRecipeItemRowV2 {
        key: LoopItemKeyV1::new(index as u32), item: LoopRecipeItemV2::Operation { operation },
    }).collect();
    input
}

#[test]
fn readonly_text_and_integer_supply_explicit_bindings_in_header_and_body() {
    let input = recipe_with_readonly_inputs();
    let wire = serde_json::to_string(&input).unwrap();
    let decoded: LoopRecipeV2 = serde_json::from_str(&wire).unwrap();
    assert_eq!(decoded, input);
    let verified = LoopRecipeVerifierV2::verify(decoded).expect("typed immutable imports");
    assert_eq!(verified.as_recipe().carriers.len(), 2);
    assert_eq!(verified.as_recipe().read_only_inputs.len(), 2);
    for (removed, item) in [(0, 2), (1, 0)] {
        // An ordinary input supplies a value, while ReadBinding needs a relation.
        let mut missing = input.clone();
        let binding = missing.read_only_inputs.remove(removed).binding;
        assert_eq!(
            LoopRecipeVerifierV2::verify(missing).unwrap_err(),
            LoopRecipeV2RejectReason::BindingNotAvailable { item: LoopItemKeyV1::new(item), binding },
        );
    }
    // Existing V2 wires retain their exact empty-field representation.
    let empty = serde_json::to_string(&recipe()).unwrap();
    assert!(!empty.contains("read_only_inputs"));
    assert_eq!(serde_json::from_str::<LoopRecipeV2>(&empty).unwrap(), recipe());
}

#[test]
fn readonly_inputs_reject_drift_writes_and_implicit_carrier_permissions() {
    for case in 0..11 {
        let mut input = recipe_with_readonly_inputs();
        let expected = match case {
            0 => {
                input.read_only_inputs.push(input.read_only_inputs[0]);
                Reject::DuplicateReadOnlyInput { binding: LoopBindingKeyV1::new(2) }
            }
            1 => {
                input.read_only_inputs[1].entry_value = LoopValueKeyV1::new(3);
                Reject::DuplicateReadOnlyValue { value: LoopValueKeyV1::new(3) }
            }
            2 => {
                input.read_only_inputs[0].owner_loop = LoopNodeKeyV1::new(1);
                Reject::ReadOnlyInputNotRoot { binding: LoopBindingKeyV1::new(2) }
            }
            3 => {
                input.read_only_inputs[0].entry_value = LoopValueKeyV1::new(7);
                Reject::ReadOnlyInputNotDeclared { value: LoopValueKeyV1::new(7) }
            }
            4 => {
                input.read_only_inputs[0].binding = LoopBindingKeyV1::new(0);
                Reject::ReadOnlyInputCarrierOverlap { binding: LoopBindingKeyV1::new(0) }
            }
            5 => {
                input.read_only_inputs[0].entry_value = LoopValueKeyV1::new(0);
                Reject::ReadOnlyInputCarrierOverlap { binding: LoopBindingKeyV1::new(2) }
            }
            6 => {
                input.read_only_inputs[0].class = LoopValueClassV2::Bool;
                Reject::ValueClassMismatch { key: LoopValueKeyV1::new(3) }
            }
            7 => {
                input.read_only_inputs[0].entry_value = LoopValueKeyV1::new(4);
                Reject::ValueClassMismatch { key: LoopValueKeyV1::new(4) }
            }
            8 => {
                input.items.push(LoopRecipeItemRowV2 {
                    key: LoopItemKeyV1::new(3), item: LoopRecipeItemV2::Operation {
                        operation: LoopOperationV2::WriteBinding { binding: LoopBindingKeyV1::new(2), value: LoopValueKeyV1::new(7) },
                    },
                });
                input.blocks[1].items.push(LoopItemKeyV1::new(3));
                Reject::ReadOnlyInputWritten { binding: LoopBindingKeyV1::new(2) }
            }
            9 => {
                input.items[2].item = LoopRecipeItemV2::Operation {
                    operation: LoopOperationV2::ConstText { result: LoopValueKeyV1::new(7), value: "literal".into() },
                };
                Reject::ReadOnlyInputUnused { binding: LoopBindingKeyV1::new(2) }
            }
            10 => {
                input.read_only_inputs[0].binding = LoopBindingKeyV1::new(99);
                Reject::DanglingBinding { key: LoopBindingKeyV1::new(99) }
            }
            _ => unreachable!(),
        };
        assert_eq!(LoopRecipeVerifierV2::verify(input).unwrap_err(),
            LoopRecipeV2RejectReason::ReadOnlyInput(expected), "case {case}");
    }
}
