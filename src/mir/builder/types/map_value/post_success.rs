//! Builder-free replay schedule for successful MapBox write observations.
//!
//! This module preserves existing receiver-keyed observation order without
//! owning map facts, LocalSSA, routing, or physical Call emission.

use crate::mir::{Callee, ValueId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MapWriteOperationV1 {
    Set,
    Delete,
    Clear,
}

/// One existing semantic MapBox write observation to replay after a receipt.
#[derive(Debug)]
pub(in crate::mir::builder) struct MapWriteObservationDescriptorV1 {
    callee: Callee,
    args: Box<[ValueId]>,
    receiver: ValueId,
    operation: MapWriteOperationV1,
}

impl MapWriteObservationDescriptorV1 {
    fn from_existing_call(callee: &Callee, args: &[ValueId]) -> Option<Self> {
        let Callee::Method {
            box_name,
            method,
            receiver: Some(receiver),
            ..
        } = callee
        else {
            return None;
        };
        if box_name != "MapBox" {
            return None;
        }

        let user_arg_count = args
            .strip_prefix(std::slice::from_ref(receiver))
            .unwrap_or(args)
            .len();
        let method_id = hakorune_runtime::boxes::MapMethodId::from_name_and_arity(method, user_arg_count)?;
        let operation = match method_id {
            hakorune_runtime::boxes::MapMethodId::Set => MapWriteOperationV1::Set,
            hakorune_runtime::boxes::MapMethodId::Delete => MapWriteOperationV1::Delete,
            hakorune_runtime::boxes::MapMethodId::Clear => MapWriteOperationV1::Clear,
            _ => return None,
        };

        Some(Self {
            callee: callee.clone(),
            args: args.into(),
            receiver: *receiver,
            operation,
        })
    }

    pub(in crate::mir::builder) fn callee(&self) -> &Callee {
        &self.callee
    }

    pub(in crate::mir::builder) fn args(&self) -> &[ValueId] {
        &self.args
    }

}

#[derive(Debug, Eq, PartialEq)]
pub(in crate::mir::builder) enum MapWriteReplayErrorV1 {
    UnsupportedDescriptor,
    OperationMismatch,
}

/// A non-Clone, single-receipt schedule of existing Map write observations.
///
/// The two physical Call receipt owners consume this only after successful
/// emission, then invoke the existing map-fact owner in the sealed order.
#[derive(Debug)]
pub(in crate::mir::builder) struct PreparedMapWriteReplayV1 {
    operation: MapWriteOperationV1,
    observations: Vec<MapWriteObservationDescriptorV1>,
}

impl PreparedMapWriteReplayV1 {
    /// Starts a replay only for an existing MapBox Set/Delete/Clear descriptor.
    pub(in crate::mir::builder) fn prepare(callee: &Callee, args: &[ValueId]) -> Option<Self> {
        let first = MapWriteObservationDescriptorV1::from_existing_call(callee, args)?;
        Some(Self {
            operation: first.operation,
            observations: vec![first],
        })
    }

    /// Adds a finalized/delegated receiver replay only when it changes the
    /// receiver identity and retains the same existing map-write operation.
    pub(in crate::mir::builder) fn append_if_distinct_receiver(
        &mut self,
        callee: &Callee,
        args: &[ValueId],
    ) -> Result<(), MapWriteReplayErrorV1> {
        let next = MapWriteObservationDescriptorV1::from_existing_call(callee, args)
            .ok_or(MapWriteReplayErrorV1::UnsupportedDescriptor)?;
        if next.operation != self.operation {
            return Err(MapWriteReplayErrorV1::OperationMismatch);
        }
        if self
            .observations
            .last()
            .is_some_and(|current| current.receiver == next.receiver)
        {
            return Ok(());
        }
        self.observations.push(next);
        Ok(())
    }

    /// Transfers the exact prevalidated schedule to the future receipt owner.
    pub(in crate::mir::builder) fn into_observations(
        self,
    ) -> Box<[MapWriteObservationDescriptorV1]> {
        self.observations.into_boxed_slice()
    }
}

#[cfg(test)]
mod tests {
    use super::{MapWriteReplayErrorV1, PreparedMapWriteReplayV1};
    use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
    use crate::mir::{Callee, ValueId};

    fn map_callee(method: &str, receiver: u32) -> Callee {
        Callee::Method {
            box_name: "MapBox".to_string(),
            method: method.to_string(),
            receiver: Some(ValueId::new(receiver)),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        }
    }

    fn receivers(replay: PreparedMapWriteReplayV1) -> Vec<ValueId> {
        replay
            .into_observations()
            .iter()
            .map(|descriptor| descriptor.receiver)
            .collect()
    }

    #[test]
    fn accepts_only_existing_map_write_surface() {
        for (method, args) in [
            ("set", vec![ValueId::new(2), ValueId::new(3)]),
            ("delete", vec![ValueId::new(2)]),
            ("remove", vec![ValueId::new(2)]),
            ("clear", vec![]),
        ] {
            assert!(PreparedMapWriteReplayV1::prepare(&map_callee(method, 1), &args).is_some());
        }

        assert!(
            PreparedMapWriteReplayV1::prepare(&map_callee("get", 1), &[ValueId::new(2)]).is_none()
        );
        assert!(PreparedMapWriteReplayV1::prepare(
            &Callee::Global(crate::mir::test_global_target("MapBox.set".to_string())),
            &[ValueId::new(2), ValueId::new(3)],
        )
        .is_none());
    }


    #[test]
    fn map_write_replay_preserves_distinct_receiver_order() {
        for (case_name, method, source_args, steps, expected) in [
            (
                "direct_unified_schedule_replays_source_then_distinct_final_receiver",
                "set",
                &[20, 30][..],
                &[(11, &[11, 21, 31][..])][..],
                vec![10, 11],
            ),
            (
                "delegated_schedule_preserves_source_then_materialized_then_final_receiver",
                "delete",
                &[20][..],
                &[(11, &[11, 21][..]), (12, &[12, 22][..])][..],
                vec![10, 11, 12],
            ),
        ] {
            println!("case: {case_name}");

            let source = map_callee(method, 10);
            let source_args: Vec<_> = source_args.iter().copied().map(ValueId::new).collect();
            let mut replay = PreparedMapWriteReplayV1::prepare(&source, &source_args).unwrap();
            for &(receiver, args) in steps {
                let args: Vec<_> = args.iter().copied().map(ValueId::new).collect();
                replay
                    .append_if_distinct_receiver(&map_callee(method, receiver), &args)
                    .unwrap();
            }
            assert_eq!(
                receivers(replay),
                expected.into_iter().map(ValueId::new).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn equal_receiver_deduplicates_but_a_different_operation_rejects() {
        let source = map_callee("clear", 10);
        let mut replay = PreparedMapWriteReplayV1::prepare(&source, &[]).unwrap();
        replay
            .append_if_distinct_receiver(&map_callee("clear", 10), &[ValueId::new(10)])
            .unwrap();
        assert_eq!(receivers(replay), vec![ValueId::new(10)]);

        let source = map_callee("set", 10);
        let mut replay =
            PreparedMapWriteReplayV1::prepare(&source, &[ValueId::new(20), ValueId::new(30)])
                .unwrap();
        assert_eq!(
            replay.append_if_distinct_receiver(
                &map_callee("delete", 11),
                &[ValueId::new(11), ValueId::new(21)],
            ),
            Err(MapWriteReplayErrorV1::OperationMismatch)
        );
    }
}
