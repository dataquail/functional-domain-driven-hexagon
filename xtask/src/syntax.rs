use std::collections::BTreeMap;

use proc_macro2::{Span, TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Item, LitStr, Token, UseTree};

use crate::tree::basename;

pub fn line_of(span: Span) -> usize {
    span.start().line.max(1)
}

pub fn is_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .meta
                .require_list()
                .is_ok_and(|list| tokens_contain_ident(&list.tokens, "test"))
    })
}

fn tokens_contain_ident(tokens: &TokenStream, wanted: &str) -> bool {
    tokens.clone().into_iter().any(|token| match token {
        TokenTree::Ident(ident) => ident == wanted,
        TokenTree::Group(group) => tokens_contain_ident(&group.stream(), wanted),
        _ => false,
    })
}

pub fn has_inner_forbid_unsafe(file: &syn::File) -> bool {
    file.attrs.iter().any(|attr| {
        matches!(attr.style, syn::AttrStyle::Inner(_))
            && attr.path().is_ident("forbid")
            && attr
                .meta
                .require_list()
                .is_ok_and(|list| tokens_contain_ident(&list.tokens, "unsafe_code"))
    })
}

pub fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

/// The module path of a source file inside its crate: `src/a/mod.rs` is `crate::a`,
/// `src/a/b.rs` is `crate::a::b`, `src/lib.rs` is `crate`.
pub fn module_path_of(path: &str) -> Vec<String> {
    let mut module = vec!["crate".to_owned()];
    let Some((_, inside)) = path.split_once("/src/") else {
        return module;
    };
    let parts: Vec<&str> = inside.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        if index + 1 == parts.len() {
            let stem = part.trim_end_matches(".rs");
            if !matches!(stem, "mod" | "lib" | "main") {
                module.push(stem.to_owned());
            }
        } else if !(index == 0 && *part == "bin") {
            module.push((*part).to_owned());
        }
    }
    module
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRef {
    pub path: String,
    pub line: usize,
}

/// Every path a file names: each leaf of every `use` tree (globs as `prefix::*`), and every
/// path in an expression, type, pattern or attribute, with `self::`/`super::` made
/// crate-absolute and `use` aliases expanded. Paths inside a macro's body are read when the
/// body parses as comma-separated expressions.
pub fn collect_paths(file: &syn::File, path: &str, include_tests: bool) -> Vec<PathRef> {
    let mut collector = PathCollector {
        module: module_path_of(path),
        aliases: BTreeMap::new(),
        found: Vec::new(),
        include_tests,
    };
    for item in &file.items {
        collector.collect_aliases(item);
    }
    collector.visit_file(file);
    collector.found
}

struct PathCollector {
    module: Vec<String>,
    aliases: BTreeMap<String, Vec<String>>,
    found: Vec<PathRef>,
    include_tests: bool,
}

impl PathCollector {
    fn collect_aliases(&mut self, item: &Item) {
        if let Item::Use(item_use) = item {
            let mut leaves = Vec::new();
            use_leaves(&item_use.tree, Vec::new(), &mut leaves);
            for (full, alias) in leaves {
                if let Some(alias) = alias {
                    let resolved = self.resolve(full);
                    self.aliases.insert(alias, resolved);
                }
            }
        }
    }

    fn resolve(&self, segments: Vec<String>) -> Vec<String> {
        let Some(first) = segments.first() else {
            return segments;
        };
        match first.as_str() {
            "self" => {
                let mut out = self.module.clone();
                out.extend(segments.into_iter().skip(1));
                out
            }
            "super" => {
                let mut out = self.module.clone();
                let mut rest = segments.into_iter().peekable();
                while rest.peek().is_some_and(|segment| segment == "super") {
                    rest.next();
                    if out.len() > 1 {
                        out.pop();
                    }
                }
                out.extend(rest);
                out
            }
            _ => match self.aliases.get(first) {
                Some(expansion) if expansion.last() != Some(first) || expansion.len() > 1 => {
                    let mut out = expansion.clone();
                    out.extend(segments.into_iter().skip(1));
                    out
                }
                _ => segments,
            },
        }
    }

    fn record(&mut self, segments: Vec<String>, line: usize) {
        let Some(first) = segments.first() else {
            return;
        };
        if segments.len() < 2 && !self.aliases.contains_key(first) {
            return;
        }
        let resolved = self.resolve(segments);
        self.found.push(PathRef {
            path: resolved.join("::"),
            line,
        });
    }
}

