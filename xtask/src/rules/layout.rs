use std::rc::Rc;

use globset::{Glob, GlobSet, GlobSetBuilder};

use super::Selector;
use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{FolderRule, Manifest, ModTreeCheck, ModTreeRule, NamingCheck, RequiresRule};
use crate::pattern::{Pattern, is_snake_case, render};
use crate::syntax::declared_modules;
use crate::tree::{basename, normalize, parent_of};

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>, rules: &mut Vec<Box<dyn Rule>>) {
    let mut index = Vec::new();
    for folder in &manifest.folder {
        match Pattern::path(&folder.path) {
            Ok(pattern) => index.push((folder.id.clone(), pattern)),
            Err(error) => errors.push(format!("[{}] {error}", folder.id)),
        }
    }
    let index = Rc::new(FolderIndex { folders: index });
    for folder in &manifest.folder {
        rules.push(Box::new(FolderLayout {
            files: glob_set(&folder.id, &folder.files, errors),
            folders: glob_set(&folder.id, &folder.folders, errors),
            rule: folder.clone(),
            index: Rc::clone(&index),
        }));
    }
    for rule in &manifest.mod_tree {
        rules.push(Box::new(ModTree {
            selector: Selector::new(&rule.id, &rule.paths, &[], errors),
            rule: rule.clone(),
        }));
    }
    for rule in &manifest.requires {
        rules.push(Box::new(Requires {
            selector: Selector::new(&rule.id, &rule.files, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
    for rule in manifest
        .naming
        .iter()
        .filter(|rule| rule.check == NamingCheck::SnakeCase)
    {
        rules.push(Box::new(SnakeCase {
            selector: Selector::new(&rule.id, &rule.paths, &rule.except, errors),
            id: rule.id.clone(),
            message: rule.message.clone(),
            probe: rule.probe.path.clone(),
        }));
    }
}

fn glob_set(id: &str, globs: &[String], errors: &mut Vec<String>) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        match Glob::new(glob) {
            Ok(glob) => {
                builder.add(glob);
            }
            Err(error) => errors.push(format!("[{id}] {error}")),
        }
    }
    builder.build().unwrap_or_else(|error| {
        errors.push(format!("[{id}] {error}"));
        GlobSet::empty()
    })
}

struct FolderIndex {
    folders: Vec<(String, Pattern)>,
}

impl FolderIndex {
    /// The folder rule describing `dir`: the most literal matching pattern, the first declared on a tie.
    fn owner(&self, dir: &str) -> Option<&str> {
        let mut best: Option<(&str, usize)> = None;
        for (id, pattern) in &self.folders {
            if pattern.is_match(dir) && best.is_none_or(|(_, score)| pattern.specificity() > score)
            {
                best = Some((id, pattern.specificity()));
            }
        }
        best.map(|(id, _)| id)
    }
}

/// A closed set of file kinds and subfolders per folder: anything not listed is refused.
struct FolderLayout {
    rule: FolderRule,
    files: GlobSet,
    folders: GlobSet,
    index: Rc<FolderIndex>,
}

impl FolderLayout {
    fn finding(&self, file: &str, detail: String) -> Finding {
        Finding {
            file: file.to_owned(),
            line: 1,
            rule: self.rule.id.clone(),
            detail,
            message: self.rule.message.clone(),
        }
    }
}

impl Rule for FolderLayout {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "layout"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for dir in &cx.tree.dirs {
            if self.index.owner(dir) != Some(self.rule.id.as_str()) {
                continue;
            }
            for file in cx.tree.child_files(dir) {
                if !self.files.is_match(basename(file)) {
                    out.push(self.finding(
                        file,
                        format!("`{}` is not a file kind `{dir}/` admits", basename(file)),
                    ));
                }
            }
            for child in cx.tree.child_dirs(dir) {
                if !self.folders.is_match(basename(child)) {
                    out.push(self.finding(
                        child,
                        format!("`{}/` is not a folder `{dir}/` admits", basename(child)),
                    ));
                } else if self.index.owner(child).is_none() {
                    out.push(self.finding(
                        child,
                        format!(
                            "`{dir}/` admits `{}/`, but no [[folder]] rule describes what it holds",
                            basename(child)
                        ),
                    ));
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.tree
            .dirs
            .iter()
            .any(|dir| self.index.owner(dir) == Some(self.rule.id.as_str()))
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.clone(),
            content: String::new(),
        }
    }
}

/// Every source file is reachable through `mod` declarations, and a test module only under
/// `#[cfg(test)]`.
struct ModTree {
    rule: ModTreeRule,
    selector: Selector,
}

fn declarer_of(cx: &Cx<'_>, path: &str) -> (String, String) {
    let dir = parent_of(path);
    let (declaring_dir, name) = if basename(path) == "mod.rs" {
        (parent_of(dir), basename(dir))
    } else {
        (dir, crate::syntax::file_stem(path))
    };
    ["mod.rs", "lib.rs", "main.rs"]
        .iter()
        .map(|file| format!("{declaring_dir}/{file}"))
        .find(|candidate| cx.tree.files.contains_key(candidate))
        .map(|declarer| (declarer, name.to_owned()))
        .unwrap_or_else(|| (format!("{declaring_dir}/mod.rs"), name.to_owned()))
}

impl Rule for ModTree {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "mod-tree"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, file) in cx.rust_files() {
            if self.selector.captures(path).is_none() {
                continue;
            }
            match self.rule.check {
                ModTreeCheck::Declared => {
                    let name = basename(path);
                    if name == "lib.rs" || name == "main.rs" || path.contains("/src/bin/") {
                        continue;
                    }
                    let (declarer, module) = declarer_of(cx, path);
                    let declared = cx.parsed(&declarer).is_some_and(|parent| {
                        declared_modules(parent)
                            .iter()
                            .any(|(m, _, _)| *m == module)
                    });
                    if !declared {
                        out.push(Finding {
                            file: path.to_owned(),
                            line: 1,
                            rule: self.rule.id.clone(),
                            detail: format!("`{declarer}` does not declare `mod {module};`"),
                            message: self.rule.message.clone(),
                        });
                    }
                }
                ModTreeCheck::TestsAreCfgTest => {
                    for (module, cfg_test, line) in declared_modules(file) {
                        if module.ends_with("_test") && !cfg_test {
                            out.push(Finding {
                                file: path.to_owned(),
                                line,
                                rule: self.rule.id.clone(),
                                detail: format!("`mod {module};` is not under #[cfg(test)]"),
                                message: self.rule.message.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.rust_files()
            .any(|(path, _)| self.selector.captures(path).is_some())
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.path.clone(),
            content: self.rule.probe.source.clone(),
        }
    }
}

/// Sibling parity: a file of one stereotype owes files of others.
struct Requires {
    rule: RequiresRule,
    selector: Selector,
}

fn header_mentions(content: &str, word: &str) -> bool {
    content
        .lines()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| {
            let line = line.trim_start();
            line.starts_with("//") && line.to_lowercase().contains(&word.to_lowercase())
        })
}

impl Rule for Requires {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "requires"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for path in cx.tree.files.keys() {
            let Some(mut captures) = self.selector.captures(path) else {
                continue;
            };
            captures.insert("dir".to_owned(), parent_of(path).to_owned());
            for template in &self.rule.requires {
                let required = match render(template, &captures) {
                    Ok(required) => normalize(&required),
                    Err(error) => {
                        out.push(Finding {
                            file: path.clone(),
                            line: 1,
                            rule: self.rule.id.clone(),
                            detail: error,
                            message: self.rule.message.clone(),
                        });
                        continue;
                    }
                };
                match cx.tree.files.get(&required) {
                    None => out.push(Finding {
                        file: path.clone(),
                        line: 1,
                        rule: self.rule.id.clone(),
                        detail: format!(
                            "`{}` owes `{required}`, which does not exist",
                            basename(path)
                        ),
                        message: self.rule.message.clone(),
                    }),
                    Some(content) => {
                        if let Some(word) = &self.rule.header_mentions
                            && !header_mentions(content, word)
                        {
                            out.push(Finding {
                                file: required.clone(),
                                line: 1,
                                rule: self.rule.id.clone(),
                                detail: format!(
                                    "`{required}` must open with a `//` comment naming where its {word} lives"
                                ),
                                message: self.rule.message.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.tree
            .files
            .keys()
            .any(|path| self.selector.captures(path).is_some())
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.path.clone(),
            content: self.rule.probe.source.clone(),
        }
    }
}

/// Concept folders and stereotype files are snake_case.
struct SnakeCase {
    id: String,
    message: String,
    selector: Selector,
    probe: String,
}

impl SnakeCase {
    fn subjects<'a>(&'a self, cx: &'a Cx<'_>) -> impl Iterator<Item = (&'a str, String)> + 'a {
        let files = cx
            .tree
            .files
            .keys()
            .filter(|path| path.ends_with(".rs"))
            .map(|path| (path.as_str(), crate::syntax::file_stem(path).to_owned()));
        let dirs = cx
            .tree
            .dirs
            .iter()
            .map(|dir| (dir.as_str(), basename(dir).to_owned()));
        files
            .chain(dirs)
            .filter(|(path, _)| self.selector.captures(path).is_some())
    }
}

impl Rule for SnakeCase {
    fn id(&self) -> &str {
        &self.id
    }

    fn family(&self) -> &'static str {
        "naming"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, name) in self.subjects(cx) {
            if !is_snake_case(&name) {
                out.push(Finding {
                    file: path.to_owned(),
                    line: 1,
                    rule: self.id.clone(),
                    detail: format!("`{name}` is not snake_case"),
                    message: self.message.clone(),
                });
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        self.subjects(cx).next().is_some()
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.probe.clone(),
            content: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_comment_must_name_the_word() {
        assert!(header_mentions(
            "// Coverage: Playwright\nfn x() {}",
            "coverage"
        ));
        assert!(!header_mentions("fn x() {}\n// coverage", "coverage"));
        assert!(!header_mentions("// a comment", "coverage"));
    }
}
