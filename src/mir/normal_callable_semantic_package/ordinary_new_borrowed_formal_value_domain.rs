//! One incoming/Forward fixed point, projected to object and integer agreements.
//! Integer agreement is source evidence, never a physical payload projection.
use super::*;
use crate::mir::resolved_semantics::{
    ResolvedAssignmentTargetV1, ResolvedLexicalRefV1, SourceBindingSiteV1,
};

enum FormalDomainV1 {
    Integer,
    Object(BorrowedFormalObjectViewV1),
}

pub(super) fn resolve_formal_domains_v1(
    seeds: &BTreeMap<BindingRefV1, Vec<FormalActualSeedV1>>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    constructors: &crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1,
) -> (
    BTreeMap<BindingRefV1, BorrowedFormalObjectViewV1>,
    BTreeSet<BindingRefV1>,
) {
    // None is a final refusal. Pending Forward never proves a domain.
    let mut resolved: BTreeMap<BindingRefV1, Option<FormalDomainV1>> = BTreeMap::new();
    loop {
        let mut progressed = false;
        for (formal, rows) in seeds {
            if resolved.contains_key(formal) {
                continue;
            }
            let mut class: Option<Box<str>> = None;
            let mut integer = false;
            let mut null = false;
            let mut blocked = false;
            let mut declined = false;
            let mut pending: Vec<_> = rows.iter().collect();
            while let Some(seed) = pending.pop() {
                match seed {
                    FormalActualSeedV1::All(constraints) => pending.extend(constraints.iter()),
                    FormalActualSeedV1::Null => null = true,
                    FormalActualSeedV1::Integer => integer = true,
                    FormalActualSeedV1::Class(name) => {
                        declined |= class.as_ref().is_some_and(|prev| prev != name);
                        class = class.or_else(|| Some(name.clone()));
                    }
                    FormalActualSeedV1::Forward(origin) => match resolved.get(origin) {
                        None => blocked = true,
                        Some(None) => declined = true,
                        Some(Some(FormalDomainV1::Integer)) => integer = true,
                        Some(Some(FormalDomainV1::Object(view))) => {
                            declined |= class.as_ref().is_some_and(|prev| *prev != view.class);
                            class = class.or_else(|| Some(view.class.clone()));
                        }
                    },
                    FormalActualSeedV1::ForwardIntegerOnly(origin) => match resolved.get(origin) {
                        None => blocked = true,
                        Some(Some(FormalDomainV1::Integer)) => integer = true,
                        Some(_) => declined = true,
                    },
                    FormalActualSeedV1::Conflict => declined = true,
                }
            }
            declined |= integer && (null || class.is_some());
            if declined {
                resolved.insert(*formal, None);
                progressed = true;
            } else if !blocked {
                let domain = if integer {
                    Some(FormalDomainV1::Integer)
                } else {
                    class
                        .and_then(|name| object_view_for(batch, constructors, &name))
                        .map(FormalDomainV1::Object)
                };
                resolved.insert(*formal, domain);
                progressed = true;
            }
        }
        if !progressed {
            for formal in seeds.keys() {
                resolved.entry(*formal).or_insert(None);
            }
            break;
        }
    }
    let mut objects = BTreeMap::new();
    let mut integers = BTreeSet::new();
    for (formal, domain) in resolved {
        match domain {
            Some(FormalDomainV1::Integer) => {
                integers.insert(formal);
            }
            Some(FormalDomainV1::Object(view)) => {
                objects.insert(formal, view);
            }
            None => {}
        }
    }
    (objects, integers)
}

