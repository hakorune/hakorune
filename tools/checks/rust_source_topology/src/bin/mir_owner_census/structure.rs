//! Structure rows (GR-1): the shape of the ordinary-new claim ledger, the files
//! that write it, the Resolve files that construct MIR instructions, and the
//! lowering entries of blueprint §22. The guard lets these rows only go down.
//! A syntax count, not a proof: it finds growth, it does not decide correctness.
use super::{expr_test_only, item_test_only, test_only};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use syn::parse::Parser;
use syn::visit::{self, Visit};
use syn::{Expr, Member, Pat, Token};

pub(crate) const LEDGER: &str = "OrdinaryNewClaimLedgerV1";
const PACKAGE: &str = "src/mir/normal_callable_semantic_package";
const RESOLVE_DIRS: [&str; 3] = [
    "src/mir/resolved_semantics",
    "src/mir/resolved_control_flow",
    "src/mir/normal_callable_semantic_package",
];
const LOWER_SCOPE: &str = "src/mir/builder";
// Interior-mutability and collection calls that change the value held in a field.
const MUTATING_CALLS: &[&str] = &[
    "borrow_mut",
    "try_borrow_mut",
    "replace",
    "replace_with",
    "set",
    "take",
    "swap",
    "get_or_init",
    "get_or_try_init",
    "get_mut",
    "insert",
    "push",
    "remove",
    "clear",
    "extend",
    "entry",
    "retain",
    "append",
    "pop_first",
    "pop_last",
];
const KINDS: &[(&str, &str)] = &[
    ("If", "if"),
    ("Loop", "loop"),
    ("LoopRange", "loop"),
    ("MethodCall", "call"),
    ("FunctionCall", "call"),
    ("Call", "call"),
    ("FromCall", "call"),
    ("ExplicitExternCall", "call"),
];
const VALUE_KINDS: &[&str] = &[
    "Literal",
    "Variable",
    "UnaryOp",
    "BinaryOp",
    "MethodCall",
    "FieldAccess",
    "Index",
    "New",
    "This",
    "Me",
    "FromCall",
    "ThisField",
    "MeField",
    "FunctionCall",
    "Call",
    "ArrayLiteral",
    "MapLiteral",
    "RecordLiteral",
    "BlockExpr",
    "MatchExpr",
    "ExplicitExternCall",
    "CheckExpr",
    "AwaitExpression",
    "QMarkPropagate",
];

pub(crate) const ROWS: &[(&str, &str)] = &[
    ("ordinary_new_claim_ledger_fields", "named fields of the OrdinaryNewClaimLedgerV1 struct"),
    ("ordinary_new_claim_ledger_methods", "fns of non-trait impls of OrdinaryNewClaimLedgerV1, test items excluded"),
    ("ordinary_new_claim_ledger_writer_files", "src/mir files that write a ledger field in the package or call a ledger method that writes"),
    ("resolve_instruction_constructor_files", "Resolve files that build a MirInstruction::X value in expression position"),
    ("lowering_entries_expression", "builder matches that lower at least three value-expression ASTNode kinds"),
    ("lowering_entries_call", "builder match arms or early ifs that lower a call ASTNode kind"),
    ("lowering_entries_if", "builder match arms or early ifs that lower ASTNode::If"),
    ("lowering_entries_loop", "builder match arms or early ifs that lower ASTNode::Loop or LoopRange"),
];

struct Method {
    file: std::path::PathBuf,
    name: String,
    mut_receiver: bool,
    body: syn::Block,
}

/// Facts gathered over all production files before any file is judged.
#[derive(Default)]
pub(crate) struct LedgerFacts {
    fields: BTreeSet<String>,
    field_rows: usize,
    methods: Vec<Method>,
    other_fn_names: BTreeSet<String>,
    current: std::path::PathBuf,
}

impl LedgerFacts {
    pub(crate) fn collect(&mut self, path: &Path, file: &syn::File) {
        self.current = path.to_path_buf();
        let mut scan = LedgerScan { facts: self };
        scan.visit_file(file);
    }