/// The leaves of a `use` tree: the full path, and the local name it binds when that name is
/// usable as a path prefix (a module or a rename).
fn use_leaves(tree: &UseTree, prefix: Vec<String>, out: &mut Vec<(Vec<String>, Option<String>)>) {
    match tree {
        UseTree::Path(path) => {
            let mut next = prefix;
            next.push(path.ident.to_string());
            use_leaves(&path.tree, next, out);
        }
        UseTree::Name(name) => {
            let ident = name.ident.to_string();
            if ident == "self" {
                let alias = prefix.last().cloned();
                out.push((prefix, alias));
            } else {
                let mut full = prefix;
                full.push(ident.clone());
                out.push((full, Some(ident)));
            }
        }
        UseTree::Rename(rename) => {
            let mut full = prefix;
            let ident = rename.ident.to_string();
            if ident != "self" {
                full.push(ident);
            }
            out.push((full, Some(rename.rename.to_string())));
        }
        UseTree::Glob(_) => {
            let mut full = prefix;
            full.push("*".to_owned());
            out.push((full, None));
        }
        UseTree::Group(group) => {
            for item in &group.items {
                use_leaves(item, prefix.clone(), out);
            }
        }
    }
}

impl<'ast> Visit<'ast> for PathCollector {
    fn visit_item(&mut self, item: &'ast Item) {
        if !self.include_tests && is_cfg_test(item_attrs(item)) {
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let line = line_of(item.use_token.span);
        let mut leaves = Vec::new();
        use_leaves(&item.tree, Vec::new(), &mut leaves);
        for (full, _) in leaves {
            if full.is_empty() {
                continue;
            }
            let resolved = self.resolve(full);
            self.found.push(PathRef {
                path: resolved.join("::"),
                line,
            });
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        let line = path
            .segments
            .first()
            .map_or(1, |segment| line_of(segment.ident.span()));
        if !segments.is_empty() {
            self.record(segments, line);
        }
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.visit_path(&mac.path);
        if let Ok(exprs) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for expr in &exprs {
                self.visit_expr(expr);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    pub line: usize,
}

/// Method calls, `Type::method(..)` calls and macro invocations whose last segment is banned.
pub fn banned_calls(file: &syn::File, methods: &[String], macros: &[String]) -> Vec<Site> {
    let mut visitor = BannedCalls {
        methods,
        macros,
        found: Vec::new(),
    };
    visitor.visit_file(file);
    visitor.found
}

struct BannedCalls<'a> {
    methods: &'a [String],
    macros: &'a [String],
    found: Vec<Site>,
}

impl<'ast> Visit<'ast> for BannedCalls<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_cfg_test(item_attrs(item)) {
            visit::visit_item(self, item);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let name = call.method.to_string();
        if self.methods.contains(&name) {
            self.found.push(Site {
                name: format!(".{name}()"),
                line: line_of(call.method.span()),
            });
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Expr::Path(func) = call.func.as_ref()
            && func.path.segments.len() >= 2
            && let Some(last) = func.path.segments.last()
        {
            let name = last.ident.to_string();
            if self.methods.contains(&name) {
                self.found.push(Site {
                    name: format!("::{name}()"),
                    line: line_of(last.ident.span()),
                });
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if let Some(last) = mac.path.segments.last() {
            let name = last.ident.to_string();
            if self.macros.contains(&name) {
                self.found.push(Site {
                    name: format!("{name}!"),
                    line: line_of(last.ident.span()),
                });
            }
        }
        if let Ok(exprs) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for expr in &exprs {
                self.visit_expr(expr);
            }
        }
    }
}

/// Every `async fn` signature outside `#[cfg(test)]` items.
pub fn async_fns(file: &syn::File) -> Vec<Site> {
    let mut visitor = AsyncFns { found: Vec::new() };
    visitor.visit_file(file);
    visitor.found
}

struct AsyncFns {
    found: Vec<Site>,
}

impl<'ast> Visit<'ast> for AsyncFns {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_cfg_test(item_attrs(item)) {
            visit::visit_item(self, item);
        }
    }

    fn visit_signature(&mut self, signature: &'ast syn::Signature) {
        if signature.asyncness.is_some() {
            self.found.push(Site {
                name: signature.ident.to_string(),
                line: line_of(signature.ident.span()),
            });
        }
        visit::visit_signature(self, signature);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringLiteral {
    pub value: String,
    pub line: usize,
}

/// Every string literal outside `#[cfg(test)]` items, including those inside macro bodies.
pub fn string_literals(file: &syn::File) -> Vec<StringLiteral> {
    let mut visitor = Literals { found: Vec::new() };
    visitor.visit_file(file);
    visitor.found
}

struct Literals {
    found: Vec<StringLiteral>,
}

impl Literals {
    fn scan_tokens(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Literal(literal) => {
                    if let Ok(parsed) = syn::parse_str::<LitStr>(&literal.to_string()) {
                        self.found.push(StringLiteral {
                            value: parsed.value(),
                            line: line_of(literal.span()),
                        });
                    }
                }
                TokenTree::Group(group) => self.scan_tokens(group.stream()),
                _ => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Literals {
    fn visit_item(&mut self, item: &'ast Item) {
        if !is_cfg_test(item_attrs(item)) {
            visit::visit_item(self, item);
        }
    }

    fn visit_lit_str(&mut self, literal: &'ast LitStr) {
        self.found.push(StringLiteral {
            value: literal.value(),
            line: line_of(literal.span()),
        });
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.scan_tokens(mac.tokens.clone());
    }
}

/// The `mod name;` declarations of a file (out-of-line modules only), with their attributes.
pub fn declared_modules(file: &syn::File) -> Vec<(String, bool, usize)> {
    file.items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(module) if module.content.is_none() => Some((
                module.ident.to_string(),
                is_cfg_test(&module.attrs),
                line_of(module.ident.span()),
            )),
            _ => None,
        })
        .collect()
}

pub fn file_stem(path: &str) -> &str {
    basename(path).trim_end_matches(".rs")
}

/// The line of every `unsafe` keyword in `text`, read as tokens so macro bodies count and
/// comments and strings do not.
pub fn unsafe_lines(text: &str) -> Vec<usize> {
    fn walk(stream: TokenStream, out: &mut Vec<usize>) {
        for token in stream {
            match token {
                TokenTree::Ident(ident) if ident == "unsafe" => out.push(line_of(ident.span())),
                TokenTree::Group(group) => walk(group.stream(), out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(stream) = text.parse::<TokenStream>() {
        walk(stream, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn paths(source: &str, path: &str) -> Vec<String> {
        let file = syn::parse_file(source).unwrap();
        collect_paths(&file, path, false)
            .into_iter()
            .map(|found| found.path)
            .collect()
    }

    #[test]
    fn module_paths_follow_the_file_layout() {
        assert_eq!(module_path_of("c/x/src/lib.rs"), vec!["crate"]);
        assert_eq!(module_path_of("c/x/src/a/mod.rs"), vec!["crate", "a"]);
        assert_eq!(module_path_of("c/x/src/a/b.rs"), vec!["crate", "a", "b"]);
    }

    #[test]
    fn use_trees_expand_to_leaves() {
        let found = paths("use a::{b::C, d as e, f::*, self};", "c/x/src/lib.rs");
        assert_eq!(found, vec!["a::b::C", "a::d", "a::f::*", "a"]);
    }

    #[test]
    fn fully_qualified_paths_are_collected() {
        let found = paths(
            "fn f() -> u8 { todos_domain::todo::root_ops::create() }",
            "c/x/src/lib.rs",
        );
        assert!(found.contains(&"todos_domain::todo::root_ops::create".to_owned()));
    }

    #[test]
    fn aliases_expand_to_what_they_name() {
        let found = paths(
            "use todos_domain as d;\nfn f() { d::todo::root_ops::create(); }",
            "c/x/src/lib.rs",
        );
        assert!(found.contains(&"todos_domain::todo::root_ops::create".to_owned()));
    }

    #[test]
    fn self_and_super_become_crate_absolute() {
        let found = paths(
            "use super::super::commands::x;\nuse self::y::Z;",
            "c/x/src/queries/list/handler.rs",
        );
        assert_eq!(
            found,
            vec![
                "crate::queries::commands::x",
                "crate::queries::list::handler::y::Z"
            ]
        );
    }

    #[test]
    fn macro_bodies_are_read_when_they_parse() {
        let found = paths(
            "fn f() { let _ = vec![todos_domain::todo::root_ops::create()]; }",
            "c/x/src/lib.rs",
        );
        assert!(found.contains(&"todos_domain::todo::root_ops::create".to_owned()));
    }

    #[test]
    fn cfg_test_items_are_skipped() {
        let found = paths(
            "#[cfg(test)]\nmod tests { use todos_domain::todo::root_ops; }",
            "c/x/src/lib.rs",
        );
        assert!(found.is_empty());
    }

    #[test]
    fn banned_calls_cover_methods_paths_and_macros() {
        let file = syn::parse_file(
            "fn f(x: Option<u8>) { x.unwrap(); Option::expect(x, \"\"); panic!(\"no\"); }",
        )
        .unwrap();
        let sites = banned_calls(
            &file,
            &["unwrap".into(), "expect".into()],
            &["panic".into()],
        );
        let names: Vec<String> = sites.into_iter().map(|site| site.name).collect();
        assert_eq!(names, vec![".unwrap()", "::expect()", "panic!"]);
    }

    #[test]
    fn string_literals_include_macro_bodies() {
        let file = syn::parse_file("fn f() { let _ = format!(\"SELECT {}\", 1); let _ = \"x\"; }")
            .unwrap();
        let values: Vec<String> = string_literals(&file)
            .into_iter()
            .map(|literal| literal.value)
            .collect();
        assert_eq!(values, vec!["SELECT {}", "x"]);
    }

    #[test]
    fn forbid_unsafe_is_an_inner_attribute() {
        assert!(has_inner_forbid_unsafe(
            &syn::parse_file("#![forbid(unsafe_code)]").unwrap()
        ));
        assert!(!has_inner_forbid_unsafe(
            &syn::parse_file("#![deny(unsafe_code)]").unwrap()
        ));
    }
}