/// Direct declared Integer-lane parameter evidence only, including exact usize.
/// This is not an i64 Return/range grant; no scalar-local alias inference.
pub(super) fn declared_integer_seed_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    binding: BindingRefV1,
) -> bool {
    let mut owners = contracts.for_owner(input.owner());
    let Some(contract) = owners.next() else {
        return false;
    };
    let function = input.core();
    let mut formals = contract
        .parameters
        .iter()
        .filter(|row| row.binding == binding);
    let Some(formal) = formals.next() else {
        return false;
    };
    if owners.next().is_some() || formals.next().is_some()
        || function.owner() != input.owner() || binding.owner() != input.owner()
        || contract.parameters.get(formal.ordinal as usize).is_none_or(|row| row.binding != binding)
        || !matches!(&formal.kind, CallableParameterContractKindV1::ExactTrivial(abi) if abi.mir_type() == crate::mir::MirType::Integer)
        || function.declaration_binding(&SourceBindingSiteV1::Parameter { index: formal.ordinal }) != Some(binding)
        || function.assignment_targets().any(|(_, target)| matches!(target, ResolvedAssignmentTargetV1::BindingRebind(actual) if *actual == binding))
    { return false }
    for (_, owner) in input.forest().semantic_owners() {
        if owner.assignment_targets().any(|(_, target)| matches!(target, ResolvedAssignmentTargetV1::UpvarRebind(upvar) if upvar.source() == binding))
            || owner.variable_refs().any(|(_, reference)| matches!(reference, ResolvedLexicalRefV1::Upvar(upvar) if upvar.source() == binding))
        { return false }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::builder::SelectedNormalCallableKeyV1;
    use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog;

    fn domain_package(
        main: &str,
        probe: &str,
    ) -> crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1 {
        issue_with_brand_catalog(&format!(
            "box Token {{}} box Transport {{ probe(p) {{ {probe} }} sink(q) {{ return 0 }} }} static box Main {{ main() {{ {main} }} }}"
        )).unwrap()
    }

    fn formal(
        package: &crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1,
        selector: &str,
    ) -> BindingRefV1 {
        let key = SelectedNormalCallableKeyV1::Cataloged(
            CanonicalSameModuleCallableKeyV1::instance_box_method("Transport", selector, 1),
        );
        let slot = package.selected.batch_slot(&key).unwrap();
        package
            .parameter_contracts.for_batch_slot(slot).next()
            .unwrap()
            .parameters[0]
            .binding
    }

    #[test]
    fn shared_incoming_domain_proves_literal_and_forwarded_integer_without_object_view() {
        for actual in ["7", "-7", "0"] {
            let package = domain_package(
                &format!("local recv = new Transport() local out = recv.probe({actual}) return 0"),
                "local alias = p local recv = new Transport() local out = recv.sink(alias) return 0",
            );
            let ingress = package
                .ordinary_new_claim_ledger
                .borrowed_formal_source
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap();
            for selector in ["probe", "sink"] {
                let binding = formal(&package, selector);
                assert!(
                    selected_integer_agreement(&package, ingress, binding),
                    "{selector}: {actual}"
                );
                assert!(ingress.formal_object_view(binding).is_none());
            }
        }
        // Birth source agreement includes every original New, even an
        // unselected direct local, nested closure, Return or constructor body.
        for (main, other, expected) in [
            ("local p = new Page(8)", "", true),
            ("local p = new Page(8) local bad = new Page(true)", "", false),
            ("local p = new Page(8) local bad = new Page(null)", "", false),
            ("local p = new Page(8) local make = fn() { return new Page(true) }", "", false),
            ("local p = new Page(8)", "static box Extra { make() { return new Page(true) } }", false),
            ("local p = new Page(8)", "box Extra { init() { local bad = new Page(true) } }", false),
            ("", "", false),
            ("local p = new Parent(8)", "box Parent { birth(capacity) { local p = new Page(capacity) } }", true),
            ("local p = new Parent(8)", "box Parent { birth(capacity) { capacity = true local p = new Page(capacity) } }", false),
            ("local p = new Parent(8)", "box Parent { birth(capacity) { local change = fn() { capacity = true return 0 } local p = new Page(capacity) } }", false),
            ("", "box Parent { birth(capacity) { local again = new Parent(capacity) local p = new Page(capacity) } }", false),
        ] {
            let source = format!("box Page {{ value: i64 birth(capacity: usize) {{ me.value = capacity }} }}
                {other} static box Main {{ main() {{ {main} return 0 }} }}");
            let package = issue_with_brand_catalog(&source).expect("original New source package");
            let ingress = package.ordinary_new_claim_ledger.borrowed_formal_source.as_ref().unwrap()
                .as_ref().expect("source New formal domain");
            let ctor = package.instance_constructors.rows().iter().find(|row| row.box_name() == "Page").unwrap();
            let capacity = ctor.formal_contracts()[0].binding();
            assert_eq!(ingress.source_value_sum_v1(capacity).is_some_and(|sum|
                sum.alternatives() == &BTreeSet::from([SourceValueAlternativeV1::SignedI64])), expected,
                "SAME New census must retain nested, hidden and empty participants: {main}/{other}");
            assert!(!selected_integer_agreement(&package, ingress, capacity), "source New proof grants no selected borrowed transport");
        }
        for scalar in ["i64", "usize"] {
            let package = issue_with_brand_catalog(&format!(
                "box Page {{ value: i64 birth(capacity) {{ me.value = capacity }} read() {{ return me.value }} }}
                 static box Main {{ make(size: {scalar}) {{ return new Page(size) }} main() {{ return 0 }} }}"
            )).unwrap();
            let ingress = package.ordinary_new_claim_ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap();
            let ctor = package.instance_constructors.rows().iter().find(|row| row.box_name() == "Page").unwrap();
            let capacity = ctor.formal_contracts()[0].binding();
            assert_eq!(ingress.source_value_sum_v1(capacity).unwrap().alternatives(),
                &BTreeSet::from([if scalar == "i64" { SourceValueAlternativeV1::SignedI64 } else { SourceValueAlternativeV1::Other }]),
                "declared source ABI is not a signed-i64 guess: {scalar}");
            let owner = package.parameter_contracts.iter().find(|row|
                matches!(package.selected.key_for_batch_slot(row.batch_slot),
                    Some(SelectedNormalCallableKeyV1::Cataloged(key)) if key.name() == "read")).unwrap().owner;
            assert_eq!(package.ordinary_new_claim_ledger.borrowed_i64_results.get(&owner).is_some_and(|row| row.is_ok()), scalar == "i64",
                "Birth preserves exact actual kind: {scalar}");
        }
    }

    #[test]
    fn shared_incoming_domain_refuses_mixed_null_bool_object_and_unproved_local() {
        for tail in [
            "local b = recv.probe(null)",
            "local b = recv.probe(true)",
            "local token = new Token() local b = recv.probe(token)",
            "local n = 8 local b = recv.probe(n)",
        ] {
            let package = domain_package(
                &format!("local recv = new Transport() local a = recv.probe(7) {tail} return 0"),
                "return 0",
            );
            let ingress = package
                .ordinary_new_claim_ledger
                .borrowed_formal_source
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap();
            let binding = formal(&package, "probe");
            assert!(!selected_integer_agreement(&package, ingress, binding), "{tail}");
            assert!(ingress.formal_object_view(binding).is_none(), "{tail}");
            assert_eq!(
                ingress
                    .incoming
                    .iter()
                    .filter(|row| row.callee == binding.owner())
                    .count(),
                2,
                "never omit the conflicting original caller"
            );
        }
        for (actual, expected) in [("8", true), ("true", false), ("null", false), ("new Token()", false)] {
            for change in 0..3 {
                let mut package = issue_with_brand_catalog(&format!(
                    "box Token {{}} box Leaf {{ flag: i64 birth() {{ me.flag = 0 }} read(p) {{ return 0 }} }}
                     box Parent {{ leaf: Leaf birth() {{ me.leaf = new Leaf() }}
                         first() {{ return me.leaf.read(7) }} second() {{ return me.leaf.read({actual}) }} }}
                     static box Main {{ main() {{ local parent = new Parent() local a = parent.first() return parent.second() }} }}"
                )).unwrap();
                let key = CanonicalSameModuleCallableKeyV1::instance_box_method("Leaf", "read", 1);
                let contract = package.parameter_contracts.iter().find(|row|
                    package.selected.key_for_batch_slot(row.batch_slot)
                        == Some(&SelectedNormalCallableKeyV1::Cataloged(key.clone()))).unwrap();
                let formal = contract.parameters[0].binding;
                let ledger = std::rc::Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
                let ingress = ledger.borrowed_formal_source.as_mut().unwrap().as_mut().unwrap();
                assert_eq!(ingress.source_value_sum_v1(formal).is_some_and(|sum| sum.signed_only()), expected, "{actual}");
                let stored = ingress.source_incoming.exact_rows().find(|row|
                    row.callee == formal.owner() && row.source.is_pending()).unwrap().call.clone();
                match change {
                    0 => {
                        assert_eq!(ingress.source_value_sum_v1(formal).is_some_and(|sum| sum.signed_only()), expected, "Pending: {actual}");
                        let (_, selected_integers, _) = ingress.original_formal_seeds.selected_views_v1(
                            &ingress.array_sources, &package.batch, &package.instance_constructors,
                            &package.parameter_contracts,
                            &ingress.definitions.keys().copied().collect(), &ingress.source_incoming,
                        ).unwrap();
                        assert!(!selected_integers.contains(&formal), "Pending is not selected input permission");
                        assert!(ingress.source_incoming.project(&std::collections::BTreeSet::from([formal.owner()])).is_err());
                    }
                    1 => {
                        ingress.source_incoming.remove_exact_row_for_test(&stored);
                        assert!(!ingress.source_value_sum_v1(formal).is_some_and(|sum| sum.signed_only()), "lost original source");
                    }
                    _ => {
                        ingress.source_incoming.replace_stored_origin_for_test(&stored);
                        assert!(!ingress.source_value_sum_v1(formal).is_some_and(|sum| sum.signed_only()), "equal source, foreign original Rc");
                    }
                }
                assert!(ingress.source_incoming.project(&std::collections::BTreeSet::from([formal.owner()])).is_err(),
                    "the final incoming lender refuses unselected Stored input: {actual}/{change}");
            }
        }

    }

    #[test]
    fn shared_incoming_domain_preserves_direct_null_object_exception_and_forward_refusal() {
        let package = domain_package("local recv = new Transport() local token = new Token() local a = recv.probe(token) local b = recv.probe(null) return 0", "return 0");
        let ingress = package
            .ordinary_new_claim_ledger
            .borrowed_formal_source
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        let binding = formal(&package, "probe");
        assert_eq!(
            ingress.formal_object_view(binding).unwrap().class(),
            "Token"
        );
        assert!(!selected_integer_agreement(&package, ingress, binding));
        // A conditional result contributes BOTH Fresh and its exact Forward
        // anchor. Even a valid Fresh class cannot erase a foreign/scalar anchor.
        let p = formal(&package, "probe");
        let q = formal(&package, "sink");
        for (anchor, expected) in [
            (FormalActualSeedV1::Class("Token".into()), true),
            (FormalActualSeedV1::Null, true),
            (FormalActualSeedV1::Class("Transport".into()), false),
            (FormalActualSeedV1::Integer, false),
            (FormalActualSeedV1::Conflict, false),
            (FormalActualSeedV1::Forward(q), true),
            (FormalActualSeedV1::All(Box::new([
                FormalActualSeedV1::Class("Token".into()),
                FormalActualSeedV1::Class("Transport".into()),
            ])), false),
        ] {
            let seeds = BTreeMap::from([
                (p, vec![FormalActualSeedV1::All(Box::new([
                    FormalActualSeedV1::Class("Token".into()), anchor,
                ]))]),
                (q, vec![FormalActualSeedV1::Class("Token".into())]),
            ]);
            let (objects, integers) = resolve_formal_domains_v1(&seeds,
                package.batch(), &package.instance_constructors);
            assert_eq!(objects.get(&p).map(|view| view.class()), expected.then_some("Token"));
            assert!(!integers.contains(&p), "conditional object cannot become Integer");
        }
        let package = domain_package("local recv = new Transport() local a = recv.probe(null) return 0", "local recv = new Transport() local token = new Token() local a = recv.sink(token) local b = recv.sink(p) return 0");
        let ingress = package
            .ordinary_new_claim_ledger
            .borrowed_formal_source
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        for selector in ["probe", "sink"] {
            let binding = formal(&package, selector);
            assert!(ingress.formal_object_view(binding).is_none());
            assert!(!selected_integer_agreement(&package, ingress, binding));
        }
    }

    #[test]
    fn shared_incoming_domain_does_not_invent_integer_from_empty_or_unresolved_cycle() {
        let package = domain_package("return 0", "return 0");
        let p = formal(&package, "probe");
        let q = formal(&package, "sink");
        for seeds in [
            BTreeMap::from([
                (p, vec![FormalActualSeedV1::All(Box::new([
                    FormalActualSeedV1::Class("Token".into()), FormalActualSeedV1::Forward(q),
                ]))]),
                (q, vec![FormalActualSeedV1::Forward(p)]),
            ]),
            BTreeMap::from([(p, vec![])]),
            BTreeMap::from([
                (p, vec![FormalActualSeedV1::Forward(q)]),
                (q, vec![FormalActualSeedV1::Forward(p)]),
            ]),
            BTreeMap::from([
                (
                    p,
                    vec![FormalActualSeedV1::Integer, FormalActualSeedV1::Forward(q)],
                ),
                (q, vec![FormalActualSeedV1::Forward(p)]),
            ]),
        ] {
            let (objects, integers) =
                resolve_formal_domains_v1(&seeds, package.batch(), &package.instance_constructors);
            assert!(objects.is_empty());
            assert!(
                integers.is_empty(),
                "a pending cycle is not a completed agreement"
            );
        }
    }

    #[test]
    fn finite_input_set_is_never_lent_for_a_missing_open_or_changed_source() {
        fn ingress(package: &crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1)
            -> &super::super::borrowed_formal_source::PreparedBorrowedFormalIngressV1 {
            package.ordinary_new_claim_ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap()
        }
        // No caller, and a forwarding cycle that no caller roots.
        let cycle = "local r = new Transport() local a = r.sink(p) return 0";
        for probe in ["return 0", cycle] {
            let package = domain_package("return 0", probe);
            for selector in ["probe", "sink"] {
                let binding = formal(&package, selector);
                assert!(ingress(&package).lend_finite_input_sum_v1(binding).is_none(), "{probe}: {selector}");
            }
        }
        // A rooted forward reaches both formals from the same caller set.
        let package = domain_package("local r = new Transport() local a = r.probe(null) return 0", cycle);
        for selector in ["probe", "sink"] {
            let binding = formal(&package, selector);
            let lent = ingress(&package).lend_finite_input_sum_v1(binding).expect(selector);
            assert!(std::rc::Rc::ptr_eq(&lent, &ingress(&package).lend_source_value_sum_v1(binding).unwrap()));
        }
        // An open set is retained by its source and still proves nothing.
        let package = domain_package("local r = new Transport() local t = new Token() local a = r.probe(t) return 0", "return 0");
        let binding = formal(&package, "probe");
        assert!(ingress(&package).lend_source_value_sum_v1(binding).is_some());
        assert!(ingress(&package).lend_finite_input_sum_v1(binding).is_none());
        // A sibling with an open set changes nothing for the finite argument.
        let package = issue_with_brand_catalog(
            "box Token {} box Transport { probe(p, q) { return 0 } }
             static box Main { main() { local r = new Transport() local t = new Token() local a = r.probe(1, t) return 0 } }").unwrap();
        let formals = package.parameter_contracts.iter().find(|row| row.parameters.len() == 2).unwrap();
        let (first, second) = (formals.parameters[0].binding, formals.parameters[1].binding);
        assert!(ingress(&package).lend_finite_input_sum_v1(first).is_some());
        assert!(ingress(&package).lend_finite_input_sum_v1(second).is_none());
        // A lost or foreign original caller withdraws the loan.
        for foreign in [false, true] {
            let mut package = issue_with_brand_catalog(
                "box Leaf { flag: i64 birth() { me.flag = 0 } read(p) { return 0 } }
                 box Parent { leaf: Leaf birth() { me.leaf = new Leaf() }
                     first() { return me.leaf.read(7) } second() { return me.leaf.read(8) } }
                 static box Main { main() { local parent = new Parent() return 0 } }").unwrap();
            let key = CanonicalSameModuleCallableKeyV1::instance_box_method("Leaf", "read", 1);
            let binding = package.parameter_contracts.iter().find(|row|
                package.selected.key_for_batch_slot(row.batch_slot)
                    == Some(&SelectedNormalCallableKeyV1::Cataloged(key.clone()))).unwrap().parameters[0].binding;
            let ledger = std::rc::Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
            let source = ledger.borrowed_formal_source.as_mut().unwrap().as_mut().unwrap();
            assert!(source.lend_finite_input_sum_v1(binding).is_some());
            let stored = source.source_incoming.exact_rows().find(|row|
                row.callee == binding.owner() && row.source.is_pending()).unwrap().call.clone();
            if foreign {
                source.source_incoming.replace_stored_origin_for_test(&stored);
            } else {
                source.source_incoming.remove_exact_row_for_test(&stored);
            }
            assert!(source.lend_finite_input_sum_v1(binding).is_none(), "foreign={foreign}");
        }
    }

    #[test]
    fn shared_incoming_domain_invalid_class_declines_dependent_forward() {
        let package = domain_package("return 0", "return 0");
        let p = formal(&package, "probe");
        let q = formal(&package, "sink");
        let seeds = BTreeMap::from([
            (p, vec![FormalActualSeedV1::Class("Absent".into())]),
            (
                q,
                vec![
                    FormalActualSeedV1::Forward(p),
                    FormalActualSeedV1::Class("Token".into()),
                ],
            ),
        ]);
        let (objects, integers) =
            resolve_formal_domains_v1(&seeds, package.batch(), &package.instance_constructors);
        assert!(objects.is_empty());
        assert!(integers.is_empty());
    }

    #[test]
    fn candidate_integer_forward_never_propagates_source_object_authority() {
        let package = domain_package(
            "local recv = new Transport() local out = recv.probe(7) return 0",
            "return 0",
        );
        let p = formal(&package, "probe");
        let q = formal(&package, "sink");
        let seeds = BTreeMap::from([
            (p, vec![FormalActualSeedV1::Class("Token".into())]),
            (q, vec![FormalActualSeedV1::ForwardIntegerOnly(p)]),
        ]);
        let (objects, integers) =
            resolve_formal_domains_v1(&seeds, package.batch(), &package.instance_constructors);
        assert!(objects.contains_key(&p));
        assert!(!objects.contains_key(&q));
        assert!(integers.is_empty());
    }

    #[test]
    fn declared_integer_seed_requires_stable_direct_parameter_and_original_ordinal() {
        for scalar in ["i64", "usize"] {
            for (body, expected) in [
                ("return 0", true),
                ("p = true return 0", false),
                ("local closure = fn() { return p } return 0", false),
                ("local closure = fn() { p = true return 0 } return 0", false),
            ] {
                let package = issue_with_brand_catalog(&format!(
                    "static box Main {{ helper(p: {scalar}) {{ {body} }} main() {{ return 0 }} }}"
                ))
                .unwrap();
                let key = SelectedNormalCallableKeyV1::Cataloged(
                    CanonicalSameModuleCallableKeyV1::static_box_method("Main", "helper", 1),
                );
                let slot = package.selected.batch_slot(&key).unwrap();
                let contract = package
                    .parameter_contracts.for_batch_slot(slot).next()
                    .unwrap();
                let binding = contract.parameters[0].binding;
                package.batch().with_lowering_input(slot, |input| {
                assert_eq!(declared_integer_seed_v1(input, &package.parameter_contracts, binding), expected, "{body}");
                let bad = crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractDeclarationV1 {
                    owner: contract.owner, batch_slot: contract.batch_slot, mode: contract.mode,
                    parameters: vec![crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1 {
                        ordinal: 1, binding, kind: contract.parameters[0].kind.clone(),
                        nullable_object: contract.parameters[0].nullable_object,
                        demand: contract.parameters[0].demand,
                    }].into_boxed_slice(),
                };
                assert!(!declared_integer_seed_v1(input, &[bad].into_iter().collect(), binding));
            }).unwrap();
            }
        }
    }

    #[test]
    fn shared_incoming_domain_uses_direct_declared_integer_from_outside_borrowed_profile() {
        for scalar in ["i64", "usize"] {
            let package = issue_with_brand_catalog(&format!(
            "box Transport {{ probe(p) {{ return 0 }} }} static box Main {{ send(size: {scalar}) {{ local recv = new Transport() local out = recv.probe(size) return 0 }} main() {{ return Main.send(7) }} }}",
        )).unwrap();
            let binding = formal(&package, "probe");
            let ingress = package
                .ordinary_new_claim_ledger
                .borrowed_formal_source
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap();
            assert!(selected_integer_agreement(&package, ingress, binding));
            assert_eq!(ingress.source_value_sum_v1(binding).is_some_and(|sum| sum.signed_only()), scalar == "i64",
                "forwarded usize keeps Integer transport without signed SUM credit");
            assert!(ingress.formal_object_view(binding).is_none());
            assert_eq!(ingress.incoming.len(), 1);
            let original_call = &ingress.incoming[0];
            let actuals = package
                .ordinary_new_claim_ledger
                .borrowed_formal_actuals
                .get(&original_call.call)
                .unwrap()
                .as_ref()
                .unwrap();
            assert!(actuals.require_executable_v1().is_ok());
            let [actual] = actuals.opaque_actuals.as_ref() else {
                panic!("one original actual")
            };
            assert_eq!(actual.formal, binding);
            assert_eq!(actual.ordinal, 0);
            assert_eq!(&actual.site, &original_call.source.argument_sites()[0]);
            let super::super::BorrowedFormalActualSourceV1::Scalar {
                binding: source,
                kind,
            } = &actual.source
            else {
                panic!("original declared Integer scalar: {scalar}")
            };
            assert_eq!(
                *kind,
                crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer
            );
            let caller_contract = package
                .parameter_contracts.for_owner(original_call.call.owner()).next()
                .unwrap();
            assert_eq!(*source, caller_contract.parameters[0].binding);
            assert!(
                !ingress.contains_definition_for_test(ingress.incoming[0].call.owner()),
                "direct declared scalar evidence is distinct from an opaque caller profile"
            );
        }
    }

    #[test]
    fn declared_integer_scalar_alias_never_inherits_unproven_parameter_agreement() {
        for scalar in ["i64", "usize"] {
            for alias_body in ["local alias = p", "local alias = p alias = true"] {
                let package = issue_with_brand_catalog(&format!(
                "static box Main {{ helper(p: {scalar}) {{ {alias_body} local observed = alias return 0 }} main() {{ return 0 }} }}"
            )).unwrap();
                let key = SelectedNormalCallableKeyV1::Cataloged(
                    CanonicalSameModuleCallableKeyV1::static_box_method("Main", "helper", 1),
                );
                let slot = package.selected.batch_slot(&key).unwrap();
                package
                    .batch()
                    .with_lowering_input(slot, |input| {
                        let initializer = input
                            .core()
                            .expression_source()
                            .initializers()
                            .next()
                            .unwrap();
                        assert!(!declared_integer_seed_v1(
                            input,
                            &package.parameter_contracts,
                            initializer.binding()
                        ));
                        let observed = input
                            .core()
                            .expression_source()
                            .initializers()
                            .last()
                            .unwrap();
                        let site = observed.initializer_site().unwrap();
                        assert_eq!(
                            super::super::arg_site_binding(input, site),
                            Some(initializer.binding())
                        );
                        let source = classify_actual_seed(
                            input,
                            package.batch(),
                            &package.selected,
                            &package.ordinary_new_claim_ledger.callable_result_classes,
                            input.owner(),
                            &[],
                            None,
                            &BTreeMap::new(),
                            &package.parameter_contracts,
                            site,
                        );
                        // Read the original alias-use site, including the rebound case.
                        // No declared scalar fact is inherited through this alias.
                        assert!(matches!(source, FormalActualSeedV1::Conflict));
                    })
                    .unwrap();
            }
        }
    }
}