    /// Ledger methods that write a field, directly or through another ledger method.
    /// Only names no other src/mir function shares are matched at call sites.
    fn mutating_names(&self) -> BTreeSet<String> {
        let mut mutating: BTreeSet<String> = self
            .methods
            .iter()
            .filter(|m| {
                m.mut_receiver || {
                    let mut w = SelfWrites {
                        fields: &self.fields,
                        hit: false,
                        calls: BTreeSet::new(),
                    };
                    w.visit_block(&m.body);
                    w.hit
                }
            })
            .map(|m| m.name.clone())
            .collect();
        let calls: Vec<(String, BTreeSet<String>)> = self
            .methods
            .iter()
            .map(|m| {
                let mut w = SelfWrites {
                    fields: &self.fields,
                    hit: false,
                    calls: BTreeSet::new(),
                };
                w.visit_block(&m.body);
                (m.name.clone(), w.calls)
            })
            .collect();
        loop {
            let before = mutating.len();
            for (name, called) in &calls {
                if !mutating.contains(name) && called.iter().any(|c| mutating.contains(c)) {
                    mutating.insert(name.clone());
                }
            }
            if mutating.len() == before {
                break;
            }
        }
        mutating.retain(|name| !self.other_fn_names.contains(name));
        mutating
    }
}

struct LedgerScan<'f> {
    facts: &'f mut LedgerFacts,
}

fn last_ident(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

impl<'a> Visit<'a> for LedgerScan<'_> {
    fn visit_item(&mut self, item: &'a syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }
    fn visit_item_struct(&mut self, item: &'a syn::ItemStruct) {
        if item.ident == LEDGER {
            for field in &item.fields {
                if let Some(ident) = &field.ident {
                    self.facts.fields.insert(ident.to_string());
                    self.facts.field_rows += 1;
                }
            }
        }
    }
    fn visit_item_impl(&mut self, item: &'a syn::ItemImpl) {
        let ledger = item.trait_.is_none()
            && matches!(&*item.self_ty, syn::Type::Path(t) if last_ident(&t.path).as_deref() == Some(LEDGER));
        for impl_item in &item.items {
            if let syn::ImplItem::Fn(function) = impl_item {
                if test_only(&function.attrs) {
                    continue;
                }
                if ledger {
                    let receiver = function.sig.receiver();
                    self.facts.methods.push(Method {
                        file: self.facts.current.clone(),
                        name: function.sig.ident.to_string(),
                        mut_receiver: receiver
                            .is_some_and(|r| r.reference.is_some() && r.mutability.is_some()),
                        body: function.block.clone(),
                    });
                } else {
                    self.facts
                        .other_fn_names
                        .insert(function.sig.ident.to_string());
                }
                self.visit_block(&function.block);
            }
        }
    }
    fn visit_item_fn(&mut self, item: &'a syn::ItemFn) {
        self.facts.other_fn_names.insert(item.sig.ident.to_string());
        visit::visit_item_fn(self, item);
    }
    fn visit_trait_item_fn(&mut self, item: &'a syn::TraitItemFn) {
        if !test_only(&item.attrs) {
            self.facts.other_fn_names.insert(item.sig.ident.to_string());
            visit::visit_trait_item_fn(self, item);
        }
    }
}

fn is_self(expr: &Expr) -> bool {
    matches!(expr, Expr::Path(p) if p.path.is_ident("self"))
}

fn field_name<'e>(expr: &'e Expr, fields: &BTreeSet<String>) -> Option<&'e Expr> {
    match expr {
        Expr::Field(f) => match &f.member {
            Member::Named(name) if fields.contains(&name.to_string()) => Some(&f.base),
            _ => None,
        },
        _ => None,
    }
}

