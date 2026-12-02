use std::collections::BTreeSet;

use proc_macro2::{TokenStream, TokenTree};
use syn::{Item, Type};

use super::Selector;
use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{GroupedRule, Manifest};
use crate::pattern::render;
use crate::syntax::{is_cfg_test, line_of};
use crate::tree::is_test_file;

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>, rules: &mut Vec<Box<dyn Rule>>) {
    for rule in &manifest.grouped {
        rules.push(Box::new(Grouped {
            selector: Selector::new(&rule.id, &rule.messages, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
}

/// Every `impl Message for X` is named in its tier's `*_group!` macro: a message left out of its
/// group compiles, but no bus routes it and no serializability check sees it.
struct Grouped {
    rule: GroupedRule,
    selector: Selector,
}

/// The types a file implements `Message` for, with their lines, inline modules included and
/// `#[cfg(test)]` ones skipped.
fn message_impls(items: &[Item], found: &mut Vec<(String, usize)>) {
    for item in items {
        match item {
            Item::Impl(implementation) => {
                let is_message = implementation.trait_.as_ref().is_some_and(|(path, _)| {
                    path.segments
                        .last()
                        .is_some_and(|segment| segment.ident == "Message")
                });
                if let (true, Type::Path(self_type)) = (is_message, &*implementation.self_ty)
                    && let Some(segment) = self_type.path.segments.last()
                {
                    found.push((segment.ident.to_string(), line_of(segment.ident.span())));
                }
            }
            Item::Mod(module) if !is_cfg_test(&module.attrs) => {
                if let Some((_, items)) = &module.content {
                    message_impls(items, found);
                }
            }
            _ => {}
        }
    }
}

fn idents(tokens: TokenStream, found: &mut BTreeSet<String>) {
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => {
                found.insert(ident.to_string());
            }
            TokenTree::Group(group) => idents(group.stream(), found),
            _ => {}
        }
    }
}

/// Every identifier inside the file's top-level `*_group!` macro invocations.
fn grouped_names(file: &syn::File) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in &file.items {
        if let Item::Macro(invocation) = item
            && invocation
                .mac
                .path
                .segments
                .last()
                .is_some_and(|segment| segment.ident.to_string().ends_with("_group"))
        {
            idents(invocation.mac.tokens.clone(), &mut names);
        }
    }
    names
}

impl Grouped {
    fn selected<'a>(
        &'a self,
        cx: &'a Cx<'_>,
    ) -> impl Iterator<Item = (&'a str, &'a syn::File, crate::pattern::Captures)> + 'a {
        cx.rust_files().filter_map(move |(path, file)| {
            if is_test_file(path) {
                return None;
            }
            self.selector
                .captures(path)
                .map(|captures| (path, file, captures))
        })
    }
}

impl Rule for Grouped {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "grouped"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, file, captures) in self.selected(cx) {
            let mut impls = Vec::new();
            message_impls(&file.items, &mut impls);
            if impls.is_empty() {
                continue;
            }
            let group_path = match render(&self.rule.group, &captures) {
                Ok(group_path) => group_path,
                Err(error) => {
                    out.push(self.finding(path, 1, error));
                    continue;
                }
            };
            let named = cx
                .parsed(&group_path)
                .map(grouped_names)
                .unwrap_or_default();
            for (message, line) in impls {
                if !named.contains(&message) {
                    out.push(self.finding(
                        path,
                        line,
                        format!("`{message}` implements Message but `{group_path}` does not name it in its group macro"),
                    ));
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        self.selected(cx).any(|(_, file, _)| {
            let mut impls = Vec::new();
            message_impls(&file.items, &mut impls);
            !impls.is_empty()
        })
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.path.clone(),
            content: self.rule.probe.source.clone(),
        }
    }
}

impl Grouped {
    fn finding(&self, file: &str, line: usize, detail: String) -> Finding {
        Finding {
            file: file.to_owned(),
            line,
            rule: self.rule.id.clone(),
            detail,
            message: self.rule.message.clone(),
        }
    }
}
