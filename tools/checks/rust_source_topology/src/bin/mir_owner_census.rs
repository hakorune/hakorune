//! Syntax census, not a semantic proof of sole ownership. No compiler build needed.
use proc_macro2::TokenStream;
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::parse::Parser;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Meta, Token};

#[path = "mir_owner_census/structure.rs"]
mod structure;

// All counted patterns live here. Macro/scan candidates are explicitly separate
// from confirmed expression constructors and function-call sites.
const PATTERNS: &[(&str, &str)] = &[
    ("static_actual_policy_owners", "static argument preparation and downstream source-policy copies"),
    ("original_expression_copy_writers", "condition and ordinary expression scalar Copy append sites"),
    ("if_arm_snapshot_reads", "original If binding snapshot queries"),
    ("loop_carrier_snapshot_scans", "exact current Loop carrier snapshot reader scans"),
    ("owned_array_append_writers", "OwnedArrayInvokeOperation::Append expression constructors"),
    ("counted_map_install_writers", "MapInvokeOperation::InstallCounted expression constructors"),
    ("map_read_fact_writers", "source MapReadFactV1 constructors"),
    ("map_read_chain_walkers", "source functions selecting unique Map read steps"),
    ("source_loop_branch_phi_writers", "source Loop recipe BranchPhi constructors"),
    ("borrowed_formal_ingress_issue_writers", "callable-package BorrowedFormalIngress constructors"),
    ("retained_local_emission_progress_owners", "physical emission progress types for Map, OwnedArray and CallReceived"),
    ("map_install_value_writers", "MapInvokeOperation::InstallValue expression constructors in Builder"),
    ("map_outcome_end_writers", "MapInvokeOperation::EndOutcome expression constructors in Builder"),
    ("counted_box_retain_writers", "CountedBoxInvokeOperation::Retain expression constructors"),
    ("counted_box_release_writers", "CountedBoxInvokeOperation::Release expression constructors"),
    ("builder_branch_terminator_writers", "Branch constructors in shared Builder branch emission"),
    ("static_incoming_source_entries", "fn incoming_source or incoming_source_in_census in the static claim owner"),
    ("expression_dynamic_argument_loan_issuers", "Dynamic invocation loan constructors in the ordinary argument owner"),
    ("static_argument_transport_owners", "static argument Forwarded transport projections"),
    ("conditional_argument_preparation_owners", "shared condition sites preparing original call actuals"),
    ("condition_borrowed_phi_classifiers", "exact borrowed Phi classification for checked conditions"),
    ("computed_argument_normal_order_assemblers", "computed argument Normal order assembly sites"),
    ("loop_carrier_transition_owners", "SourceLoopCarrierTransitionV2 construction in production"),
    ("loop_entry_carrier_basis_owners", "LoopHeaderValueBasisV1 construction and Entry ownership"),
    ("dynamic_argument_read_owners", "source-owned preparation of live Dynamic argument reads"),
    ("dynamic_local_reaching_read_owners", "original lexical reaching-value lookup shared by Dynamic argument and initializer loans"),
    ("dynamic_alias_support_issuers", "qualification of the exact Home supporting a Dynamic initializer alias"),
    ("dynamic_rebind_home_writers", "original acquisition slot update for a lexical Dynamic rebind"),
    ("comparison_refusal_pickers", "lookups that pick a refused comparison verdict up for a function"),
    ("source_binary_rhs_domain_owners", "source binary normal-result RHS domain decisions"),
    ("qualified_carrier_return_owners", "original completed carrier return qualification"),
    ("source_loop_original_call_lookups", "original Call ledger lookups in the source Loop verifier"),
    ("builder_loop_point_phi_lookups", "primary and ownership Phi identity lookups in Builder materialization"),
    ("ordinary_branch_carrier_join_owners", "Resolve normal-edge lookup for borrowed and owned carriers"),
    ("dynamic_materialize_borrowed_writers", "DynamicMaterializeBorrowed expression constructors in Builder"),
    ("loop_value_join_owners", "Resolve source-flow join and the retired Recipe closure issuer"),
    ("branch_binding_join_entries", "Builder entry points that merge branch-local definitions"),
    ("function_binding_ssa_constructors", "BindingSsaBuilderV1 construction sites in production"),
    ("incoming_call_contract_owners", "ExprStruct BorrowedIncomingCallDraftV1 (including aliases)"),
    ("forward_argument_origin_owners", "ExprStruct ResolvedMethodCallArgumentSourceV1 (including aliases)"),
    ("instance_actual_identity_payloads", "Object or Instance source actual identity struct"),
    ("returned_field_actual_identity_owners", "fn corroborates_actual_read_v1"),
    ("object_actual_phase_owners", "fn select_original_object_actual_phase_v1"),
    ("lexical_receiver_class_owners", "original SUM receiver selection and retired provenance decisions"),
    ("receiver_result_acquisition_owners", "original receiver New acquisition for scalar result demand"),
    ("original_object_return_call_site_key_checks", "paired call-site and key equality checks on the same original loan, including independent witness checks"),
    ("exact_original_call_identity_owners", "four-coordinate Call identity type and inline key/owner/receiver comparison clusters"),
    ("original_call_sum_projection_owners", "original checked Call result value alternatives for SUM"),
    ("original_formal_source_union_owners", "original formal source projection or SUM resolver"),
    ("original_argument_source_selectors", "Instance/Object original argument reconstruction selectors"),
    ("borrowed_materialization_duplicate_owners", "borrowed Compare, Mul, or literal ValueId registration"),
    ("dynamic_carrier_receiver_owners", "original Dynamic carrier receiver qualification"),
    ("active_expression_reference_owners", "expression references not transferred to their own call"),
    ("borrowed_alias_trace_owners", "Resolve alias terminal and borrowed-formal alias fixed point"),
    ("borrowed_ingress_inline_reads", "borrowed_formal_source.as_ref() in the callable package"),
    ("call_argument_plan_inline_patterns", "CallArgument plan destructuring in the callable package"),
    ("incoming_site_inline_filters", "exact_rows() filters on an original Call site in the callable package"),
    (
        "evaluation_constructors",
        "ExprStruct CheckedExpressionEvaluationV1 (including Self/aliases)",
    ),
    (
        "finish_continuations",
        "fn finish_*_continuation* (free/impl/trait)",
    ),
    (
        "callee_result_kind_owners",
        "ExprStruct CompletedResultV1 (including Self/aliases)",
    ),
    ("emitted_projection_types", "struct Emitted*ProjectionV1"),
    (
        "dominator_calls",
        "ExprCall compute_dominators or compute_dominators_with_predecessors",
    ),
    ("predecessor_calls", "ExprCall compute_predecessors"),
    (
        "analysis_function_references",
        "analysis function ExprPath outside a direct call",
    ),
    (
        "raw_binop_constructors",
        "ExprStruct BinOp (all raw domains, conservative integer superset)",
    ),
    (
        "raw_compare_constructors",
        "ExprStruct Compare (all raw domains)",
    ),
    (
        "raw_unaryop_constructors",
        "ExprStruct UnaryOp (all raw domains)",
    ),
    (
        "qualified_alias_constructor_candidates",
        "qualified constructor with an unresolved imported alias spelling",
    ),
    (
        "opaque_operator_forms",
        "unparsed macro tokens with operator/evaluation struct forms",
    ),
    (
        "opaque_owner_forms",
        "unparsed macro tokens naming analysis/finish/projection owners",
    ),
    (
        "definition_scan_candidates",
        "function body: blocks + instructions + dst search (syntactic candidates)",
    ),
    // RULES.md §8 shape ratchet: branches that read a list's shape instead of
    // an upstream answer. Emptiness (`len() == 0`), bounds (`<`/`>`), and
    // irrefutable fixed-array `let` destructuring are excluded (G-1 appendix).
    (
        "shape_len_literal_compares",
        "ExprBinary `.len()` ==/!= integer literal >= 1",
    ),
    (
        "shape_len_matches",
        "match on `.len()` with an integer-literal or range arm",
    ),
    (
        "shape_exact_slice_patterns",
        "slice pattern without `..` (match/if-let/let-else/matches!)",
    ),
    (
        "shape_nested_matches",
        "matches! whole-shape pattern: a slice, 3 nested constructors, or 2+ constrained parts",
    ),
];