/// Macro bodies are visited as expressions (as the census does); `matches!`
/// patterns are not expressions and are skipped.
fn visit_macro_exprs<V: for<'b> Visit<'b>>(visitor: &mut V, item: &syn::Macro) {
    if item.path.is_ident("matches") {
        let parse = |input: syn::parse::ParseStream<'_>| {
            let subject: Expr = input.parse()?;
            input.parse::<Token![,]>()?;
            let _pattern = Pat::parse_multi_with_leading_vert(input)?;
            let guard = if input.peek(Token![if]) {
                input.parse::<Token![if]>()?;
                Some(input.parse::<Expr>()?)
            } else {
                None
            };
            input.parse::<Option<Token![,]>>()?;
            Ok((subject, guard))
        };
        if let Ok((subject, guard)) = parse.parse2(item.tokens.clone()) {
            visitor.visit_expr(&subject);
            if let Some(guard) = &guard {
                visitor.visit_expr(guard);
            }
        }
        return;
    }
    if let Ok(expr) = syn::parse2::<Expr>(item.tokens.clone()) {
        visitor.visit_expr(&expr);
    } else if let Ok(args) =
        syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated.parse2(item.tokens.clone())
    {
        for expr in &args {
            visitor.visit_expr(expr);
        }
    }
}

/// Writes to `self.<field>` and calls of `self.m(..)` / `Self::m(..)` in a ledger method.
struct SelfWrites<'f> {
    fields: &'f BTreeSet<String>,
    hit: bool,
    calls: BTreeSet<String>,
}

impl<'a> Visit<'a> for SelfWrites<'_> {
    fn visit_expr_method_call(&mut self, item: &'a syn::ExprMethodCall) {
        if MUTATING_CALLS.contains(&item.method.to_string().as_str())
            && field_name(&item.receiver, self.fields).is_some_and(is_self)
        {
            self.hit = true;
        }
        if is_self(&item.receiver) {
            self.calls.insert(item.method.to_string());
        }
        visit::visit_expr_method_call(self, item);
    }
    fn visit_expr_call(&mut self, item: &'a syn::ExprCall) {
        if let Expr::Path(p) = &*item.func {
            let segments = &p.path.segments;
            if segments.len() == 2 && segments[0].ident == "Self" {
                self.calls.insert(segments[1].ident.to_string());
            }
        }
        visit::visit_expr_call(self, item);
    }
    fn visit_expr_assign(&mut self, item: &'a syn::ExprAssign) {
        if field_name(&item.left, self.fields).is_some_and(is_self) {
            self.hit = true;
        }
        visit::visit_expr_assign(self, item);
    }
    fn visit_expr_binary(&mut self, item: &'a syn::ExprBinary) {
        if compound_assign(&item.op) && field_name(&item.left, self.fields).is_some_and(is_self) {
            self.hit = true;
        }
        visit::visit_expr_binary(self, item);
    }
    fn visit_expr_reference(&mut self, item: &'a syn::ExprReference) {
        if item.mutability.is_some() && mut_borrowed_field(&item.expr, self.fields, true) {
            self.hit = true;
        }
        visit::visit_expr_reference(self, item);
    }
    fn visit_macro(&mut self, item: &'a syn::Macro) {
        visit_macro_exprs(self, item);
    }
}

fn compound_assign(op: &syn::BinOp) -> bool {
    use syn::BinOp::*;
    matches!(
        op,
        AddAssign(_)
            | SubAssign(_)
            | MulAssign(_)
            | DivAssign(_)
            | RemAssign(_)
            | BitXorAssign(_)
            | BitAndAssign(_)
            | BitOrAssign(_)
            | ShlAssign(_)
            | ShrAssign(_)
    )
}

/// `&mut <path>.<field>...`: a ledger field reached from a plain path (only
/// field steps before it); with `self_only`, the path must be `self`.
fn mut_borrowed_field(expr: &Expr, fields: &BTreeSet<String>, self_only: bool) -> bool {
    fn plain(expr: &Expr, self_only: bool) -> bool {
        match expr {
            Expr::Path(p) => !self_only || p.path.is_ident("self"),
            Expr::Field(f) if !self_only => plain(&f.base, false),
            _ => false,
        }
    }
    let mut current = expr;
    loop {
        if let Some(base) = field_name(current, fields) {
            if plain(base, self_only) {
                return true;
            }
        }
        current = match current {
            Expr::Field(f) => &f.base,
            Expr::MethodCall(m) => &m.receiver,
            Expr::Index(i) => &i.expr,
            Expr::Paren(p) => &p.expr,
            _ => return false,
        };
    }
}

