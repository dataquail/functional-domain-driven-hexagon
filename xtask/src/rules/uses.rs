use std::collections::BTreeSet;

use super::Selector;
use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{Manifest, UsesRule};
use crate::pattern::{Captures, Pattern, render};
use crate::tree::is_test_file;

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>, rules: &mut Vec<Box<dyn Rule>>) {
    for rule in &manifest.uses {
        rules.push(Box::new(Uses {
            selector: Selector::new(&rule.id, &rule.from, &rule.from_not, errors),
            rule: rule.clone(),
            compiled: std::sync::Mutex::default(),
        }));
    }
}

/// The intra-crate import rules: what a tier's source may name, by path — every `use` leaf and
/// every qualified path, aliases expanded.
struct Uses {
    rule: UsesRule,
    selector: Selector,
    /// Rendered template → compiled pattern; captures take a handful of values (one per module).
    compiled: std::sync::Mutex<std::collections::BTreeMap<String, Pattern>>,
}

impl Uses {
    fn compile_all(
        &self,
        templates: &[String],
        captures: &Captures,
    ) -> Result<Vec<Pattern>, String> {
        templates
            .iter()
            .map(|template| {
                let rendered = render(template, captures)?;
                let mut cache = self
                    .compiled
                    .lock()
                    .map_err(|_| "the pattern cache is poisoned".to_owned())?;
                if let Some(pattern) = cache.get(&rendered) {
                    return Ok(pattern.clone());
                }
                let pattern = Pattern::rust_path(&rendered)?;
                cache.insert(rendered, pattern.clone());
                Ok(pattern)
            })
            .collect()
    }
}

impl Uses {
    fn selected<'a>(
        &'a self,
        cx: &'a Cx<'_>,
    ) -> impl Iterator<Item = (&'a str, &'a syn::File, Captures)> + 'a {
        cx.rust_files().filter_map(move |(path, file)| {
            if !self.rule.include_tests && is_test_file(path) {
                return None;
            }
            self.selector
                .captures(path)
                .map(|captures| (path, file, captures))
        })
    }
}

impl Rule for Uses {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "uses"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, file, captures) in self.selected(cx) {
            let compiled = self
                .compile_all(&self.rule.deny, &captures)
                .and_then(|deny| {
                    self.compile_all(&self.rule.allow, &captures)
                        .map(|allow| (deny, allow))
                });
            let (deny, allow) = match compiled {
                Ok(patterns) => patterns,
                Err(error) => {
                    out.push(Finding {
                        file: path.to_owned(),
                        line: 1,
                        rule: self.rule.id.clone(),
                        detail: error,
                        message: self.rule.message.clone(),
                    });
                    continue;
                }
            };
            let mut reported = BTreeSet::new();
            for found in cx.paths_of(path, file, self.rule.include_tests).iter() {
                let denied = deny.iter().any(|pattern| pattern.is_match(&found.path));
                let allowed = allow.iter().any(|pattern| pattern.is_match(&found.path));
                if denied && !allowed && reported.insert((found.path.clone(), found.line)) {
                    out.push(Finding {
                        file: path.to_owned(),
                        line: found.line,
                        rule: self.rule.id.clone(),
                        detail: format!("`{}` is not reachable from here", found.path),
                        message: self.rule.message.clone(),
                    });
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        self.selected(cx).next().is_some()
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.path.clone(),
            content: self.rule.probe.source.clone(),
        }
    }
}