// Recognize hand-written identity tests on the same two rows within one
// boolean expression. A key alone, or the target slot or argument checks,
// remains an independent check.
fn call_identity_coordinate(expression: &Expr) -> Option<(String, u8)> {
    let (base, name) = match expression {
        Expr::Reference(r) => return call_identity_coordinate(&r.expr),
        Expr::Paren(p) => return call_identity_coordinate(&p.expr),
        Expr::Call(call) if matches!(&*call.func, Expr::Path(p) if p.path.is_ident("Some")) => {
            return call_identity_coordinate(call.args.first()?);
        }
        Expr::Field(field) => {
            let syn::Member::Named(name) = &field.member else { return None; };
            (&field.base, name)
        }
        Expr::MethodCall(call) if call.args.is_empty() => {
            if call.method == "as_ref" {
                return call_identity_coordinate(&call.receiver);
            }
            (&call.receiver, &call.method)
        }
        _ => return None,
    };
    let coordinate = match name.to_string().as_str() {
        "target" | "key" => 1,
        "callee_owner" => 2,
        "receiver" | "receiver_site" => 4,
        _ => return None,
    };
    Some((base.to_token_stream().to_string(), coordinate))
}

fn collect_call_identity_comparisons(expression: &Expr, rows: &mut BTreeMap<(String, String), u8>) {
    match expression {
        Expr::Paren(p) => collect_call_identity_comparisons(&p.expr, rows),
        Expr::Binary(b) if matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) => {
            collect_call_identity_comparisons(&b.left, rows);
            collect_call_identity_comparisons(&b.right, rows);
        }
        Expr::Binary(b) if matches!(b.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_)) => {
            if let (Some((left, l)), Some((right, r))) = (
                call_identity_coordinate(&b.left), call_identity_coordinate(&b.right),
            ) {
                if l == r {
                    let pair = if left <= right { (left, right) } else { (right, left) };
                    *rows.entry(pair).or_default() |= l;
                }
            }
        }
        _ => {}
    }
}

// A loan's original call site and callable key may be matched against bare
// bindings or a target's projections. Each pair belongs to its smallest
// boolean subtree, independent of local names, comparison order and polarity.
fn collect_call_site_key_operand(expression: &Expr, rows: &mut BTreeMap<String, [usize; 2]>) {
    let (receiver, member) = match expression {
        Expr::Reference(reference) => return collect_call_site_key_operand(&reference.expr, rows),
        Expr::Paren(paren) => return collect_call_site_key_operand(&paren.expr, rows),
        Expr::Tuple(tuple) => {
            for element in &tuple.elems {
                collect_call_site_key_operand(element, rows);
            }
            return;
        }
        Expr::MethodCall(call) if call.args.is_empty() => (&call.receiver, &call.method),
        Expr::Field(field) => {
            let syn::Member::Named(member) = &field.member else { return };
            (&field.base, member)
        }
        _ => return,
    };
    let coordinate = match member.to_string().as_str() {
        "call" => 0,
        "key" => 1,
        _ => return,
    };
    let mut receiver = receiver.as_ref();
    while let Expr::Paren(paren) = receiver {
        receiver = &paren.expr;
    }
    rows.entry(receiver.to_token_stream().to_string()).or_default()[coordinate] += 1;
}

fn collect_call_site_key_checks(expression: &Expr, rows: &mut BTreeMap<String, [usize; 2]>) {
    match expression {
        Expr::Paren(paren) => collect_call_site_key_checks(&paren.expr, rows),
        Expr::Binary(binary) if matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) => {
            collect_call_site_key_checks(&binary.left, rows);
            collect_call_site_key_checks(&binary.right, rows);
        }
        Expr::Binary(binary) if matches!(binary.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_)) => {
            collect_call_site_key_operand(&binary.left, rows);
            collect_call_site_key_operand(&binary.right, rows);
        }
        _ => {}
    }
}

fn is_len_call(expression: &Expr) -> bool {
    match expression {
        Expr::MethodCall(call) => call.method == "len" && call.args.is_empty(),
        Expr::Paren(inner) => is_len_call(&inner.expr),
        _ => false,
    }
}
fn positive_int_literal(expression: &Expr) -> bool {
    match expression {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(value),
            ..
        }) => value.base10_parse::<u64>().is_ok_and(|n| n >= 1),
        Expr::Paren(inner) => positive_int_literal(&inner.expr),
        _ => false,
    }
}
/// Constructor nesting depth of a pattern. Bindings, wildcards, `..`, plain
/// paths and literals add no depth; `Some`/`Ok`/`Err` and tuples are transparent
/// (a lookup wrapper, or a pair of independent tests).
fn constructor_depth(pattern: &syn::Pat) -> usize {
    use syn::Pat;
    let deepest = |items: &mut dyn Iterator<Item = &syn::Pat>| {
        items.map(constructor_depth).max().unwrap_or(0)
    };
    match pattern {
        Pat::Struct(row) => 1 + deepest(&mut row.fields.iter().map(|f| &*f.pat)),
        Pat::TupleStruct(row) if transparent_wrapper(&row.path) => deepest(&mut row.elems.iter()),
        Pat::TupleStruct(row) => 1 + deepest(&mut row.elems.iter()),
        Pat::Tuple(row) => deepest(&mut row.elems.iter()),
        Pat::Slice(row) => 1 + deepest(&mut row.elems.iter()),
        Pat::Or(row) => deepest(&mut row.cases.iter()),
        Pat::Ident(row) => row
            .subpat
            .as_ref()
            .map_or(0, |(_, sub)| constructor_depth(sub)),
        Pat::Reference(row) => constructor_depth(&row.pat),
        Pat::Paren(row) => constructor_depth(&row.pat),
        Pat::Type(row) => constructor_depth(&row.pat),
        _ => 0,
    }
}
fn transparent_wrapper(path: &syn::Path) -> bool {
    path.segments.len() == 1
        && matches!(
            path.segments[0].ident.to_string().as_str(),
            "Some" | "Ok" | "Err"
        )
}
/// A sub-pattern that constrains something: a constructor, a slice or a literal.
fn constrains(pattern: &syn::Pat) -> bool {
    use syn::Pat;
    match pattern {
        Pat::Lit(_) | Pat::Range(_) | Pat::Slice(_) | Pat::Path(_) => true,
        Pat::Struct(_) => true,
        Pat::TupleStruct(row) if transparent_wrapper(&row.path) => row.elems.iter().any(constrains),
        Pat::TupleStruct(_) => true,
        Pat::Tuple(row) => row.elems.iter().any(constrains),
        Pat::Or(row) => row.cases.iter().any(constrains),
        Pat::Ident(row) => row.subpat.as_ref().is_some_and(|(_, sub)| constrains(sub)),
        Pat::Reference(row) => constrains(&row.pat),
        Pat::Paren(row) => constrains(&row.pat),
        Pat::Type(row) => constrains(&row.pat),
        _ => false,
    }
}
/// Whole-shape `matches!`: a slice, three nested constructors, or one
/// constructor that constrains two or more of its parts at once. A two-level
/// kind test such as `Invoke { operation: Op::Map(_), .. }` is not counted.
fn whole_shape_pattern(pattern: &syn::Pat) -> bool {
    use syn::Pat;
    let parts_constrained = |items: &mut dyn Iterator<Item = &syn::Pat>| {
        let mut constrained = 0;
        for item in items {
            constrained += usize::from(constrains(item));
        }
        constrained >= 2
    };
    let any = |items: &mut dyn Iterator<Item = &syn::Pat>| {
        let mut found = false;
        for item in items {
            found |= whole_shape_pattern(item);
        }
        found
    };
    match pattern {
        Pat::Slice(_) => true,
        _ if constructor_depth(pattern) >= 3 => true,
        Pat::Struct(row) => {
            parts_constrained(&mut row.fields.iter().map(|f| &*f.pat))
                || any(&mut row.fields.iter().map(|f| &*f.pat))
        }
        Pat::TupleStruct(row) if transparent_wrapper(&row.path) => any(&mut row.elems.iter()),
        Pat::TupleStruct(row) => {
            parts_constrained(&mut row.elems.iter()) || any(&mut row.elems.iter())
        }
        Pat::Tuple(row) => any(&mut row.elems.iter()),
        Pat::Or(row) => any(&mut row.cases.iter()),
        Pat::Ident(row) => row
            .subpat
            .as_ref()
            .is_some_and(|(_, sub)| whole_shape_pattern(sub)),
        Pat::Reference(row) => whole_shape_pattern(&row.pat),
        Pat::Paren(row) => whole_shape_pattern(&row.pat),
        Pat::Type(row) => whole_shape_pattern(&row.pat),
        _ => false,
    }
}