/// Per-file rows, judged after `LedgerFacts` is complete.
pub(crate) struct FileRows<'f> {
    facts: &'f LedgerFacts,
    mutating: &'f BTreeSet<String>,
    in_package: bool,
    in_resolve: bool,
    in_lower: bool,
    writes_ledger: bool,
    constructs_instruction: bool,
    entries: BTreeMap<&'static str, usize>,
}

pub(crate) struct StructureCensus {
    facts: LedgerFacts,
    mutating: BTreeSet<String>,
    totals: BTreeMap<&'static str, usize>,
}

impl StructureCensus {
    pub(crate) fn new(facts: LedgerFacts) -> Self {
        let mutating = facts.mutating_names();
        let mut totals: BTreeMap<&'static str, usize> = ROWS.iter().map(|(k, _)| (*k, 0)).collect();
        totals.insert("ordinary_new_claim_ledger_fields", facts.field_rows);
        totals.insert("ordinary_new_claim_ledger_methods", facts.methods.len());
        Self {
            facts,
            mutating,
            totals,
        }
    }

    pub(crate) fn scan(&mut self, root: &Path, path: &Path, file: &syn::File, details: bool) {
        let relative = path.strip_prefix(root).unwrap_or(path);
        let mut rows = FileRows {
            facts: &self.facts,
            mutating: &self.mutating,
            in_package: relative.starts_with(PACKAGE),
            in_resolve: RESOLVE_DIRS.iter().any(|d| relative.starts_with(d)),
            in_lower: relative.starts_with(LOWER_SCOPE),
            writes_ledger: false,
            constructs_instruction: false,
            entries: BTreeMap::new(),
        };
        rows.visit_file(file);
        let mut add = |key: &'static str, amount: usize| {
            *self.totals.get_mut(key).unwrap() += amount;
            if details && amount > 0 {
                eprintln!("{key}\t{}\t{amount}", relative.display());
            }
        };
        add(
            "ordinary_new_claim_ledger_writer_files",
            rows.writes_ledger as usize,
        );
        add(
            "resolve_instruction_constructor_files",
            rows.constructs_instruction as usize,
        );
        for (key, amount) in std::mem::take(&mut rows.entries) {
            add(key, amount);
        }
    }

    /// With --details: where the ledger methods are and which of them write.
    pub(crate) fn print_details(&self) {
        for method in &self.facts.methods {
            let writes = if self.mutating.contains(&method.name) {
                "writes"
            } else {
                "-"
            };
            eprintln!(
                "ordinary_new_claim_ledger_method\t{}\t{}\t{writes}",
                method.file.display(),
                method.name
            );
        }
    }

    pub(crate) fn print(&self) {
        for (key, pattern) in ROWS {
            println!("{key}\t{}\t{pattern}", self.totals[key]);
        }
    }
}

fn ast_variants(pattern: &Pat, out: &mut BTreeSet<String>) {
    fn from_path(path: &syn::Path, out: &mut BTreeSet<String>) {
        let n = path.segments.len();
        if n >= 2 && path.segments[n - 2].ident == "ASTNode" {
            out.insert(path.segments[n - 1].ident.to_string());
        }
    }
    match pattern {
        Pat::Struct(p) => from_path(&p.path, out),
        Pat::TupleStruct(p) => from_path(&p.path, out),
        Pat::Path(p) => from_path(&p.path, out),
        Pat::Ident(p) => {
            if let Some((_, sub)) = &p.subpat {
                ast_variants(sub, out);
            }
        }
        Pat::Or(p) => p.cases.iter().for_each(|c| ast_variants(c, out)),
        Pat::Tuple(p) => p.elems.iter().for_each(|c| ast_variants(c, out)),
        Pat::Paren(p) => ast_variants(&p.pat, out),
        Pat::Reference(p) => ast_variants(&p.pat, out),
        Pat::Slice(p) => p.elems.iter().for_each(|c| ast_variants(c, out)),
        _ => {}
    }
}

