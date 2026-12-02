use crate::engine::Rule;
use crate::manifest::Manifest;
use crate::pattern::{Captures, Pattern};

mod crates;
mod groups;
mod layout;
mod source;
mod sql;
mod uses;

/// A set of path patterns minus exceptions.
#[derive(Debug, Clone)]
pub struct Selector {
    include: Vec<Pattern>,
    exclude: Vec<Pattern>,
}

impl Selector {
    pub fn new(id: &str, include: &[String], exclude: &[String], errors: &mut Vec<String>) -> Self {
        let mut compile = |patterns: &[String]| {
            patterns
                .iter()
                .filter_map(|raw| match Pattern::path(raw) {
                    Ok(pattern) => Some(pattern),
                    Err(error) => {
                        errors.push(format!("[{id}] {error}"));
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let include = compile(include);
        let exclude = compile(exclude);
        if include.is_empty() {
            errors.push(format!("[{id}] selects no paths"));
        }
        Self { include, exclude }
    }

    pub fn captures(&self, path: &str) -> Option<Captures> {
        if self.exclude.iter().any(|pattern| pattern.is_match(path)) {
            return None;
        }
        self.include
            .iter()
            .find_map(|pattern| pattern.captures(path))
    }
}

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>) -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    crates::compile(manifest, errors, &mut rules);
    layout::compile(manifest, errors, &mut rules);
    source::compile(manifest, errors, &mut rules);
    groups::compile(manifest, errors, &mut rules);
    uses::compile(manifest, errors, &mut rules);
    sql::compile(manifest, errors, &mut rules);
    rules
}

#[cfg(test)]
mod tests;