fn cfg_value(meta: &Meta) -> Option<bool> {
    match meta {
        Meta::Path(path) if path.is_ident("test") => Some(false),
        Meta::List(list) => {
            let args = syn::punctuated::Punctuated::<Meta, Token![,]>::parse_terminated
                .parse2(list.tokens.clone())
                .ok()?;
            let values: Vec<_> = args.iter().map(cfg_value).collect();
            if list.path.is_ident("all") {
                if values.contains(&Some(false)) {
                    Some(false)
                } else if values.iter().all(|v| *v == Some(true)) {
                    Some(true)
                } else {
                    None
                }
            } else if list.path.is_ident("any") {
                if values.contains(&Some(true)) {
                    Some(true)
                } else if values.iter().all(|v| *v == Some(false)) {
                    Some(false)
                } else {
                    None
                }
            } else if list.path.is_ident("not") && values.len() == 1 {
                values[0].map(|value| !value)
            } else {
                None
            }
        }
        _ => None,
    }
}
fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("test")
            || (attr.path().is_ident("cfg")
                && attr
                    .parse_args::<Meta>()
                    .ok()
                    .is_some_and(|meta| cfg_value(&meta) == Some(false)))
    })
}
fn expr_test_only(expression: &Expr) -> bool {
    let attrs = match expression {
        Expr::Array(row) => &row.attrs,
        Expr::Assign(row) => &row.attrs,
        Expr::Async(row) => &row.attrs,
        Expr::Await(row) => &row.attrs,
        Expr::Binary(row) => &row.attrs,
        Expr::Block(row) => &row.attrs,
        Expr::Break(row) => &row.attrs,
        Expr::Call(row) => &row.attrs,
        Expr::Cast(row) => &row.attrs,
        Expr::Closure(row) => &row.attrs,
        Expr::Const(row) => &row.attrs,
        Expr::Continue(row) => &row.attrs,
        Expr::Field(row) => &row.attrs,
        Expr::ForLoop(row) => &row.attrs,
        Expr::Group(row) => &row.attrs,
        Expr::If(row) => &row.attrs,
        Expr::Index(row) => &row.attrs,
        Expr::Infer(row) => &row.attrs,
        Expr::Let(row) => &row.attrs,
        Expr::Lit(row) => &row.attrs,
        Expr::Loop(row) => &row.attrs,
        Expr::Macro(row) => &row.attrs,
        Expr::Match(row) => &row.attrs,
        Expr::MethodCall(row) => &row.attrs,
        Expr::Paren(row) => &row.attrs,
        Expr::Path(row) => &row.attrs,
        Expr::Range(row) => &row.attrs,
        Expr::RawAddr(row) => &row.attrs,
        Expr::Reference(row) => &row.attrs,
        Expr::Repeat(row) => &row.attrs,
        Expr::Return(row) => &row.attrs,
        Expr::Struct(row) => &row.attrs,
        Expr::Try(row) => &row.attrs,
        Expr::TryBlock(row) => &row.attrs,
        Expr::Tuple(row) => &row.attrs,
        Expr::Unary(row) => &row.attrs,
        Expr::Unsafe(row) => &row.attrs,
        Expr::While(row) => &row.attrs,
        Expr::Yield(row) => &row.attrs,
        _ => return false,
    };
    test_only(attrs)
}
fn item_test_only(item: &syn::Item) -> bool {
    let attrs = match item {
        syn::Item::Const(x) => &x.attrs,
        syn::Item::Enum(x) => &x.attrs,
        syn::Item::ExternCrate(x) => &x.attrs,
        syn::Item::Fn(x) => &x.attrs,
        syn::Item::ForeignMod(x) => &x.attrs,
        syn::Item::Impl(x) => &x.attrs,
        syn::Item::Macro(x) => &x.attrs,
        syn::Item::Mod(x) => &x.attrs,
        syn::Item::Static(x) => &x.attrs,
        syn::Item::Struct(x) => &x.attrs,
        syn::Item::Trait(x) => &x.attrs,
        syn::Item::TraitAlias(x) => &x.attrs,
        syn::Item::Type(x) => &x.attrs,
        syn::Item::Union(x) => &x.attrs,
        syn::Item::Use(x) => &x.attrs,
        _ => return false,
    };
    test_only(attrs)
}
fn test_file(path: &Path) -> bool {
    let name = path.file_name().unwrap().to_string_lossy();
    path.components().any(|c| c.as_os_str() == "tests")
        || name == "tests.rs"
        || name == "test_support.rs"
        || name.ends_with("_tests.rs")
        || name.ends_with("_test_support.rs")
}
fn files(path: &Path, output: &mut Vec<PathBuf>, include_tests: bool) -> Result<(), String> {
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            files(&path, output, include_tests)?;
        } else if path.extension().is_some_and(|x| x == "rs") && (include_tests || !test_file(&path)) {
            output.push(path);
        }
    }
    Ok(())
}
#[derive(Default)]
struct Aliases(
    BTreeMap<String, BTreeSet<String>>,
    BTreeMap<String, BTreeSet<String>>,
);
impl Aliases {
    fn add(&mut self, tree: &syn::UseTree, owner: Option<&syn::Ident>) {
        let counted = owner.is_some_and(|name| name == "CountedBoxInvokeOperation");
        let import = match tree {
            syn::UseTree::Name(name) => Some((&name.ident, &name.ident)),
            syn::UseTree::Rename(rename) => Some((&rename.ident, &rename.rename)),
            _ => None,
        };
        if let (true, Some((original, local))) = (counted, import) {
            self.1.entry(local.to_string()).or_default().insert(original.to_string());
        }
        match tree {
            syn::UseTree::Path(path) => self.add(&path.tree, Some(&path.ident)),
            syn::UseTree::Rename(rename) => {
                self.0
                    .entry(rename.rename.to_string())
                    .or_default()
                    .insert(rename.ident.to_string());
            }
            syn::UseTree::Group(group) => {
                for item in &group.items {
                    self.add(item, owner);
                }
            }
            _ => {}
        }
    }
}
impl<'a> Visit<'a> for Aliases {
    fn visit_expr(&mut self, expression: &'a Expr) {
        if !expr_test_only(expression) {
            visit::visit_expr(self, expression);
        }
    }