/// A call of a lowering function: lower_/build_/emit_/drive_/cf_/handle_/finish_,
/// `lower`/`build`, or a name containing `_with_port`.
#[derive(Default)]
struct LowersCall(bool);

fn lowering_name(name: &str) -> bool {
    [
        "lower_", "build_", "emit_", "drive_", "cf_", "handle_", "finish_",
    ]
    .iter()
    .any(|p| name.starts_with(p))
        || name == "lower"
        || name == "build"
        || name.contains("_with_port")
}

impl<'a> Visit<'a> for LowersCall {
    fn visit_expr_call(&mut self, item: &'a syn::ExprCall) {
        if let Expr::Path(p) = &*item.func {
            self.0 |= last_ident(&p.path).is_some_and(|n| lowering_name(&n));
        }
        visit::visit_expr_call(self, item);
    }
    fn visit_expr_method_call(&mut self, item: &'a syn::ExprMethodCall) {
        self.0 |= lowering_name(&item.method.to_string());
        visit::visit_expr_method_call(self, item);
    }
    fn visit_macro(&mut self, item: &'a syn::Macro) {
        visit_macro_exprs(self, item);
    }
}

fn lowers(expr: &Expr) -> bool {
    let mut v = LowersCall::default();
    v.visit_expr(expr);
    v.0
}

fn kind_of(variant: &str) -> Option<&'static str> {
    KINDS.iter().find(|(v, _)| *v == variant).map(|(_, k)| *k)
}

impl FileRows<'_> {
    fn entry(&mut self, variants: &BTreeSet<String>) {
        let kinds: BTreeSet<&'static str> = variants.iter().filter_map(|v| kind_of(v)).collect();
        for kind in kinds {
            let key = match kind {
                "if" => "lowering_entries_if",
                "loop" => "lowering_entries_loop",
                _ => "lowering_entries_call",
            };
            *self.entries.entry(key).or_default() += 1;
        }
    }
}

