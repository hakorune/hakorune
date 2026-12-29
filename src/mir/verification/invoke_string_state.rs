//! Affine String state with pairwise residence order at CFG joins.
use super::*;
use std::collections::BTreeSet;

use homes::{Homes, Kind, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Residence {
    Home(ValueId),
    Carrier(ValueId),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Live {
    pub(super) temporary: Vec<ValueId>,
    homes: Homes,
    pub(super) replacement: Option<(ValueId, ValueId)>,
    pub(super) hold: Option<ValueId>,
    pub(super) call_pending: Option<ValueId>,
}

pub(super) type Displacement = (Residence, ValueId);

impl Live {
    pub(super) fn has_home(&self, value: ValueId) -> bool {
        self.homes.index(Residence::Home(value)).is_some()
    }

    pub(super) fn contains(&self, value: &ValueId) -> bool {
        self.temporary.contains(value) || self.has_home(*value)
    }

    pub(super) fn install(&mut self, value: ValueId) {
        self.homes.push(Residence::Home(value), Kind::Owned);
    }

    pub(super) fn owns_only(&self, value: ValueId) -> bool {
        self.has_home(value)
            && !self
                .homes
                .names()
                .any(|home| home != Residence::Home(value) && self.homes.may_own(home))
    }

    pub(super) fn take_home(&mut self, value: ValueId) {
        self.homes.forget(Residence::Home(value));
    }

    fn due(&self, home: Residence, faulted: bool) -> bool {
        faulted || !matches!(home, Residence::Home(value) if Some(value) == self.hold)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.temporary.is_empty()
            && !self.homes.names().any(|home| self.homes.may_own(home))
            && self.replacement.is_none()
            && self.hold.is_none()
            && self.call_pending.is_none()
    }

    pub(super) fn join(&mut self, other: &Self, source: &TextSourceImage) -> Result<bool, ()> {
        if self.temporary != other.temporary
            || self.replacement != other.replacement
            || self.hold != other.hold
            || self.call_pending != other.call_pending
        {
            return Err(());
        }
        self.homes.join(&other.homes, source)
    }

    pub(super) fn descriptor_live(&self, value: ValueId, source: &TextSourceImage) -> bool {
        matches!(source.origin(value), Some(Origin::Slot(slot)) if self.homes.live(Residence::Carrier(slot)))
    }

    pub(super) fn end(
        &mut self,
        value: ValueId,
        faulted: bool,
        retained: &[ValueId],
        source: &TextSourceImage,
    ) -> Result<Option<Displacement>, ()> {
        if let Some(top) = self.temporary.last() {
            if *top != value {
                return Err(());
            }
            self.temporary.pop();
            if self
                .call_pending
                .is_some_and(|held| self.temporary.last() == Some(&held))
            {
                self.call_pending = None;
            }
            return Ok(None);
        }
        let home = Residence::Home(value);
        if !self.has_home(value) {
            return Err(());
        }
        if let Some((new, old)) = self.replacement {
            if !faulted {
                return self.displace(value, home, new, old).map(Some);
            }
            if value == new {
                self.replacement = None;
            }
        }
        let mut keep = Vec::new();
        if !faulted {
            for retained in retained {
                let retained = match source.origin(*retained) {
                    Some(Origin::Raw(raw)) if self.has_home(raw) => Residence::Home(raw),
                    Some(Origin::Slot(slot)) if self.homes.live(Residence::Carrier(slot)) => {
                        Residence::Carrier(slot)
                    }
                    Some(Origin::Static) => continue,
                    _ => return Err(()),
                };
                if retained == home {
                    return Err(());
                }
                keep.push(retained);
            }
        }
        if !self.due(home, faulted)
            || self.homes.newer_owned(home, |other| {
                self.due(other, faulted) && !keep.contains(&other)
            })
        {
            return Err(());
        }
        self.take_home(value);
        if self.hold == Some(value) {
            self.hold = None;
        }
        Ok(None)
    }

    pub(super) fn end_carrier(
        &mut self,
        value: ValueId,
        faulted: bool,
        source: &TextSourceImage,
    ) -> Result<Option<Displacement>, ()> {
        let Some(Origin::Slot(slot)) = source.origin(value) else {
            return Err(());
        };
        let home = Residence::Carrier(slot);
        if !self.homes.live(home) || !self.temporary.is_empty() {
            return Err(());
        }
        if let Some((new, old)) = self.replacement.filter(|_| !faulted) {
            return self.displace(value, home, new, old).map(Some);
        }
        if self
            .homes
            .newer_owned(home, |other| self.due(other, faulted))
        {
            return Err(());
        }
        self.homes.mark_ended(home);
        Ok(None)
    }

    fn displace(
        &mut self,
        value: ValueId,
        old_home: Residence,
        new: ValueId,
        old: ValueId,
    ) -> Result<Displacement, ()> {
        if value != old || !self.homes.newest_position(Residence::Home(new)) {
            return Err(());
        }
        self.replacement = None;
        self.homes.mark_ended(old_home);
        Ok((old_home, new))
    }

    pub(super) fn finish_displacement(&mut self, (old, new): Displacement, normal: bool) {
        if normal {
            self.homes.move_to_old_position(old, Residence::Home(new));
        } else if matches!(old, Residence::Home(_)) {
            self.homes.forget(old);
        }
    }

    pub(super) fn edge(
        &mut self,
        predecessor: BasicBlockId,
        target: BasicBlockId,
        source: &TextSourceImage,
    ) -> bool {
        let Some(transfers) = source.edges.get(&(predecessor, target)) else {
            return true;
        };
        // Inspect the whole edge in the unchanged predecessor state. Swaps of
        // two live positions are legal, a transfer from one position twice is not.
        let mut incoming = BTreeMap::new();
        let mut consumed = BTreeSet::new();
        for &(slot, value) in transfers {
            let destination = Residence::Carrier(slot);
            let old = match source.origin(value) {
                Some(Origin::Static) => None,
                Some(Origin::Raw(value)) if self.has_home(value) => Some(Residence::Home(value)),
                Some(Origin::Slot(slot)) if self.homes.live(Residence::Carrier(slot)) => {
                    Some(Residence::Carrier(slot))
                }
                _ => return false,
            };
            if old.is_some_and(|old| !consumed.insert(old))
                || incoming.insert(destination, old).is_some()
            {
                return false;
            }
        }
        if incoming
            .keys()
            .any(|&slot| !consumed.contains(&slot) && self.homes.may_live(slot))
        {
            return false;
        }
        let mut map: Vec<_> = self
            .homes
            .positions()
            .filter(|(name, _)| !consumed.contains(name) && !incoming.contains_key(name))
            .collect();
        for &(slot, _) in transfers {
            let destination = Residence::Carrier(slot);
            let position = match incoming[&destination] {
                Some(old) => {
                    Position::Existing(self.homes.index(old).expect("checked Phi input"), None)
                }
                None => Position::Fresh(Kind::Static),
            };
            map.push((destination, position));
        }
        self.homes.project(map);
        true
    }
}

mod homes {
    //! Pairwise Text residence facts. Each row is the projection of all paths on
    //! exactly two positions, including static positions and spent generations.
    use super::{Residence, TextSourceImage};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Kind {
        Absent,
        Static,
        Owned,
        Ended,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Order {
        Before,
        After,
        Unordered,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Pairs(u64);

    impl Pairs {
        const fn one(left: Kind, right: Kind, order: Order) -> Self {
            Self(1 << (left as u8 * 4 + right as u8 + order as u8 * 16))
        }

        const fn same(kind: Kind) -> Self {
            Self::one(kind, kind, Order::Unordered)
        }

        fn cases(self) -> impl Iterator<Item = (Kind, Kind, Order)> {
            let mut bits = self.0;
            std::iter::from_fn(move || {
                if bits == 0 {
                    return None;
                }
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                const KINDS: [Kind; 4] = [Kind::Absent, Kind::Static, Kind::Owned, Kind::Ended];
                const ORDERS: [Order; 3] = [Order::Before, Order::After, Order::Unordered];
                Some((KINDS[(bit / 4) % 4], KINDS[bit % 4], ORDERS[bit / 16]))
            })
        }

        fn with_kinds(self, left: Option<Kind>, right: Option<Kind>) -> Self {
            if left.is_none() && right.is_none() {
                return self;
            }
            self.cases()
                .fold(Self::default(), |mut result, (a, b, order)| {
                    result.0 |= Self::one(left.unwrap_or(a), right.unwrap_or(b), order).0;
                    result
                })
        }
    }

    #[derive(Clone, Copy)]
    pub(super) enum Position {
        Existing(usize, Option<Kind>),
        Fresh(Kind),
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub(super) struct Homes {
        names: Vec<Residence>,
        pairs: Vec<Pairs>,
    }

    impl Homes {
        pub(super) fn names(&self) -> impl Iterator<Item = Residence> + '_ {
            self.names.iter().copied()
        }

        pub(super) fn index(&self, name: Residence) -> Option<usize> {
            self.names.iter().position(|&other| other == name)
        }

        fn pair(&self, left: usize, right: usize) -> Pairs {
            self.pairs[left * self.names.len() + right]
        }

        fn kinds(&self, index: Option<usize>) -> Pairs {
            index.map_or(Pairs::same(Kind::Absent), |i| self.pair(i, i))
        }

        pub(super) fn live(&self, slot: Residence) -> bool {
            let bits = self.kinds(self.index(slot)).0;
            bits & !(Pairs::same(Kind::Static).0 | Pairs::same(Kind::Owned).0) == 0
        }

        pub(super) fn may_live(&self, slot: Residence) -> bool {
            let bits = self.kinds(self.index(slot)).0;
            bits & (Pairs::same(Kind::Static).0 | Pairs::same(Kind::Owned).0) != 0
        }

        pub(super) fn may_own(&self, name: Residence) -> bool {
            self.kinds(self.index(name)).0 & Pairs::same(Kind::Owned).0 != 0
        }

        pub(super) fn newest_position(&self, slot: Residence) -> bool {
            let Some(i) = self.index(slot) else {
                return false;
            };
            (0..self.names.len()).all(|j| self.pair(i, j).0 & 0xffff == 0)
        }

        pub(super) fn newer_owned(
            &self,
            slot: Residence,
            mut eligible: impl FnMut(Residence) -> bool,
        ) -> bool {
            let Some(i) = self.index(slot) else {
                return false;
            };
            let both_owned_before = Pairs::one(Kind::Owned, Kind::Owned, Order::Before).0;
            self.names()
                .enumerate()
                .any(|(j, name)| self.pair(i, j).0 & both_owned_before != 0 && eligible(name))
        }

        pub(super) fn push(&mut self, name: Residence, kind: Kind) {
            let mut map: Vec<_> = self.positions().collect();
            map.push((name, Position::Fresh(kind)));
            self.project(map);
        }

        pub(super) fn positions(&self) -> impl Iterator<Item = (Residence, Position)> + '_ {
            self.names()
                .enumerate()
                .map(|(i, name)| (name, Position::Existing(i, None)))
        }

        pub(super) fn forget(&mut self, name: Residence) {
            let map = self
                .positions()
                .filter(|&(other, _)| other != name)
                .collect();
            self.project(map);
        }

        pub(super) fn mark_ended(&mut self, name: Residence) {
            let i = self.index(name).expect("checked Text position");
            let size = self.names.len();
            for j in 0..size {
                let left = i * size + j;
                let right = j * size + i;
                self.pairs[left] = self.pairs[left].with_kinds(Some(Kind::Ended), None);
                self.pairs[right] = self.pairs[right].with_kinds(None, Some(Kind::Ended));
            }
        }

        pub(super) fn move_to_old_position(&mut self, old: Residence, new: Residence) {
            let index = self.index(old).expect("checked displaced Text position");
            let mut map: Vec<_> = self
                .positions()
                .filter(|&(name, _)| name != old && name != new)
                .collect();
            map.push((new, Position::Existing(index, Some(Kind::Owned))));
            self.project(map);
        }

        // Each new position reads one old position, or is a fresh entry after all
        // old positions. The projection of two new positions needs only the old
        // pair. Ended positions remain available until a replacement or Phi drops them.
        pub(super) fn project(&mut self, map: Vec<(Residence, Position)>) {
            let mut pairs = Vec::with_capacity(map.len() * map.len());
            for (i, &(_, left)) in map.iter().enumerate() {
                for (j, &(_, right)) in map.iter().enumerate() {
                    use Position::{Existing, Fresh};
                    let pair = match (left, right) {
                        (Existing(a, left), Existing(b, right)) => {
                            self.pair(a, b).with_kinds(left, right)
                        }
                        (Existing(a, kind), Fresh(right)) => self.fresh_pair(a, kind, right, true),
                        (Fresh(left), Existing(b, kind)) => self.fresh_pair(b, kind, left, false),
                        (Fresh(left), Fresh(right)) => Pairs::one(
                            left,
                            right,
                            match i.cmp(&j) {
                                std::cmp::Ordering::Less => Order::Before,
                                std::cmp::Ordering::Greater => Order::After,
                                std::cmp::Ordering::Equal => Order::Unordered,
                            },
                        ),
                    };
                    pairs.push(pair);
                }
            }
            self.names = map.into_iter().map(|(name, _)| name).collect();
            self.pairs = pairs;
        }

        fn fresh_pair(&self, index: usize, kind: Option<Kind>, fresh: Kind, old_first: bool) -> Pairs {
            let mut result = Pairs::default();
            for (before, _, _) in self.pair(index, index).cases() {
                let old = kind.unwrap_or(before);
                let order = if old == Kind::Absent {
                    Order::Unordered
                } else if old_first {
                    Order::Before
                } else {
                    Order::After
                };
                result.0 |= if old_first {
                    Pairs::one(old, fresh, order).0
                } else {
                    Pairs::one(fresh, old, order).0
                };
            }
            result
        }

        fn projected_pair(&self, left: Option<usize>, right: Option<usize>) -> Pairs {
            match (left, right) {
                (Some(i), Some(j)) => self.pair(i, j),
                _ => {
                    let mut result = Pairs::default();
                    for (a, _, _) in self.kinds(left).cases() {
                        for (b, _, _) in self.kinds(right).cases() {
                            result.0 |= Pairs::one(a, b, Order::Unordered).0;
                        }
                    }
                    result
                }
            }
        }

        pub(super) fn join(&mut self, other: &Self, source: &TextSourceImage) -> Result<bool, ()> {
            if self == other {
                return Ok(false);
            }
            let mut names = self.names.clone();
            names.extend(other.names().filter(|&name| self.index(name).is_none()));
            let mut indices = Vec::with_capacity(names.len());
            for &name in &names {
                let left = self.index(name);
                let right = other.index(name);
                match name {
                    Residence::Home(_) if left.is_none() || right.is_none() => return Err(()),
                    Residence::Carrier(slot) if !source.has_slot(slot) => return Err(()),
                    _ => (),
                }
                indices.push((name, left, right));
            }
            let mut pairs = Vec::with_capacity(names.len() * names.len());
            for &(a, i, j) in &indices {
                for &(b, k, l) in &indices {
                    let left = self.projected_pair(i, k);
                    let right = other.projected_pair(j, l);
                    if matches!((a, b), (Residence::Home(_), Residence::Home(_))) && left != right {
                        return Err(());
                    }
                    pairs.push(Pairs(left.0 | right.0));
                }
            }
            let changed = names != self.names || pairs != self.pairs;
            self.names = names;
            self.pairs = pairs;
            Ok(changed)
        }
    }
}