    fn visit_item(&mut self, item: &'a syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_use(&mut self, item: &'a syn::ItemUse) {
        if !test_only(&item.attrs) {
            self.add(&item.tree, None);
        }
    }
    fn visit_item_type(&mut self, item: &'a syn::ItemType) {
        if !test_only(&item.attrs) {
            if let syn::Type::Path(path) = &*item.ty {
                if let Some(last) = path.path.segments.last() {
                    self.0
                        .entry(item.ident.to_string())
                        .or_default()
                        .insert(last.ident.to_string());
                }
            }
        }
    }
    fn visit_item_fn(&mut self, item: &'a syn::ItemFn) {
        if !test_only(&item.attrs) {
            visit::visit_item_fn(self, item);
        }
    }
    fn visit_item_impl(&mut self, item: &'a syn::ItemImpl) {
        if !test_only(&item.attrs) {
            visit::visit_item_impl(self, item);
        }
    }
    fn visit_impl_item_fn(&mut self, item: &'a syn::ImplItemFn) {
        if !test_only(&item.attrs) {
            visit::visit_impl_item_fn(self, item);
        }
    }
    fn visit_item_mod(&mut self, item: &'a syn::ItemMod) {
        if !test_only(&item.attrs) {
            visit::visit_item_mod(self, item);
        }
    }
}
struct Census<'a> {
    counts: BTreeMap<&'static str, usize>,
    aliases: &'a Aliases,
    impl_type: Option<String>,
    map_read_function: Option<(proc_macro2::Span, bool)>,
    path: &'a Path,
    details: Vec<String>,
}
impl Census<'_> {
    fn hit(&mut self, key: &'static str, span: proc_macro2::Span) {
        *self.counts.get_mut(key).unwrap() += 1;
        self.details.push(format!(
            "{key}\t{}:{}",
            self.path.display(),
            span.start().line
        ));
    }
    fn mark_map_read_function(&mut self) {
        if let Some((span, false)) = self.map_read_function {
            self.map_read_function = Some((span, true));
            self.hit("map_read_chain_walkers", span);
        }
    }
    fn names(&self, path: &syn::Path) -> BTreeSet<String> {
        let name = path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default();
        if path.segments.len() > 1 {
            BTreeSet::from([name])
        } else {
            self.expand(&name)
        }
    }
    fn expand(&self, name: &str) -> BTreeSet<String> {
        // A conservative alias closure cannot lose a target to an unrelated
        // same-spelled alias in another module; no type inference is claimed.
        let mut pending = vec![if name == "Self" {
            self.impl_type.as_deref().unwrap_or(name).to_owned()
        } else {
            name.to_owned()
        }];
        let mut result = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !result.insert(name.clone()) {
                continue;
            }
            if let Some(next) = self.aliases.0.get(&name) {
                pending.extend(next.iter().cloned());
            }
        }
        result
    }
    fn analysis_key(name: &str) -> Option<&'static str> {
        match name {
            "compute_dominators" | "compute_dominators_with_predecessors" => {
                Some("dominator_calls")
            }
            "compute_predecessors" => Some("predecessor_calls"),
            _ => None,
        }
    }
    fn function(&mut self, sig: &syn::Signature, body: Option<&syn::Block>) {
        let name = sig.ident.to_string();
        match name.as_str() {
            "incoming_source" | "incoming_source_in_census"
                if self.path.ends_with("qualified_static_incoming_source.rs") =>
            {
                self.hit("static_incoming_source_entries", sig.ident.span());
            }
            "join" if self.path.ends_with("resolved_semantics/source_value_flow.rs") => {
                self.hit("loop_value_join_owners", sig.ident.span());
            }
            "issue_root_carrier_join_closure_v2" => {
                self.hit("loop_value_join_owners", sig.ident.span());
            }
            "merge_modified_vars" | "merge_modified_vars_multi" | "merge_branch_bindings" => {
                self.hit("branch_binding_join_entries", sig.ident.span());
            }
            "current_dynamic_argument_read_v1" => {
                self.hit("dynamic_argument_read_owners", sig.ident.span());
            }
            "dynamic_alias_support_v1" if self.path.ends_with("home_initializer_expression.rs") => {
                self.hit("dynamic_alias_support_issuers", sig.ident.span());
            }
            "commit_dynamic_rebind_v1" if self.path.ends_with("home_ownership_transition.rs") => {
                self.hit("dynamic_rebind_home_writers", sig.ident.span());
            }
            "first_refused" | "first_refused_within" | "refused_comparisons_in_statement_v1"
            | "refused_comparison_in_statement_v1" | "record_refused_comparisons_v1" => {
                self.hit("comparison_refusal_pickers", sig.ident.span());
            }
            "requires_rhs_domain" => {
                self.hit("source_binary_rhs_domain_owners", sig.ident.span());
            }
            "has_completed_static_carrier_return_v1" | "has_qualified_carrier_return_v1" | "owned_carrier_exits_v1" => {
                self.hit("qualified_carrier_return_owners", sig.ident.span());
            }
            "corroborates_actual_read_v1" => self.hit("returned_field_actual_identity_owners", sig.ident.span()),
            "original_call_sum_alternatives_v1" => {
                self.hit("original_call_sum_projection_owners", sig.ident.span());
            }
            "receiver_acquisition_statement_v1" => {
                self.hit("receiver_result_acquisition_owners", sig.ident.span());
            }
            "select_original_object_actual_phase_v1" => self.hit("object_actual_phase_owners", sig.ident.span()),
            "project_v1" if self.path.ends_with("ordinary_new_borrowed_formal_source_seeds.rs") => {
                self.hit("original_formal_source_union_owners", sig.ident.span());
            }
            "resolve_sum_receiver_v1" | "field_write_claim" | "parameter_class"
                if self.path.ends_with("ordinary_new_lexical_instance_call_provenance.rs") =>
            {
                self.hit("lexical_receiver_class_owners", sig.ident.span());
            }
            "borrowed_map_local_receiver_source_v1"
                if self.path.ends_with("ordinary_new_result_class_claim/borrowed_nullable_local.rs") =>
            {
                self.hit("lexical_receiver_class_owners", sig.ident.span());
            }
            "resolve_original_source_sums_v1" => {
                self.hit("original_formal_source_union_owners", sig.ident.span());
            }
            "select_original_instance_actual_source_v1" => {
                self.hit("original_argument_source_selectors", sig.ident.span());
            }
            "alias_terminal_with_read_site"
                if self.path.ends_with("resolved_semantics/source_value_flow.rs") =>
            {
                self.hit("borrowed_alias_trace_owners", sig.ident.span());
            }
            "classify_borrowed_formal_source_product_v1"
                if body.is_some_and(|body| {
                    body.stmts.iter().any(|stmt| matches!(stmt, syn::Stmt::Expr(Expr::Loop(_), _)))
                }) =>
            {
                self.hit("borrowed_alias_trace_owners", sig.ident.span());
            }
            "record_borrowed_materialization_v1" => {
                self.hit("borrowed_materialization_duplicate_owners", sig.ident.span());
            }
            "from_carrier_read_v1" => {
                self.hit("dynamic_carrier_receiver_owners", sig.ident.span());
            }
            "is_active_reference" if self.path.ends_with("home_expression_leaves.rs") => {
                self.hit("active_expression_reference_owners", sig.ident.span());
            }
            _ => {}
        }
        if name.starts_with("finish_") && name.contains("_continuation") {
            self.hit("finish_continuations", sig.ident.span());
        }
        if let Some(body) = body {
            let text = body.to_token_stream().to_string();
            if name == "claim_local_class"
                && self.path.ends_with("ordinary_new_lexical_instance_call_provenance.rs")
                && text.contains("StoredMapGetSourceLoanV1 :: issue_for_site_v1")
            {
                self.hit("lexical_receiver_class_owners", sig.ident.span());
            }
            let static_actual_author = match name.as_str() {
                "prepare_original_static_source_actuals_v1" => true,
                "validate_static_source_actuals_v1" => text.contains("let matches = match"),
                "validate_qualified_argument_sources_v1" => text.contains("finite_integer"),
                "checked_static_expression_actuals_v1" => text.contains("original_tagged_forward_source_v1"),
                "source_take_homes_with_source_v1" => {
                    text.contains("identity . candidates") && !text.contains("argument_decisions")
                }
                _ => false,
            };
            if static_actual_author {
                self.hit("static_actual_policy_owners", sig.ident.span());
            }
            let canonical_index =
                self.path.ends_with("value_origin.rs") && name == "indexed_value_definitions";
            if !canonical_index
                && text.contains("blocks")
                && text.contains("instruction")
                && (text.contains("dst_value") || text.contains("dst"))
            {
                self.hit("definition_scan_candidates", sig.ident.span());
            }
        }
    }
    fn constructor_key(name: &str) -> Option<&'static str> {
        match name {
            "CheckedExpressionEvaluationV1" => Some("evaluation_constructors"),
            "BorrowedIncomingCallDraftV1" => Some("incoming_call_contract_owners"),
            "ResolvedMethodCallArgumentSourceV1" => Some("forward_argument_origin_owners"),
            "CompletedResultV1" => Some("callee_result_kind_owners"),
            "BinOp" => Some("raw_binop_constructors"),
            "Compare" => Some("raw_compare_constructors"),
            "UnaryOp" => Some("raw_unaryop_constructors"),
            _ => None,
        }
    }
    fn opaque_forms(&mut self, tokens: TokenStream, span: proc_macro2::Span) {
        let mut previous = None;
        for token in tokens {
            if let proc_macro2::TokenTree::Ident(ident) = &token {
                let name = ident.to_string();
                if Self::analysis_key(&name).is_some()
                    || (name.starts_with("finish_") && name.contains("_continuation"))
                    || (name.starts_with("Emitted") && name.ends_with("ProjectionV1"))
                {
                    self.hit("opaque_owner_forms", span);
                }
            }

            if let proc_macro2::TokenTree::Group(group) = &token {
                if group.delimiter() == proc_macro2::Delimiter::Brace
                    && previous.as_deref().is_some_and(|name| {
                        self.expand(name)
                            .iter()
                            .any(|name| Self::constructor_key(name).is_some())
                    })
                {
                    self.hit("opaque_operator_forms", span);
                }
                self.opaque_forms(group.stream(), span);
            }
            previous = if let proc_macro2::TokenTree::Ident(id) = token {
                Some(id.to_string())
            } else {
                None
            };
        }
    }
}
impl<'a> Visit<'a> for Census<'_> {
    fn visit_expr(&mut self, expression: &'a Expr) {
        if !expr_test_only(expression) {
            visit::visit_expr(self, expression);
        }
    }

    fn visit_item(&mut self, item: &'a syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_mod(&mut self, item: &'a syn::ItemMod) {
        if !test_only(&item.attrs) {
            visit::visit_item_mod(self, item);
        }
    }
    fn visit_item_fn(&mut self, item: &'a syn::ItemFn) {
        if !test_only(&item.attrs) {
            self.function(&item.sig, Some(&item.block));
            let enclosing = self.map_read_function.replace((item.sig.ident.span(), false));
            visit::visit_item_fn(self, item);
            self.map_read_function = enclosing;
        }
    }
    fn visit_impl_item_fn(&mut self, item: &'a syn::ImplItemFn) {
        if !test_only(&item.attrs) {
            self.function(&item.sig, Some(&item.block));
            let enclosing = self.map_read_function.replace((item.sig.ident.span(), false));
            visit::visit_impl_item_fn(self, item);
            self.map_read_function = enclosing;
        }
    }
    fn visit_trait_item_fn(&mut self, item: &'a syn::TraitItemFn) {
        if !test_only(&item.attrs) {
            self.function(&item.sig, item.default.as_ref());
            visit::visit_trait_item_fn(self, item);
        }
    }
    fn visit_item_impl(&mut self, item: &'a syn::ItemImpl) {
        if test_only(&item.attrs) {
            return;
        }
        let old = self.impl_type.take();
        self.impl_type = if let syn::Type::Path(ty) = &*item.self_ty {
            ty.path.segments.last().map(|s| s.ident.to_string())
        } else {
            None
        };
        visit::visit_item_impl(self, item);
        self.impl_type = old;
    }
    fn visit_item_type(&mut self, item: &'a syn::ItemType) {
        if !test_only(&item.attrs) {
            if let syn::Type::Tuple(tuple) = &*item.ty {
                let coords = [
                    quote::quote!(&'a OwnedExprSiteV1),
                    quote::quote!(&'a CanonicalSameModuleCallableKeyV1),
                    quote::quote!(FunctionOwnerIdV1),
                    quote::quote!(Option<&'a SourceExprSiteV1>),
                ];
                if tuple.elems.iter().map(|ty| ty.to_token_stream().to_string())
                    .eq(coords.iter().map(ToString::to_string))
                {
                    self.hit("exact_original_call_identity_owners", item.ty.span());
                }
            }
            visit::visit_item_type(self, item);
        }
    }
    fn visit_item_struct(&mut self, item: &'a syn::ItemStruct) {
        if test_only(&item.attrs) {
            return;
        }
        let name = item.ident.to_string();
        if name.starts_with("Emitted") && name.ends_with("ProjectionV1") {
            self.hit("emitted_projection_types", item.ident.span());
        }
        if matches!(name.as_str(), "ObjectSourceActualIdentityV1" | "InstanceSourceActualIdentityV1") {
            self.hit("instance_actual_identity_payloads", item.ident.span());
        }
        visit::visit_item_struct(self, item);
    }
    fn visit_item_enum(&mut self, item: &'a syn::ItemEnum) {
        if test_only(&item.attrs) {
            return;
        }
        let name = item.ident.to_string();
        let progress = matches!(name.as_str(), "MapProgress" | "CallReceivedProgress" | "EmittedValueProgress")
            || (name == "Progress" && self.path.ends_with("ordinary_new_local_commit/owned_array.rs"));
        if progress {
            self.hit("retained_local_emission_progress_owners", item.ident.span());
        }
        visit::visit_item_enum(self, item);
    }
    fn visit_expr_struct(&mut self, item: &'a syn::ExprStruct) {
        if test_only(&item.attrs) {
            return;
        }
        if item.path.segments.len() > 1 {
            let last = item.path.segments.last().unwrap().ident.to_string();
            if Self::constructor_key(&last).is_none()
                && self
                    .expand(&last)
                    .iter()
                    .any(|name| Self::constructor_key(name).is_some())
            {
                self.hit(
                    "qualified_alias_constructor_candidates",
                    item.path.segments.last().unwrap().ident.span(),
                );
            }
        }
        let symbol = item.path.segments.last().expect("nonempty constructor path");
        let name = if symbol.ident == "Self" {
            self.impl_type.clone().unwrap_or_default()
        } else {
            symbol.ident.to_string()
        };
        if symbol.ident == "Copy"
            && item.path.segments.iter().rev().nth(1).is_some_and(|owner| owner.ident == "MirInstruction")
            && (self.path.ends_with("selected/expression_value.rs")
                || self.path.ends_with("raw_invocation_source_transport/bool_condition.rs"))
        {
            self.hit("original_expression_copy_writers", symbol.ident.span());
        }
        if self.expand(&name).contains("MapReadFactV1") {
            self.hit("map_read_fact_writers", symbol.ident.span());
        }
        if self.expand(&name).contains("SourceLoopCarrierTransitionV2") {
            self.hit("loop_carrier_transition_owners", symbol.ident.span());
        }
        if self.expand(&name).contains("LoopHeaderValueBasisV1") {
            self.hit("loop_entry_carrier_basis_owners", symbol.ident.span());
        }

        let actions = if let Some(owner) = item.path.segments.iter().rev().nth(1) {
            let parent = if owner.ident == "Self" {
                self.impl_type.clone().unwrap_or_default()
            } else {
                owner.ident.to_string()
            };
            let owners = self.expand(&parent);
            if symbol.ident == "DynamicMaterializeBorrowed"
                && owners.contains("InvokeOperation")
                && self.path.components().any(|part| part.as_os_str() == "builder")
            {
                self.hit("dynamic_materialize_borrowed_writers", symbol.ident.span());
            }
            if symbol.ident == "BranchPhi"
                && owners.contains("LoopOperationV2")
                && self.path.ends_with("source_loop_v2_projector.rs")
            {
                self.hit("source_loop_branch_phi_writers", symbol.ident.span());
            }
            if symbol.ident == "BorrowedFormalIngress" && owners.contains("OrdinaryNewCoSealIssueV1") {
                self.hit("borrowed_formal_ingress_issue_writers", symbol.ident.span());
            }
            if symbol.ident == "Append" && owners.contains("OwnedArrayInvokeOperation") {
                self.hit("owned_array_append_writers", symbol.ident.span());
            }
            if owners.contains("MapInvokeOperation") {
                if symbol.ident == "InstallCounted" {
                    self.hit("counted_map_install_writers", symbol.ident.span());
                }
                if self.path.components().any(|part| part.as_os_str() == "builder") {
                    match symbol.ident.to_string().as_str() {
                        "InstallValue" => self.hit("map_install_value_writers", symbol.ident.span()),
                        "EndOutcome" => self.hit("map_outcome_end_writers", symbol.ident.span()),
                        _ => {}
                    }
                }
            }
            if owners.contains("CountedBoxInvokeOperation") {
                BTreeSet::from([symbol.ident.to_string()])
            } else {
                BTreeSet::new()
            }
        } else {
            self.aliases.1.get(&symbol.ident.to_string()).cloned().unwrap_or_default()
        };
        for action in actions {
            match action.as_str() {
                "Retain" => self.hit("counted_box_retain_writers", symbol.ident.span()),
                "Release" => self.hit("counted_box_release_writers", symbol.ident.span()),
                _ => {}
            }
        }
        if self.path.components().any(|part| part.as_os_str() == "builder")
            && symbol.ident == "Branch"
        {
            self.hit("builder_branch_terminator_writers", symbol.ident.span());
        }
        let keys: BTreeSet<_> = self
            .names(&item.path)
            .iter()
            .filter_map(|name| Self::constructor_key(name))
            .collect();
        for key in keys {
            self.hit(key, item.path.segments.last().unwrap().ident.span());
        }
        visit::visit_expr_struct(self, item);
    }
    fn visit_expr_call(&mut self, item: &'a syn::ExprCall) {
        if test_only(&item.attrs) {
            return;
        }
        if let Expr::Path(path) = &*item.func {
            if let Some(callee) = path.path.segments.last() {
                if callee.ident == "unique_call"
                    && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
                {
                    self.mark_map_read_function();
                }
                if callee.ident == "without_borrowed_phis_v2"
                    && self.path.file_stem().and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with("bool_condition"))
                {
                    self.hit("condition_borrowed_phi_classifiers", callee.ident.span());
                }
                if callee.ident == "reconstruct_original_argument_protocol_with_sources_v1" {
                    self.hit("original_argument_source_selectors", callee.ident.span());
                }
            }
            let mut segments = path.path.segments.iter().rev();
            if let (Some(method), Some(owner)) = (segments.next(), segments.next()) {
                if method.ident == "select_condition_actuals_v1" && owner.ident == "local_call_flow" {
                    self.hit("conditional_argument_preparation_owners", method.ident.span());
                }
                if method.ident == "with_keys" && owner.ident == "BindingSsaBuilderV1" {
                    self.hit("function_binding_ssa_constructors", method.ident.span());
                }
                if method.ident == "from_admitted_target_v1"
                    && owner.ident == "DynamicInvocationSourceLoanV1"
                    && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
                {
                    self.hit("expression_dynamic_argument_loan_issuers", method.ident.span());
                }
                if method.ident == "forward"
                    && self.expand(&owner.ident.to_string()).contains("StaticArgumentTransportV1")
                    && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
                {
                    self.hit("static_argument_transport_owners", method.ident.span());
                }
            }
            let keys: BTreeSet<_> = self
                .names(&path.path)
                .iter()
                .filter_map(|name| Self::analysis_key(name))
                .collect();
            if !keys.is_empty() {
                for key in keys {
                    self.hit(key, path.path.segments.last().unwrap().ident.span());
                }
                for arg in &item.args {
                    self.visit_expr(arg);
                }
                return;
            }
        }
        visit::visit_expr_call(self, item);
    }
    fn visit_expr_method_call(&mut self, item: &'a syn::ExprMethodCall) {
        if test_only(&item.attrs) {
            return;
        }
        let method = item.method.to_string();
        if method == "ordered_bindings_in_context"
            && (self.path.ends_with("lexical_argument_expression.rs")
                || self.path.ends_with("lexical_argument_expression_validation.rs"))
        {
            self.hit("computed_argument_normal_order_assemblers", item.method.span());
        }
        if method == "read"
            && (self.path.ends_with("home_prefix_source_loop_dynamic.rs")
                || self.path.ends_with("home_prefix_borrowed_nullable.rs"))
            && matches!(item.receiver.as_ref(), Expr::Path(receiver) if receiver.path.is_ident("flow"))
        {
            self.hit("dynamic_local_reaching_read_owners", item.method.span());
        }
        if method == "observe_snapshot_binding_v1" && self.path.ends_with("if_observation.rs") {
            self.hit("if_arm_snapshot_reads", item.method.span());
        }
        if method == "filter" && self.path.ends_with("source_loop_execution.rs")
            && matches!(item.receiver.as_ref(), Expr::MethodCall(iter)
                if iter.method == "iter" && matches!(iter.receiver.as_ref(), Expr::Field(field)
                    if matches!(&field.member, syn::Member::Named(member) if member == "returns")))
        {
            self.hit("loop_carrier_snapshot_scans", item.method.span());
        }
        if self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package") {
            if method == "contains_key" {
                if let Expr::Field(field) = item.receiver.as_ref() {
                    if let syn::Member::Named(name) = &field.member {
                        if matches!(name.to_string().as_str(), "comparisons" | "multiplications" | "integer_literals") {
                            self.hit("borrowed_materialization_duplicate_owners", item.method.span());
                        }
                    }
                }
            }
            if method == "as_ref"
                && matches!(item.receiver.as_ref(), Expr::Field(field)
                    if matches!(&field.member, syn::Member::Named(name) if name == "borrowed_formal_source"))
            {
                self.hit("borrowed_ingress_inline_reads", item.method.span());
            }
            if method == "filter"
                && matches!(item.receiver.as_ref(), Expr::MethodCall(call) if call.method == "exact_rows")
            {
                if let Some(Expr::Closure(predicate)) = item.args.first() {
                    fn compares_site(expr: &Expr) -> bool {
                        match expr {
                            Expr::Binary(binary) if matches!(binary.op, syn::BinOp::Eq(_)) => {
                                let is_call = |operand: &Expr| match operand {
                                    Expr::Field(field) => matches!(&field.member,
                                        syn::Member::Named(name) if name == "call"),
                                    Expr::Reference(reference) => matches!(reference.expr.as_ref(),
                                        Expr::Field(field) if matches!(&field.member,
                                            syn::Member::Named(name) if name == "call")),
                                    _ => false,
                                };
                                is_call(&binary.left) || is_call(&binary.right)
                            }
                            Expr::Binary(binary) if matches!(binary.op, syn::BinOp::And(_)) => {
                                compares_site(&binary.left) || compares_site(&binary.right)
                            }
                            _ => false,
                        }
                    }
                    if compares_site(&predicate.body) {
                        self.hit("incoming_site_inline_filters", item.method.span());
                    }
                }
            }
        }
        if let Some(key) = Self::analysis_key(&method) {
            self.hit(key, item.method.span());
        }
        match method.as_str() {
            "branch_join" if self.path.file_name().and_then(|name| name.to_str()).is_some_and(
                |name| name.starts_with("home_prefix_source_loop_"))
            => {
                self.hit("ordinary_branch_carrier_join_owners", item.method.span());
            }
            "method_call_source_v1" if self.path.ends_with("home_prefix_source_loop_verify.rs") => {
                self.hit("source_loop_original_call_lookups", item.method.span());
            }
            "identity_phi_binding_v1" if self.path.ends_with("materialized_values.rs") => {
                self.hit("builder_loop_point_phi_lookups", item.method.span());
            }
            _ => {}
        }
        visit::visit_expr_method_call(self, item);
    }
    fn visit_expr_block(&mut self, item: &'a syn::ExprBlock) {
        if !test_only(&item.attrs) {
            visit::visit_expr_block(self, item);
        }
    }
    fn visit_local(&mut self, item: &'a syn::Local) {
        if test_only(&item.attrs) {
            return;
        }
        match &item.init {
            // `let [a, b] = fixed_array;` destructures a fixed-size array: not a shape branch.
            Some(init) if init.diverge.is_none() => {
                self.visit_expr(&init.expr);
            }
            None => {}
            Some(_) => visit::visit_local(self, item),
        }
    }
    fn visit_expr_binary(&mut self, item: &'a syn::ExprBinary) {
        if matches!(item.op, syn::BinOp::And(_) | syn::BinOp::Or(_))
            && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
        {
            let mut left = BTreeMap::new();
            let mut right = BTreeMap::new();
            collect_call_site_key_checks(&item.left, &mut left);
            collect_call_site_key_checks(&item.right, &mut right);
            for (receiver, [left_sites, left_keys]) in left {
                let Some([right_sites, right_keys]) = right.get(&receiver).copied() else {
                    continue;
                };
                let paired = (left_sites + right_sites).min(left_keys + right_keys);
                let already_paired = left_sites.min(left_keys) + right_sites.min(right_keys);
                for _ in already_paired..paired {
                    self.hit("original_object_return_call_site_key_checks", item.op.span());
                }
            }
            let mut rows = BTreeMap::new();
            collect_call_identity_comparisons(&item.left, &mut rows);
            collect_call_identity_comparisons(&item.right, &mut rows);
            if rows.values().any(|bits| *bits == 7) {
                self.hit("exact_original_call_identity_owners", item.op.span());
            }
        }
        if matches!(item.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_))
            && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
        {
            let mut rows = BTreeMap::new();
            collect_call_site_key_operand(&item.left, &mut rows);
            collect_call_site_key_operand(&item.right, &mut rows);
            for [sites, keys] in rows.into_values() {
                for _ in 0..sites.min(keys) {
                    self.hit("original_object_return_call_site_key_checks", item.op.span());
                }
            }
        }
        if matches!(item.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_))
            && ((is_len_call(&item.left) && positive_int_literal(&item.right))
                || (is_len_call(&item.right) && positive_int_literal(&item.left)))
        {
            self.hit("shape_len_literal_compares", item.op.span());
        }
        visit::visit_expr_binary(self, item);
    }
    fn visit_expr_match(&mut self, item: &'a syn::ExprMatch) {
        if is_len_call(&item.expr)
            && item
                .arms
                .iter()
                .any(|arm| matches!(arm.pat, syn::Pat::Lit(_) | syn::Pat::Range(_)))
        {
            self.hit("shape_len_matches", item.match_token.span);
        }
        visit::visit_expr_match(self, item);
    }
    fn visit_pat_struct(&mut self, item: &'a syn::PatStruct) {
        let mut names = item.path.segments.iter().rev();
        if names.next().is_some_and(|part| part.ident == "CallArgument")
            && names.next().is_some_and(|part| part.ident == "ExpressionPlanRootV1")
            && self.path.components().any(|part| part.as_os_str() == "normal_callable_semantic_package")
        {
            self.hit("call_argument_plan_inline_patterns", item.path.span());
        }
        visit::visit_pat_struct(self, item);
    }
    fn visit_pat_slice(&mut self, item: &'a syn::PatSlice) {
        if !item
            .elems
            .iter()
            .any(|pat| matches!(pat, syn::Pat::Rest(_)))
        {
            self.hit("shape_exact_slice_patterns", item.bracket_token.span.open());
        }
        visit::visit_pat_slice(self, item);
    }
    fn visit_expr_path(&mut self, item: &'a syn::ExprPath) {
        if test_only(&item.attrs) {
            return;
        }
        let last = item.path.segments.last().unwrap().ident.to_string();
        if self
            .expand(&last)
            .iter()
            .any(|name| Self::analysis_key(name).is_some())
        {
            self.hit(
                "analysis_function_references",
                item.path.segments.last().unwrap().ident.span(),
            );
        }
        visit::visit_expr_path(self, item);
    }
    fn visit_macro(&mut self, item: &'a syn::Macro) {
        if item.path.is_ident("matches") {
            let parse = |input: syn::parse::ParseStream<'_>| {
                let subject: Expr = input.parse()?;
                input.parse::<Token![,]>()?;
                let pattern = syn::Pat::parse_multi_with_leading_vert(input)?;
                let guard = if input.peek(Token![if]) {
                    input.parse::<Token![if]>()?;
                    Some(input.parse::<Expr>()?)
                } else {
                    None
                };
                input.parse::<Option<Token![,]>>()?;
                Ok((subject, pattern, guard))
            };
            if let Ok((subject, pattern, guard)) = parse.parse2(item.tokens.clone()) {
                if whole_shape_pattern(&pattern) {
                    self.hit("shape_nested_matches", item.path.segments[0].ident.span());
                }
                self.visit_pat(&pattern);
                self.visit_expr(&subject);
                if let Some(guard) = &guard {
                    self.visit_expr(guard);
                }
                return;
            }
        }
        // Parsing expressions never turns Pat::Struct into Expr::Struct.
        if let Ok(expr) = syn::parse2::<Expr>(item.tokens.clone()) {
            self.visit_expr(&expr);
            return;
        }
        if let Ok(args) = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated
            .parse2(item.tokens.clone())
        {
            for expr in args {
                self.visit_expr(&expr);
            }
            return;
        }
        let tokens = &item.tokens;
        if let Ok(block) = syn::parse2::<syn::Block>(quote::quote!({ #tokens })) {
            self.visit_block(&block);
            return;
        }
        self.opaque_forms(
            item.tokens.clone(),
            item.path.segments.last().unwrap().ident.span(),
        );
    }
}
// Public wire symbols are distinct from AST parsing and the physical C vocabulary.
struct WireSymbols<'a> {
    source: &'a Path,
    symbols: &'a BTreeSet<String>,
    macros: BTreeMap<String, usize>,
    duplicate: Option<String>,
}