impl<'a> Visit<'a> for FileRows<'_> {
    fn visit_item(&mut self, item: &'a syn::Item) {
        if !item_test_only(item) {
            visit::visit_item(self, item);
        }
    }
    fn visit_impl_item_fn(&mut self, item: &'a syn::ImplItemFn) {
        if !test_only(&item.attrs) {
            visit::visit_impl_item_fn(self, item);
        }
    }
    fn visit_expr(&mut self, expression: &'a Expr) {
        if !expr_test_only(expression) {
            visit::visit_expr(self, expression);
        }
    }
    // Patterns are never instruction values or ledger writes.
    fn visit_pat(&mut self, _: &'a Pat) {}
    fn visit_macro(&mut self, item: &'a syn::Macro) {
        visit_macro_exprs(self, item);
    }
    fn visit_expr_method_call(&mut self, item: &'a syn::ExprMethodCall) {
        let method = item.method.to_string();
        if self.in_package
            && MUTATING_CALLS.contains(&method.as_str())
            && field_name(&item.receiver, &self.facts.fields).is_some()
        {
            self.writes_ledger = true;
        }
        if self.mutating.contains(&method) {
            self.writes_ledger = true;
        }
        visit::visit_expr_method_call(self, item);
    }
    fn visit_expr_call(&mut self, item: &'a syn::ExprCall) {
        if let Expr::Path(p) = &*item.func {
            if p.path.segments.len() >= 2
                && last_ident(&p.path).is_some_and(|n| self.mutating.contains(&n))
            {
                self.writes_ledger = true;
            }
        }
        visit::visit_expr_call(self, item);
    }
    fn visit_expr_assign(&mut self, item: &'a syn::ExprAssign) {
        if self.in_package && field_name(&item.left, &self.facts.fields).is_some() {
            self.writes_ledger = true;
        }
        visit::visit_expr_assign(self, item);
    }
    fn visit_expr_binary(&mut self, item: &'a syn::ExprBinary) {
        if self.in_package
            && compound_assign(&item.op)
            && field_name(&item.left, &self.facts.fields).is_some()
        {
            self.writes_ledger = true;
        }
        visit::visit_expr_binary(self, item);
    }
    fn visit_expr_reference(&mut self, item: &'a syn::ExprReference) {
        if self.in_package
            && item.mutability.is_some()
            && mut_borrowed_field(&item.expr, &self.facts.fields, false)
        {
            self.writes_ledger = true;
        }
        visit::visit_expr_reference(self, item);
    }
    fn visit_expr_path(&mut self, item: &'a syn::ExprPath) {
        let n = item.path.segments.len();
        if self.in_resolve && n >= 2 && item.path.segments[n - 2].ident == "MirInstruction" {
            self.constructs_instruction = true;
        }
        visit::visit_expr_path(self, item);
    }
    fn visit_expr_struct(&mut self, item: &'a syn::ExprStruct) {
        let n = item.path.segments.len();
        if self.in_resolve && n >= 2 && item.path.segments[n - 2].ident == "MirInstruction" {
            self.constructs_instruction = true;
        }
        visit::visit_expr_struct(self, item);
    }
    fn visit_expr_match(&mut self, item: &'a syn::ExprMatch) {
        if self.in_lower {
            let mut value_kinds = BTreeSet::new();
            for arm in &item.arms {
                let mut variants = BTreeSet::new();
                ast_variants(&arm.pat, &mut variants);
                if variants.is_empty() || !lowers(&arm.body) {
                    continue;
                }
                self.entry(&variants);
                value_kinds.extend(
                    variants
                        .into_iter()
                        .filter(|v| VALUE_KINDS.contains(&v.as_str())),
                );
            }
            if value_kinds.len() >= 3 {
                *self
                    .entries
                    .entry("lowering_entries_expression")
                    .or_default() += 1;
            }
        }
        visit::visit_expr_match(self, item);
    }
    fn visit_expr_if(&mut self, item: &'a syn::ExprIf) {
        if self.in_lower {
            let mut variants = BTreeSet::new();
            match &*item.cond {
                Expr::Macro(m) if m.mac.path.is_ident("matches") => {
                    let mut tokens = BTreeSet::new();
                    ast_tokens(m.mac.tokens.clone(), &mut tokens);
                    variants = tokens;
                }
                Expr::Let(l) => ast_variants(&l.pat, &mut variants),
                _ => {}
            }
            let then = Expr::Block(syn::ExprBlock {
                attrs: vec![],
                label: None,
                block: item.then_branch.clone(),
            });
            if !variants.is_empty() && lowers(&then) {
                self.entry(&variants);
            }
        }
        visit::visit_expr_if(self, item);
    }
}

/// `ASTNode :: X` anywhere in a token stream (the `matches!` operands).
fn ast_tokens(tokens: proc_macro2::TokenStream, out: &mut BTreeSet<String>) {
    let trees: Vec<_> = tokens.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        match tree {
            proc_macro2::TokenTree::Group(g) => ast_tokens(g.stream(), out),
            proc_macro2::TokenTree::Ident(id) if id == "ASTNode" => {
                if let (
                    Some(proc_macro2::TokenTree::Punct(a)),
                    Some(proc_macro2::TokenTree::Punct(b)),
                    Some(proc_macro2::TokenTree::Ident(v)),
                ) = (trees.get(i + 1), trees.get(i + 2), trees.get(i + 3))
                {
                    if a.as_char() == ':' && b.as_char() == ':' {
                        out.insert(v.to_string());
                    }
                }
            }
            _ => {}
        }
    }
}
