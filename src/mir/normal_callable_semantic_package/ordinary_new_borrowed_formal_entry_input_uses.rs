//! Close every original formal read while preserving its source identity.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    /// Source-use closure shared by the original Static and Instance input owners. Every original
    /// read is accounted for by a qualified purpose or an exact entry alias;
    /// physical entry/use correspondence remains a separate final obligation.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn checked_input_use_noting_missing_read_v1(
        &self,
        contract: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractDeclarationV1,
        note_missing_read: &mut impl FnMut(BindingRefV1, &SourceExprSiteV1),
    ) -> Result<Option<Rc<super::super::super::borrowed_formal_uses::OriginalFormalUseSourceV1>>, String> {
        let parameters: Vec<_> = contract.parameters.iter().map(|row|
            (row.ordinal, row.binding, row.kind.clone())).collect();
        let Some(structure) = self.borrowed_entry_structure_for_contract(contract.owner, &parameters)? else {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[entry-input-use] owner={:?} pending at structure", contract.owner);
            }
            return Ok(None);
        };
        self.checked_structure_input_use_v1(&structure, contract, note_missing_read)
    }

    /// The closure itself, over a structure the caller already selected.
    pub(super) fn checked_structure_input_use_v1(
        &self,
        structure: &BorrowedEntryStructureV1<'_>,
        contract: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractDeclarationV1,
        note_missing_read: &mut impl FnMut(BindingRefV1, &SourceExprSiteV1),
    ) -> Result<Option<Rc<super::super::super::borrowed_formal_uses::OriginalFormalUseSourceV1>>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
        macro_rules! input_use_pending {
            ($stage:literal) => { input_use_pending!($stage, None) };
            ($stage:literal, $pending:expr) => {{
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[entry-input-use] owner={:?} pending at {}", contract.owner, $stage);
                }
                return Ok($pending);
            }};
        }
        let uses = structure.source.original_formal_uses_v1(contract.owner)?;
        if !uses.matches_contract(contract) || uses.roots().keys().copied().collect::<BTreeSet<_>>()
            != structure.formals.iter().map(|(_, formal)| *formal).collect() {
            return Err(freeze("static-input/original-use-contract"));
        }
        if let EntryStructureEvidenceV1::OriginalInputs { uses: retained, .. } = &structure.evidence {
            if !Rc::ptr_eq(uses, retained) { return Err(freeze("static-input/original-use-identity")); }
        }
        // These remain explicit obligations until their own source/control
        // owners can lend a complete proof; no empty-use draft substitutes.
        if !uses.captures().is_empty() { input_use_pending!("captures") }
        let mut origins = uses.roots().clone();
        let tagged = matches!(structure.evidence, EntryStructureEvidenceV1::OriginalInputs { tagged: true, .. });
        let tagged_reads = self.checked_entry_source_reads_v1(
            structure.source, contract.owner, &structure.formals, uses, tagged,
        )?;
        let mut covered = BTreeSet::new();
        let flow = self.completion_for_owner(contract.owner).and_then(|completion| completion.cleanup().root_flow());
        for initializer in uses.initializers() {
            let Some(site) = initializer.initializer_site() else { continue };
            // A checked initializer projects a value, rather
            // than installing another borrowed handle alias. Its own frame
            // below accounts for the original entry read exactly once.
            if flow.is_some_and(|flow| flow.expression_plans().iter()
                .filter_map(|plan| plan.initializer_frame()).any(|frame|
                    frame.binding() == initializer.binding()
                        && (frame.is_i64() && frame.entry_reads().iter().any(|read|
                            read.requirement().node() == 0 && read.signed_only())
                            || frame.checks_text_destination_v1()
                                && matches!(frame.evaluation().references().get(&0),
                                    Some(Reference::DynamicEntry(read)) if read.requirement().read() == site)))) {
                continue;
            }
            let Some(binding) = uses.reads().find_map(|(at, reference)| match reference {
                ResolvedLexicalRefV1::Local(binding) if at == site => Some(*binding), _ => None,
            }) else { continue };
            if let Some(formal) = uses.initializer_entry_alias_v1(initializer, Some(binding))
                .map_err(|_| freeze("static-input/alias-source"))? {
                if origins.insert(initializer.binding(), formal).is_some()
                    || !covered.insert((site.clone(), binding)) {
                    return Err(freeze("static-input/alias-duplicate"));
                }
            }
        }
        // A formal forwarded as a call argument is accounted for by its own
        // forwarding proof, wherever that call sits.
        let mut forwarded = BTreeSet::new();
        for (site, reference) in uses.reads() {
            let ResolvedLexicalRefV1::Local(binding) = reference else { continue };
            if !origins.contains_key(binding) { continue; }
            let Some((source, formal)) = self.original_forwarded_read_v1(
                structure.source, uses, contract.owner, site)? else { continue };
            if source != *binding || origins.get(binding) != Some(&formal) {
                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
            }
            forwarded.insert((site.clone(), *binding));
        }
        let mut plans: Vec<_> = flow.into_iter().flat_map(|flow| flow.expression_plans()).collect();
        let loops: Vec<_> = plans.iter().filter_map(|plan| plan.loop_recipe_v2()).collect();
        let mut calls: Vec<_> = flow.into_iter().flat_map(|flow| flow.local_calls()).collect();
        for product in &loops {
            if product.source.source.owner() != contract.owner { return Err(freeze("static-input/qualified-use-identity")); }
            plans.extend(product.source.body_expressions.iter());
            for step in product.schedule().calls_v2() {
                if let crate::mir::loop_recipe_contract::SourceLoopScheduledStepV2::Call { observation, .. } = step {
                    if !calls.contains(&observation) { calls.push(observation); }
                }
            }
        }
        let mut assignments = BTreeSet::new();
        let mut evaluation_reads = BTreeSet::new();
        for plan in plans {
            if let Some(frame) = plan.rebind_frame() {
                let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { assignment }
                    = frame.source().root() else { return Err(freeze("static-input/qualified-use-identity")) };
                if origins.contains_key(&frame.target()) && !(tagged && frame.is_trivial_scalar_rebind_v1())
                    || !uses.assignments().iter().any(|(site, target)| site == assignment.target_site()
                        && *target == crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::BindingRebind(frame.target())) {
                    input_use_pending!("rebind-frame")
                }
                assignments.insert(assignment.target_site().clone());
            }
            if let Some(frame) = plan.field_write_frame().filter(|frame| frame.entry().is_some()) {
                use crate::mir::resolved_value_profile::expression_plan::{ExpressionPlanRootV1, ExpressionNodeSourceV1};
                let entry = frame.entry().expect("selected entry writer");
                let ExpressionPlanRootV1::Assignment { assignment } = frame.source().root()
                    else { return Err(freeze("static-input/qualified-use-identity")) };
                let Some(rhs) = plan.field_write_rhs() else { input_use_pending!("field-write-rhs") };
                if !rhs.is_consistent(frame.source()) || !Rc::ptr_eq(entry.source(), frame.source())
                    || frame.source().owner() != contract.owner || !uses.assignments().iter().any(|(site, target)|
                        site == assignment.target_site() && matches!(target,
                            crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::FieldWrite { receiver }
                                if receiver == entry.original().write().receiver_site()))
                    || !assignments.insert(assignment.target_site().clone()) {
                    return Err(freeze("static-input/qualified-use-identity"));
                }
                entry.recheck(self)?;
                let mut reads = vec![(entry.original().write().receiver_site(), entry.receiver())];
                let mut entry_reads = BTreeSet::new();
                // Text references/call inputs belong to the same common
                // evaluation closure below. Only the target receiver is extra.
                if rhs.evaluation().is_none() {
                    for (node, original) in frame.source().nodes().iter().enumerate() {
                        let binding = match original.source() {
                            ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding)) => {
                                if rhs.reference(node).is_none() && *binding != entry.receiver() { input_use_pending!("entry-write-reference") }
                                *binding
                            },
                            ExpressionNodeSourceV1::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::Me {
                                receiver: crate::mir::resolved_semantics::BodyMeReceiverV1::Lexical(binding), .. })
                                if *binding == entry.receiver() => *binding,
                            _ => continue,
                        };
                        if origins.contains_key(&binding) {
                            let Some(Reference::FiniteEntry { read, exclusion: None }) = rhs.reference_source(node)
                                else {
                                    if crate::config::env::builder_debug_enabled() {
                                        eprintln!("[entry-input-use] entry-write-finite-read node={node} binding={binding:?} reference={}",
                                            reference_kind_name(rhs.reference_source(node)));
                                    }
                                    input_use_pending!("entry-write-finite-read")
                                };
                            if !read.signed_only() || !read.requirement().corroborates_original_uses_v1(uses)
                                || origins.get(&binding) != Some(&read.requirement().formal().1) {
                                return Err(freeze("static-input/entry-read-source"));
                            }
                            entry_reads.insert((original.site().clone(), binding));
                        }
                        reads.push((original.site(), binding));
                    }
                }
                for (site, binding) in reads {
                    if origins.contains_key(&binding) && !entry_reads.contains(&(site.clone(), binding)) { input_use_pending!("entry-write-read-uncovered") }
                    if uses.reads().any(|(at, reference)| at == site && *reference == ResolvedLexicalRefV1::Local(binding))
                        && !covered.insert((site.clone(), binding)) {
                        return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                    }
                }
            }
        }
        self.cover_new_input_uses_v1(contract.owner, uses, &mut covered)?;
        self.cover_terminal_input_uses_v1(contract.owner, uses, &origins, &mut covered)?;
        let mut checked_join_reads = BTreeSet::new();
        if !self.visit_expression_evaluations_v1(contract.owner, &mut |evaluation| {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[entry-evaluation] owner={:?} order={:?} references={:?}", contract.owner, evaluation.ordered_nodes(),
                    evaluation.references().iter().map(|(node, reference)| (*node, std::mem::discriminant(reference), reference.binding())).collect::<Vec<_>>());
            }
            if evaluation.source().owner() != contract.owner || !evaluation.reference_coverage_is_exact() {
                return Err(freeze("static-input/qualified-use-identity"));
            }
            // A stored-Map element field read inside a condition or call argument
            // belongs to that expression's qualified field batch. Return
            // evaluations cover theirs in the terminal collector.
            if !matches!(evaluation.source().root(),
                crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement { .. }) {
                self.cover_expression_field_roots_v1(flow, evaluation, uses, &origins, &mut covered)?;
            }
            // Core owns only its exact transferred Me receiver. Account for
            // that original read here; key references keep their own proofs.
            for core in evaluation.cores().values() {
                let Some(field) = core.field_map() else { continue };
                if !core.matches_plan(evaluation.source(), core.node()) || origins.contains_key(&field.receiver()) {
                    return Err(freeze("static-input/qualified-use-identity"));
                }
                field.require_entry_source_v1(self)?;
                if !uses.reads().any(|(at, original)| at == field.receiver_site()
                    && *original == ResolvedLexicalRefV1::Local(field.receiver()))
                    || !covered.insert((field.receiver_site().clone(), field.receiver())) {
                    return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                }
            }
            for (&node, reference) in evaluation.references() {
                let site = evaluation.source().nodes()[node].site();
                let scalar_read = if let Reference::Scalar(
                    crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::Original(read),
                ) = reference {
                    Some(read)
                } else {
                    None
                };
                let current_sum = scalar_read.and_then(|read| self.borrowed_formal_ingress_v1()
                    .and_then(|source| source.lend_current_scalar_sum_v1(read)));
                let formal_domain_signed = origins.get(&reference.binding()).is_some_and(|formal|
                    self.has_checked_carrier_integer_entry_v1(structure.source, *formal)
                        || match &structure.evidence {
                            EntryStructureEvidenceV1::OriginalInputs { domains, .. } => domains
                                .get(formal).is_some_and(|sum| sum.signed_only()),
                            EntryStructureEvidenceV1::Uses(_) => structure.source
                                .lend_source_value_sum_v1(*formal).is_some_and(|sum| sum.signed_only()),
                        });
                let direct_formal = origins.get(&reference.binding()) == Some(&reference.binding());
                let original_scalar_read = scalar_read.is_some_and(|read|
                    read.read() == site && read.binding() == reference.binding());
                let scalar_obligation = matches!(reference,
                    Reference::Scalar(crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::Obligation { binding, .. })
                        if *binding == reference.binding());
                let source_scalar_entry = formal_domain_signed
                    && uses.reads().any(|(at, original)| at == site
                        && *original == ResolvedLexicalRefV1::Local(reference.binding()))
                    && ((direct_formal && (original_scalar_read || scalar_obligation))
                        || (original_scalar_read && current_sum.as_ref().is_some_and(|sum| sum.signed_only())));
                let checked_join = tagged && original_scalar_read
                    && scalar_read.is_some_and(|read| uses.corroborates_checked_join_read(read));
                if checked_join {
                    checked_join_reads.insert((site.clone(), reference.binding()));
                }
                let entry = reference.source_entry_requirement_v1();
                if let Some(entry) = entry {
                    if !entry.corroborates_original_uses_v1(uses)
                        || origins.get(&entry.binding()) != Some(&entry.formal().1) {
                        return Err(freeze("static-input/entry-read-source"));
                    }
                } else if origins.contains_key(&reference.binding()) && !source_scalar_entry && !checked_join
                    && !tagged_reads.contains(&(site.clone(), reference.binding()))
                    && !forwarded.contains(&(site.clone(), reference.binding()))
                    && !(tagged && original_scalar_read && uses.corroborates_non_entry_source_read_v1(
                        site, reference.binding(), &origins,
                        &|read| structure.source.read_consumed_by_scalar_core_v1(contract.owner, read),
                    )) {
                    input_use_pending!("evaluation-entry-reference", false)
                }
                // Nested call-argument evaluations may expose the same source
                // reference as their containing expression evaluation. The
                // source node is one read, so account for that identity once.
                if !evaluation_reads.insert((site.clone(), reference.binding())) {
                    continue;
                }
                let source_read = uses.reads().any(|(at, original)| at == site && *original == ResolvedLexicalRefV1::Local(reference.binding()));
                let unique_read = covered.insert((site.clone(), reference.binding()));
                if !source_read || !unique_read {
                    return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                }
            }
            Ok(true)
        })? { return Ok(None); }
        if let EntryStructureEvidenceV1::OriginalInputs { incoming, .. } = &structure.evidence {
            if uses.cover_exact_bool_static_return_reads_v1(contract.owner, contract.batch_slot,
                incoming, &origins, &mut covered)? == Some(false) { input_use_pending!("bool-static-return") }
        }
        let catalog = self.original_parameter_contracts.as_ref();
        for observation in calls {
            let original = self.original_input_use_call_v1(structure.source, catalog, observation.site())?;
            let Some(original) = original.as_ref() else {
                if self.cover_nonstatic_input_call_reads_v1(
                    contract.owner, observation, uses, &origins, &checked_join_reads, &mut covered,
                )? { continue; }
                input_use_pending!("original-call-source")
            };
            let target = original.as_loan()?;
            if target.call_site() != observation.site() { return Err(freeze("static-input/qualified-use-identity")); }
            let argument_sites = target.argument_sites();
            if argument_sites.len() != observation.arguments().len()
                || self.local_call_for_owner(contract.owner, observation.site().site()) != Some(observation) {
                return Err(freeze("static-input/qualified-use-identity"));
            }
            if let Some(instance) = original.instance() {
                // A stored Provider child is read through its parent `me.<field>`.
                let (binding, read_site) = match instance.stored_receiver() {
                    Some((parent, parent_site, _, _)) => (parent, parent_site),
                    None => (instance.receiver_binding()?, instance.receiver_site()),
                };
                if let Some(formal) = origins.get(&binding) {
                    if structure.evidence.original_object_receiver_v1(structure.source, contract.owner, instance)? != Some(*formal) {
                        input_use_pending!("instance-receiver-is-entry")
                    }
                }
                if uses.reads().any(|(site, reference)| site == read_site
                    && *reference == ResolvedLexicalRefV1::Local(binding)) {
                    covered.insert((read_site.clone(), binding));
                }
            }
            let scalar_reads = match original.instance() {
                Some(target) => super::super::super::borrowed_formal_actuals::source_instance_scalar_reads_v1(
                    self.borrowed_formal_source.as_ref().ok_or_else(|| freeze("borrowed-instance/source-unavailable"))?,
                    &self.borrowed_formal_actuals, catalog, target, self)?,
                None => Vec::new(),
            };
            for (argument, site) in observation.arguments().iter().zip(argument_sites) {
                use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1 as Argument;
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[entry-input-use] call={:?} argument site={site:?} kind={:?}", observation.site(), std::mem::discriminant(argument));
                }
                if forwarded.iter().any(|(at, _)| at == site) { continue; }
                // A stored-Map element field actual reads its holder Local at the
                // argument's Receiver child; the same original get owns that read.
                if let Argument::BorrowedActual { ordinal, site: actual } = argument {
                    if actual == site && structure.source.original_map_field_actual_request_v1(observation.site(), *ordinal, site)? {
                        use crate::mir::resolved_semantics::{SourcePathSegmentV1, SourcePathV1};
                        let receiver = SourcePathV1::from_node(site.node()).child(SourcePathSegmentV1::Receiver).expr();
                        let holder = uses.reads().find_map(|(at, reference)| match reference {
                            ResolvedLexicalRefV1::Local(binding) if *at == receiver => Some(*binding),
                            _ => None,
                        });
                        let Some(holder) = holder else { input_use_pending!("map-field-actual-holder") };
                        if origins.contains_key(&holder) { input_use_pending!("map-field-actual-holder-is-entry") }
                        covered.insert((receiver, holder));
                        continue;
                    }
                }
                let binding = match argument {
                    Argument::Scalar(binding) => Some(*binding),
                    Argument::BorrowedActual { site: actual, .. } if actual == site => scalar_reads.iter()
                        .find(|(read, _, _)| read == site).map(|(_, binding, _)| *binding),
                    _ => None,
                };
                if let Some(binding) = binding {
                    if origins.contains_key(&binding)
                        && !checked_join_reads.contains(&(site.clone(), binding))
                    {
                        input_use_pending!("call-argument-is-entry")
                    }
                    if !uses.reads().any(|(at, reference)| at == site && *reference == ResolvedLexicalRefV1::Local(binding)) {
                        return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                    }
                    covered.insert((site.clone(), binding));
                }
            }
        }
        // Original New/Return identity can close its read census before the
        // ownership walk publishes terminals. Home/cleanup stay with that walk.
        if let Some((selected, _)) = self.original_instance_input_issuance.get() {
            if let Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) = selected.key_for_batch_slot(contract.batch_slot) {
                if self.callable_result_classes.outcomes(key).is_some() {
                    for root in self.callable_result_classes.checked_original_source_roots_v1(key, contract.owner).map_err(freeze)? {
                        if let Some(binding) = uses.local_construction_return_read_v1(root) {
                            if origins.contains_key(&binding) || !covered.insert((root.site().site().clone(), binding)) {
                                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                            }
                        }
                    }
                }
            }
        }
        // Retained scalar terminals own exact Return reads, including Loop After.
        for terminal in self.terminal_relations_for_owner(contract.owner) {
            if let crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1::Value(row) = terminal {
                if let crate::mir::resolved_semantics::home_new_prefix::TerminalReturnedSourceV1::TextResidence { binding, acquisition } = row.returned() {
                    if !uses.corroborates_text_residence_return_v1(row) || origins.contains_key(binding) {
                        input_use_pending!("text-return-origin")
                    }
                    let Some(Ok(exit)) = flow.and_then(|flow| flow.exit_row(row.return_site())) else { input_use_pending!("text-return-cleanup") };
                    if exit.homes().iter().filter(|home| home.binding() == acquisition.binding()).count() != 1
                        || !exit.homes().contains(&crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Text(acquisition.clone()))
                        || !covered.insert((row.value_site().clone(), *binding)) {
                        return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                    }
                }
            }
            if let crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1::Scalar(row) = terminal {
                // The same evaluation's references were covered above, including LoopAfter.
                if row.evaluation().is_some() { continue; }
                for (site, reference) in uses.reads().filter(|(site, _)| *site == row.value_site()) {
                    let ResolvedLexicalRefV1::Local(binding) = reference else { input_use_pending!("terminal-nonlocal-reference") };
                    if let Some(original) = row.entry_read() {
                        let required = original.requirement();
                        if !original.signed_only() || !required.corroborates_original_uses_v1(uses)
                            || required.read() != site || required.binding() != *binding
                            || origins.get(binding) != Some(&required.formal().1) {
                            return Err(freeze("static-input/entry-read-source"));
                        }
                    } else if origins.contains_key(binding) { input_use_pending!("terminal-entry-without-read") }
                    covered.insert((site.clone(), *binding));
                }
            }
        }
        // Coverage is owed only where a borrowed value can arrive: a read in
        // this subtree that the original flow cannot separate from every input.
        let reached = |root: &crate::mir::resolved_semantics::SourceExprSiteV1| uses.reads().any(|(at, reference)| {
            at.node().segments().starts_with(root.node().segments()) && match reference {
                ResolvedLexicalRefV1::Local(binding) => origins.contains_key(binding)
                    || !uses.corroborates_non_entry_source_read_v1(at, *binding, &origins,
                        &|read| structure.source.read_consumed_by_scalar_core_v1(contract.owner, read)),
                _ => true,
            }
        });
        let value_reached = |target_site: &crate::mir::resolved_semantics::SourceExprSiteV1| crate::mir::resolved_semantics::assignment_value_sibling_v1(target_site)
            .is_none_or(|value| reached(&value));
        let owed = |target_site: &crate::mir::resolved_semantics::SourceExprSiteV1,
                    target: &crate::mir::resolved_semantics::ResolvedAssignmentTargetV1| {
            use crate::mir::resolved_semantics::ResolvedAssignmentTargetV1 as Target;
            match target {
                Target::UpvarRebind(_) => true,
                // The overwritten value may come from any definition of the binding.
                Target::BindingRebind(binding) => origins.contains_key(binding)
                    || uses.initializers().any(|row| row.binding() == *binding
                        && row.initializer_site().is_some_and(|site| reached(site)))
                    || uses.assignments().iter().any(|(site, other)| other == target && value_reached(site)),
                Target::FieldWrite { .. } | Target::IndexWrite { .. } =>
                    reached(target_site) || value_reached(target_site),
            }
        };
        if uses.assignments().iter().any(|(site, target)| !assignments.contains(site) && owed(site, target)) {
            if crate::config::env::builder_debug_enabled() {
                let missing: Vec<_> = uses.assignments().iter()
                    .filter(|(site, target)| !assignments.contains(*site) && owed(site, target)).collect();
                eprintln!("[input-use] owner={:?} missing-assignments={missing:?}", contract.owner);
            }
            input_use_pending!("assignments")
        }
        if let Some(draft) = structure
            .source
            .definitions
            .get(&contract.owner)
            .or_else(|| structure.source.source_only_definitions.get(&contract.owner))
        {
            use crate::mir::resolved_semantics::SourcePathSegmentV1;
            for row in &draft.uses {
                let super::super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1::LoopConditionOperand {
                    loop_site,
                    binary,
                } = &row.kind
                else {
                    continue;
                };
                let loop_path = loop_site.node().segments();
                let binary_path = binary.site().node().segments();
                let read_path = row.site.site().node().segments();
                let exact_condition = binary.owner() == contract.owner
                    && row.site.owner() == contract.owner
                    && row.binding.owner() == contract.owner
                    && row.formal.owner() == contract.owner
                    && origins.get(&row.binding) == Some(&row.formal)
                    && structure
                        .source
                        .source_value_sum_v1(row.formal)
                        .is_some_and(|sum| sum.signed_only())
                    && binary_path.len() == loop_path.len() + 1
                    && binary_path.starts_with(loop_path)
                    && matches!(binary_path.last(), Some(SourcePathSegmentV1::LoopCondition))
                    && read_path.starts_with(binary_path)
                    && uses
                        .reads()
                        .filter(|(site, reference)| {
                            *site == row.site.site()
                                && **reference
                                    == ResolvedLexicalRefV1::Local(row.binding)
                        })
                        .count()
                        == 1;
                if !exact_condition {
                    return Err(freeze("static-input/loop-condition-use-source"));
                }
                covered.insert((row.site.site().clone(), row.binding));
            }
        }
        for (site, reference) in uses.reads() {
            let ResolvedLexicalRefV1::Local(binding) = reference else {
                input_use_pending!("missing-nonlocal-read")
            };
            if covered.contains(&(site.clone(), *binding)) || tagged_reads.contains(&(site.clone(), *binding))
                || forwarded.contains(&(site.clone(), *binding)) {
                continue;
            }
            if let Some(formal) = origins.get(binding).filter(|_| {
                !tagged || uses.tagged_entry_at_v1(site).is_some()
            }) {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[entry-input-use] uncovered entry read site={site:?} binding={binding:?}");
                }
                note_missing_read(*formal, site);
                input_use_pending!("missing-read-source")
            }
            if !uses.corroborates_non_entry_source_read_v1(site, *binding, &origins,
                &|read| structure.source.read_consumed_by_scalar_core_v1(contract.owner, read)) {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[entry-input-use] uncorroborated non-entry read site={site:?} binding={binding:?}");
                }
                input_use_pending!("missing-read-source")
            }
            covered.insert((site.clone(), *binding));
        }
        Ok(Some(Rc::clone(uses)))
    }
}

/// Default-off diagnostic: the variant of a checked expression reference.
fn reference_kind_name(
    reference: Option<&crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1>,
) -> &'static str {
    use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
    match reference {
        None => "none",
        Some(Reference::Alias(_)) => "Alias",
        Some(Reference::NullableResult(_)) => "NullableResult",
        Some(Reference::DynamicInvocationResult(_)) => "DynamicInvocationResult",
        Some(Reference::StaticText(_)) => "StaticText",
        Some(Reference::Residence(_)) => "Residence",
        Some(Reference::LoopText(_)) => "LoopText",
        Some(Reference::ArgumentEntry(_)) => "ArgumentEntry",
        Some(Reference::DynamicEntry(_)) => "DynamicEntry",
        Some(Reference::LoopDynamic(_)) => "LoopDynamic",
        Some(Reference::FiniteEntry { exclusion: Some(_), .. }) => "FiniteEntry+exclusion",
        Some(Reference::FiniteEntry { .. }) => "FiniteEntry",
        Some(Reference::Scalar(_)) => "Scalar",
        Some(Reference::Direct(_)) => "Direct",
        Some(Reference::FloatLocal(_)) => "FloatLocal",
    }
}
