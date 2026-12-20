//! Operations of the field-read rows: the original's questions, the one
//! registration of fresh rows at free sites, and Lower's borrow of a row
//! whose original it cannot rewrite.
use super::*;
use std::cell::{Ref, RefMut};

type NumericSourceV1 = Option<super::super::super::lexical_instance_call::ExpressionFieldSourceLoanV1>;

impl LocalFieldReadOriginalV1 {
    /// The same original: every coordinate, the same descriptor, and the same
    /// numeric source when one is retained.
    pub(in crate::mir::normal_callable_semantic_package) fn same_as(&self, other: &Self) -> bool {
        self.receiver_site == other.receiver_site
            && self.receiver == other.receiver
            && self.home == other.home
            && self.source == other.source
            && match (&self.numeric_source, &other.numeric_source) {
                (None, None) => true,
                (Some(left), Some(right)) => left.same_source(right),
                _ => false,
            }
    }
}

impl LocalFieldRead {
    /// A fresh row for one original: no alias local and no progress yet.
    pub(in crate::mir::normal_callable_semantic_package) fn pending(
        receiver_site: SourceExprSiteV1,
        receiver: BindingRefV1,
        home: BindingRefV1,
        source: Rc<LocalFieldReadSourceV1>,
        numeric_source: NumericSourceV1,
    ) -> Self {
        let original = LocalFieldReadOriginalV1 { receiver_site, receiver, home, source, numeric_source };
        Self { original, local: None, progress: LocalReadProgress::Pending }
    }

    fn is_fresh(&self) -> bool {
        self.local.is_none() && matches!(self.progress, LocalReadProgress::Pending)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn original(
        &self,
    ) -> &LocalFieldReadOriginalV1 {
        &self.original
    }

    pub(in crate::mir::normal_callable_semantic_package) fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.original.receiver_site
    }

    pub(in crate::mir::normal_callable_semantic_package) fn receiver(&self) -> BindingRefV1 {
        self.original.receiver
    }

    pub(in crate::mir::normal_callable_semantic_package) fn home(&self) -> BindingRefV1 {
        self.original.home
    }

    pub(in crate::mir::normal_callable_semantic_package) fn source(&self) -> &Rc<LocalFieldReadSourceV1> {
        &self.original.source
    }

    pub(in crate::mir::normal_callable_semantic_package) fn numeric_source(&self) -> &NumericSourceV1 {
        &self.original.numeric_source
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn set_numeric_source_for_test(
        &mut self,
        numeric_source: NumericSourceV1,
    ) -> NumericSourceV1 {
        std::mem::replace(&mut self.original.numeric_source, numeric_source)
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn replace_source_for_test(
        &mut self,
        source: Rc<LocalFieldReadSourceV1>,
    ) -> Rc<LocalFieldReadSourceV1> {
        std::mem::replace(&mut self.original.source, source)
    }
}

impl<R> SiteRowsV1<R> {
    /// Every registered row, read only.
    pub(in crate::mir::normal_callable_semantic_package) fn rows(
        &self,
    ) -> Ref<'_, BTreeMap<OwnedExprSiteV1, R>> {
        self.rows.borrow()
    }

    /// Lower's borrow of one row. The row type decides what changes: a local
    /// read's `local` and `progress`, an argument read's `progress`; never an
    /// original.
    pub(in crate::mir::normal_callable_semantic_package) fn row_mut(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Option<RefMut<'_, R>> {
        RefMut::filter_map(self.rows.borrow_mut(), |rows| rows.get_mut(site)).ok()
    }
}

impl LocalFieldReadTableV1 {
    /// Register fresh rows at free sites, all or none. The caller has matched
    /// every occupied site against its original already; a taken site or a
    /// row with progress is refused with the first such site and nothing is
    /// inserted.
    pub(in crate::mir::normal_callable_semantic_package) fn insert_new_v1(
        &self,
        rows: impl IntoIterator<Item = (OwnedExprSiteV1, LocalFieldRead)>,
    ) -> Result<(), OwnedExprSiteV1> {
        let rows: Vec<_> = rows.into_iter().collect();
        let mut table = self.rows.borrow_mut();
        let mut seen = std::collections::BTreeSet::new();
        for (site, row) in &rows {
            if table.contains_key(site) || !row.is_fresh() || !seen.insert(site) {
                return Err(site.clone());
            }
        }
        table.extend(rows);
        Ok(())
    }
}

#[cfg(test)]
impl LocalFieldReadTableV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn rows_mut_for_test(
        &self,
    ) -> RefMut<'_, BTreeMap<OwnedExprSiteV1, LocalFieldRead>> {
        self.rows.borrow_mut()
    }

    /// Run `check` while the row at `site` reads `replacement`, then put the
    /// row's own descriptor back.
    pub(in crate::mir::normal_callable_semantic_package) fn with_swapped_source_for_test<T>(
        &self,
        site: &OwnedExprSiteV1,
        replacement: Rc<LocalFieldReadSourceV1>,
        check: impl FnOnce() -> T,
    ) -> T {
        let swap = |source| {
            let mut rows = self.rows.borrow_mut();
            std::mem::replace(&mut rows.get_mut(site).unwrap().original.source, source)
        };
        let original = swap(replacement);
        let result = check();
        swap(original);
        result
    }
}

impl ArgumentFieldRead {
    /// A fresh argument read decided by the issuer: no progress yet.
    pub(in crate::mir::normal_callable_semantic_package) fn pending(
        receiver_site: SourceExprSiteV1,
        object: BindingRefV1,
        source: Rc<LocalFieldReadSourceV1>,
    ) -> Self {
        Self { receiver_site, object, source, progress: Progress::Pending }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.receiver_site
    }

    pub(in crate::mir::normal_callable_semantic_package) fn object(&self) -> BindingRefV1 {
        self.object
    }

    pub(in crate::mir::normal_callable_semantic_package) fn source(&self) -> &Rc<LocalFieldReadSourceV1> {
        &self.source
    }
}

impl ArgumentFieldReadTableV1 {
    /// The issuer's rows, all still pending.
    pub(in crate::mir::normal_callable_semantic_package) fn issue(
        rows: BTreeMap<OwnedExprSiteV1, ArgumentFieldRead>,
    ) -> Self {
        debug_assert!(rows.values().all(|row| matches!(row.progress, Progress::Pending)));
        Self { rows: RefCell::new(rows) }
    }

    /// Visit every row in site order, stopping at the first refusal; rows
    /// already visited keep their new progress, as before.
    pub(in crate::mir::normal_callable_semantic_package) fn try_for_each_row_mut<E>(
        &self,
        mut visit: impl FnMut(&OwnedExprSiteV1, &mut ArgumentFieldRead) -> Result<(), E>,
    ) -> Result<(), E> {
        for (site, row) in self.rows.borrow_mut().iter_mut() {
            visit(site, row)?;
        }
        Ok(())
    }
}