impl<'a> Visit<'a> for WireSymbols<'_> {
    fn visit_item(&mut self, item: &'a syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_macro(&mut self, item: &'a syn::ItemMacro) {
        if let Some(name) = item.mac.path.get_ident() {
            let name = name.to_string();
            if matches!(
                name.as_str(),
                "binary_wire_symbols" | "compare_wire_symbols"
            ) {
                *self.macros.entry(name).or_default() += 1;
            }
        }
        visit::visit_item_macro(self, item);
    }

    fn visit_arm(&mut self, arm: &'a syn::Arm) {
        let pattern = arm.pat.to_token_stream().to_string();
        let body = arm.body.to_token_stream().to_string();
        let has_mir_variant = |text: &str| {
            ["BinaryOp ::", "CompareOp ::"]
                .iter()
                .any(|ty| text.contains(ty))
        };
        let has_wire_word = |text: &str| self.symbols.iter().any(|word| text.contains(word));
        if (has_mir_variant(&pattern) && has_wire_word(&body))
            || (has_wire_word(&pattern) && has_mir_variant(&body))
        {
            self.duplicate = Some(format!(
                "{}: duplicate public operator mapping",
                self.source.display()
            ));
        }
        visit::visit_arm(self, arm);
    }
}

fn wire_symbols(root: &Path) -> Result<(), String> {
    let owner = root.join("crates/hakorune_mir_core/src/types.rs");
    let owner_source = std::fs::read_to_string(&owner).map_err(|e| e.to_string())?;
    let owner_syntax = syn::parse_file(&owner_source).map_err(|e| e.to_string())?;
    let symbols: BTreeSet<_> = owner_syntax
        .items
        .into_iter()
        .filter_map(|item| {
            let syn::Item::Macro(item) = item else {
                return None;
            };
            let name = item.mac.path.get_ident()?.to_string();
            matches!(
                name.as_str(),
                "binary_wire_symbols" | "compare_wire_symbols"
            )
            .then_some(item.mac.tokens)
        })
        .flatten()
        .filter_map(|token| {
            if let proc_macro2::TokenTree::Literal(literal) = token {
                Some(literal.to_string())
            } else {
                None
            }
        })
        .collect();
    let mut paths = Vec::new();
    files(&root.join("src"), &mut paths, false)?;
    for entry in std::fs::read_dir(root.join("crates")).map_err(|e| e.to_string())? {
        let src = entry.map_err(|e| e.to_string())?.path().join("src");
        if src.is_dir() {
            files(&src, &mut paths, false)?;
        }
    }
    let mut owner_count = 0;
    for path in paths {
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let parsed = syn::parse_file(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut scan = WireSymbols {
            source: &path,
            symbols: &symbols,
            macros: BTreeMap::new(),
            duplicate: None,
        };
        scan.visit_file(&parsed);
        if let Some(duplicate) = scan.duplicate {
            return Err(duplicate);
        }
        if !scan.macros.is_empty() {
            if path != owner
                || scan.macros.get("binary_wire_symbols") != Some(&1)
                || scan.macros.get("compare_wire_symbols") != Some(&1)
            {
                return Err(format!(
                    "{}: unexpected public operator table definitions",
                    path.display()
                ));
            }
            owner_count += 1;
        }
    }
    if owner_count != 1 {
        return Err(format!(
            "public operator table owners: {owner_count}, expected 1"
        ));
    }
    println!("[mir-owner-count] public operator table: {owner_count} owner");
    Ok(())
}

fn runtime_reexport_aliases(root: &Path) -> Result<usize, String> {
    fn imports_runtime(tree: &syn::UseTree) -> bool {
        match tree {
            syn::UseTree::Path(path) => path.ident == "hakorune_runtime",
            syn::UseTree::Name(name) => name.ident == "hakorune_runtime",
            syn::UseTree::Rename(rename) => rename.ident == "hakorune_runtime",
            syn::UseTree::Group(group) => group.items.iter().any(imports_runtime),
            syn::UseTree::Glob(_) => false,
        }
    }
    #[derive(Default)]
    struct RuntimeReexports(usize);
    impl<'ast> Visit<'ast> for RuntimeReexports {
        fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
            if !matches!(item.vis, syn::Visibility::Inherited) && imports_runtime(&item.tree) {
                self.0 += 1;
            }
        }
    }

    let mut paths = Vec::new();
    files(&root.join("src"), &mut paths, true)?;
    paths.sort();
    let mut scan = RuntimeReexports::default();
    for path in paths {
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let file = syn::parse_file(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        scan.visit_file(&file);
    }
    Ok(scan.0)
}

const STRING_LAWS: &[(&str, &str)] = &[
    ("string_code_point_count_owners", "production chars().count() sites"),
    ("string_substring_clamp_owners", "substring functions imposing endpoint bounds"),
    ("string_forward_search_owners", "indexOf functions using primitive search"),
    ("string_backward_search_owners", "lastIndexOf functions using primitive search"),
];

#[derive(Default)]
struct StringLawSites {
    counts: [usize; 4],
}

impl StringLawSites {
    fn scan_body(&mut self, name: &syn::Ident, body: &syn::Block) {
        let name = name.to_string().to_ascii_lowercase().replace('_', "");
        let mut operations = StringLawOperations::default();
        operations.visit_block(body);
        self.counts[0] += operations.code_point_counts;
        if (name.contains("substring") || name == "clamprange")
            && (operations.position_bounds >= 2 || operations.swaps_endpoints)
        {
            self.counts[1] += 1;
        }
        if operations.searches && (name.contains("indexof") || name.contains("findsubstr")) {
            self.counts[if name.contains("lastindexof") || name.contains("rfind") { 3 } else { 2 }] += 1;
        }
    }
}

impl<'ast> Visit<'ast> for StringLawSites {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        self.scan_body(&function.sig.ident, &function.block);
        visit::visit_item_fn(self, function);
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        if !test_only(&function.attrs) {
            self.scan_body(&function.sig.ident, &function.block);
            visit::visit_impl_item_fn(self, function);
        }
    }
}

#[derive(Default)]
struct StringLawOperations {
    code_point_counts: usize,
    position_bounds: usize,
    swaps_endpoints: bool,
    searches: bool,
}

fn direct_slice_endpoint(expr: &Expr) -> bool {
    match expr {
        Expr::Path(path) => path.path.get_ident().is_some_and(|name| {
            matches!(name.to_string().as_str(), "start" | "end" | "from" | "to" | "st" | "en")
        }),
        Expr::MethodCall(call) if matches!(call.method.to_string().as_str(), "unwrap_or" | "min" | "max") => {
            direct_slice_endpoint(&call.receiver)
        }
        _ => false,
    }
}

impl<'ast> Visit<'ast> for StringLawOperations {
    fn visit_item(&mut self, _: &'ast syn::Item) {
        // Nested functions and impl items have their own bodies.
    }

    fn visit_expr(&mut self, expression: &'ast Expr) {
        if !expr_test_only(expression) {
            visit::visit_expr(self, expression);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let method = call.method.to_string();
        if method == "count"
            && matches!(&*call.receiver, Expr::MethodCall(source) if source.method == "chars")
        {
            self.code_point_counts += 1;
        }
        if matches!(method.as_str(), "clamp" | "min" | "max") && direct_slice_endpoint(&call.receiver) {
            self.position_bounds += 1;
        }
        if matches!(method.as_str(), "find" | "rfind" | "starts_with")
            && call.args.first().is_some_and(|arg| !matches!(arg, Expr::Closure(_)))
        {
            self.searches = true;
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Expr::Path(path) = &*call.func {
            if let Some(function) = path.path.segments.last() {
                if function.ident == "swap" {
                    self.swaps_endpoints = true;
                }
                if function.ident == "memchr" || function.ident == "memrchr" {
                    self.searches = true;
                }
            }
        }
        visit::visit_expr_call(self, call);
    }
}

fn string_law_counts(root: &Path) -> Result<[usize; 4], String> {
    let mut paths = Vec::new();
    for relative in ["src", "crates/hakorune_runtime/src", "crates/nyash_kernel/src"] {
        files(&root.join(relative), &mut paths, false)?;
    }
    paths.sort();
    let mut sites = StringLawSites::default();
    for path in paths {
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let file = syn::parse_file(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        sites.visit_file(&file);
    }
    Ok(sites.counts)
}

// Count LLVM definitions and the checked Map End call across the production
// shim fragments. The signature in a declaration grants no ownership.
const CONTAINER_PLACEMENT_WRITERS: [&str; 3] = [
    "define internal i32 @hako_direct_new_map(",
    "define internal i32 @hako_direct_new_array(",
    "define internal i32 @hako_direct_new_%s(",
];
const MAP_END_WRITERS: &str = r#" = call i32 @\"nyash.map.checked_end_v1\"("#;

fn map_physical_counts(root: &Path) -> Result<[usize; 2], String> {
    let mut counts = [0, 0];
    let paths = std::fs::read_dir(root.join("lang/c-abi/shims/published_mir"))
        .map_err(|error| error.to_string())?;
    for entry in paths {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().is_none_or(|ext| ext != "inc" && ext != "c") {
            continue;
        }
        let source = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        counts[0] += CONTAINER_PLACEMENT_WRITERS.iter().map(|pattern| source.matches(*pattern).count()).sum::<usize>();
        counts[1] += source.matches(MAP_END_WRITERS).count();
    }
    Ok(counts)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("[mir-owner-count] {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(
        args.next()
            .ok_or("usage: mir_owner_census ROOT [--details]")?,
    );
    let mode = args.next();
    if mode.as_deref() == Some("--wire-symbols") {
        return wire_symbols(&root);
    }
    let details = mode.as_deref() == Some("--details");
    let mut paths = Vec::new();
    files(&root.join("src/mir"), &mut paths, false)?;
    paths.sort();
    let mut totals: BTreeMap<_, usize> = PATTERNS.iter().map(|(key, _)| (*key, 0)).collect();
    let mut aliases = Aliases::default();
    let mut ledger = structure::LedgerFacts::default();
    for path in &paths {
        let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let file = syn::parse_file(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        aliases.visit_file(&file);
        ledger.collect(path, &file);
    }
    let mut structure_rows = structure::StructureCensus::new(ledger);
    for path in paths {
        let source =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = syn::parse_file(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut scan = Census {
            counts: PATTERNS.iter().map(|(key, _)| (*key, 0)).collect(),
            aliases: &aliases,
            impl_type: None,
            map_read_function: None,
            path: &path,
            details: Vec::new(),
        };
        scan.visit_file(&file);
        structure_rows.scan(&root, &path, &file, details);
        for (key, count) in scan.counts {
            *totals.get_mut(key).unwrap() += count;
        }
        if details {
            for line in scan.details {
                eprintln!("{line}");
            }
        }
    }
    println!(
        "runtime_reexport_aliases\t{}\tvisible use declarations re-exporting hakorune_runtime from src",
        runtime_reexport_aliases(&root)?,
    );
    for ((key, pattern), count) in STRING_LAWS.iter().zip(string_law_counts(&root)?) {
        println!("{key}\t{count}\t{pattern}");
    }
    let [placement, end] = map_physical_counts(&root)?;
    println!("counted_container_placement_writers\t{placement}\tLLVM definitions of direct Map and Array allocators");
    println!("checked_map_end_writers\t{end}\tLLVM calls that issue the checked Map payload End");
    for (key, pattern) in PATTERNS {
        println!("{key}\t{}\t{pattern}", totals[key]);
    }
    if details {
        structure_rows.print_details();
    }
    structure_rows.print();
    Ok(())
}
