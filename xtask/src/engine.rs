use std::collections::BTreeMap;
use std::fmt;

use crate::manifest::{CrateKind, Manifest};
use crate::pattern::{Captures, Pattern, render};
use crate::rules;
use crate::tree::SourceTree;
use crate::workspace::{CrateInfo, DepInfo, DepKind, Workspace};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub rule: String,
    pub detail: String,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "error[{}]: {}", self.rule, self.detail)?;
        writeln!(f, "  --> {}:{}", self.file, self.line)?;
        write!(f, "  = help: {}", self.message)
    }
}

/// What a rule's probe plants, in memory for the load-time self-check and on disk in a
/// fixture copy for `arch-probes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mutation {
    /// A file (or, with a trailing `/`, an empty folder).
    WriteFile {
        path: String,
        content: String,
    },
    AddDependency {
        crate_dir: String,
        dependency: String,
        dev: bool,
        /// Features the new edge enables (`default-features` stays on).
        features: Vec<String>,
    },
    RenameWorkspaceDependency {
        crate_dir: String,
        dependency: String,
    },
    DropLints {
        crate_dir: String,
    },
    /// A workspace member at a path no crate kind declares.
    UndeclaredCrate {
        crate_dir: String,
    },
    /// A Cargo.toml in the tree that is not a workspace member.
    StrayManifest {
        crate_dir: String,
    },
    /// A crate whose root source is replaced by `content`.
    CrateRoot {
        crate_dir: String,
        content: String,
    },
}

pub struct Cx<'a> {
    pub tree: &'a SourceTree,
    pub workspace: &'a Workspace,
    pub parsed: BTreeMap<&'a str, Result<syn::File, String>>,
    pub shared: &'a Shared,
}

impl Cx<'_> {
    pub fn parsed(&self, path: &str) -> Option<&syn::File> {
        self.parsed
            .get(path)
            .and_then(|parsed| parsed.as_ref().ok())
    }

    pub fn rust_files(&self) -> impl Iterator<Item = (&str, &syn::File)> {
        self.parsed
            .iter()
            .filter_map(|(path, parsed)| parsed.as_ref().ok().map(|file| (*path, file)))
    }
}

pub struct CompiledKind {
    pub kind: CrateKind,
    pub path: Pattern,
}

pub struct Shared {
    pub schema_by_module: BTreeMap<String, String>,
    pub kinds: Vec<CompiledKind>,
}

impl Shared {
    /// The crate kind whose path selects `dir`, the most literal pattern winning.
    pub fn kind_of(&self, dir: &str) -> Option<(&CompiledKind, Captures)> {
        self.kinds
            .iter()
            .filter_map(|kind| kind.path.captures(dir).map(|captures| (kind, captures)))
            .max_by_key(|(kind, _)| kind.path.specificity())
    }

    /// Whether a package name is one some crate kind declares (a workspace crate).
    pub fn is_workspace_name(&self, name: &str) -> bool {
        self.kinds.iter().any(|kind| {
            kind.kind
                .package
                .as_deref()
                .and_then(|package| Pattern::path(&wildcard_captures(package)).ok())
                .is_some_and(|pattern| pattern.is_match(name))
        })
    }

    pub fn package_name_for(&self, dir: &str) -> String {
        self.kind_of(dir)
            .and_then(|(kind, captures)| {
                kind.kind
                    .package
                    .as_deref()
                    .and_then(|package| render(package, &captures).ok())
            })
            .unwrap_or_else(|| crate::tree::basename(dir).to_owned())
    }
}

fn wildcard_captures(template: &str) -> String {
    let mut out = String::new();
    let mut in_capture = false;
    for character in template.chars() {
        match character {
            '{' => in_capture = true,
            '}' => {
                in_capture = false;
                out.push('*');
            }
            other if !in_capture => out.push(other),
            _ => {}
        }
    }
    out
}

pub trait Rule {
    fn id(&self) -> &str;
    fn family(&self) -> &'static str;
    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>);
    /// Whether the rule selects anything in this input; a rule that selects nothing in the
    /// fixture is vacant there.
    fn selects(&self, cx: &Cx<'_>) -> bool;
    fn probe(&self) -> Mutation;
}

pub struct Engine {
    pub shared: Shared,
    pub rules: Vec<Box<dyn Rule>>,
}

/// The workspace, or — when `cargo metadata` itself refuses (a member glob matching a folder with
/// no Cargo.toml, a broken manifest) — an empty one and a finding saying why, so the tree rules
/// still run and name the folder.
pub fn workspace_or_finding(root: &std::path::Path) -> (Workspace, Option<Finding>) {
    match Workspace::load(root) {
        Ok(workspace) => (workspace, None),
        Err(error) => (
            Workspace::default(),
            Some(Finding {
                file: "Cargo.toml".to_owned(),
                line: 1,
                rule: "cargo-metadata".to_owned(),
                detail: error,
                message: "cargo cannot read the workspace, so no crate rule ran. A folder under \
                          crates/modules/<module>/ is a crate (with a Cargo.toml) or it does not \
                          belong there."
                    .to_owned(),
            }),
        ),
    }
}

impl Engine {
    /// Compiles the manifest and runs every rule against its own probe; a rule that does not
    /// reject its probe enforces nothing, so the engine refuses to load.
    pub fn load(text: &str) -> Result<Self, Vec<String>> {
        let manifest = Manifest::parse(text).map_err(|error| vec![error])?;
        let engine = Self::compile(manifest)?;
        let failures = engine.self_check();
        if failures.is_empty() {
            Ok(engine)
        } else {
            Err(failures)
        }
    }

    fn compile(manifest: Manifest) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut kinds = Vec::new();
        for kind in &manifest.crates {
            match Pattern::path(&kind.path) {
                Ok(path) => kinds.push(CompiledKind {
                    kind: kind.clone(),
                    path,
                }),
                Err(error) => errors.push(format!("[{}] {error}", kind.id)),
            }
        }
        let shared = Shared {
            schema_by_module: manifest.schema_by_module.clone(),
            kinds,
        };
        let rules = rules::compile(&manifest, &mut errors);
        let mut seen = BTreeMap::new();
        for rule in &rules {
            if let Some(previous) = seen.insert(rule.id().to_owned(), rule.family()) {
                errors.push(format!(
                    "rule id `{}` is declared twice ({previous} and {})",
                    rule.id(),
                    rule.family()
                ));
            }
        }
        if errors.is_empty() {
            Ok(Self { shared, rules })
        } else {
            Err(errors)
        }
    }

    pub fn check(&self, tree: &SourceTree, workspace: &Workspace) -> Vec<Finding> {
        let cx = self.context(tree, workspace);
        let mut findings = Vec::new();
        for (path, parsed) in &cx.parsed {
            if let Err(error) = parsed {
                findings.push(Finding {
                    file: (*path).to_owned(),
                    line: 1,
                    rule: "rust-parse".to_owned(),
                    detail: format!("the file does not parse: {error}"),
                    message: "Every rule reads the syntax tree, so a file that does not parse is \
                              checked by none of them. Make it compile."
                        .to_owned(),
                });
            }
        }
        for rule in &self.rules {
            rule.check(&cx, &mut findings);
        }
        findings.sort();
        findings.dedup();
        findings
    }

    pub fn check_rule(&self, id: &str, tree: &SourceTree, workspace: &Workspace) -> Vec<Finding> {
        let cx = self.context(tree, workspace);
        let mut findings = Vec::new();
        for rule in self.rules.iter().filter(|rule| rule.id() == id) {
            rule.check(&cx, &mut findings);
        }
        findings
    }

    pub fn vacant(&self, tree: &SourceTree, workspace: &Workspace) -> Vec<String> {
        let cx = self.context(tree, workspace);
        self.rules
            .iter()
            .filter(|rule| !rule.selects(&cx))
            .map(|rule| rule.id().to_owned())
            .collect()
    }

    fn context<'a>(&'a self, tree: &'a SourceTree, workspace: &'a Workspace) -> Cx<'a> {
        let parsed = tree
            .rust_files()
            .map(|(path, content)| (path, syn::parse_file(content).map_err(|e| e.to_string())))
            .collect();
        Cx {
            tree,
            workspace,
            parsed,
            shared: &self.shared,
        }
    }

    fn self_check(&self) -> Vec<String> {
        let mut failures = Vec::new();
        for rule in &self.rules {
            let mutation = rule.probe();
            let (tree, workspace) = self.plant_in_memory(&mutation);
            let findings = self.check_rule(rule.id(), &tree, &workspace);
            if findings.is_empty() {
                failures.push(format!(
                    "[{}] does not reject its own probe ({mutation:?}), so it enforces nothing; \
                     fix the rule's selector or its probe",
                    rule.id()
                ));
            }
        }
        failures
    }

    pub fn plant_in_memory(&self, mutation: &Mutation) -> (SourceTree, Workspace) {
        let mut tree = SourceTree::default();
        let mut workspace = Workspace::default();
        let synthetic = |dir: &str, deps: Vec<DepInfo>| CrateInfo {
            name: self.shared.package_name_for(dir),
            dir: dir.to_owned(),
            manifest: String::new(),
            lints_workspace: true,
            deps,
            roots: Vec::new(),
            features: BTreeMap::new(),
        };
        match mutation {
            Mutation::WriteFile { path, content } => match path.strip_suffix('/') {
                Some(dir) => tree.add_dir(dir),
                None => tree.add_file(path, content),
            },
            Mutation::AddDependency {
                crate_dir,
                dependency,
                dev,
                features,
            } => {
                let dep = DepInfo {
                    name: dependency.clone(),
                    kind: if *dev { DepKind::Dev } else { DepKind::Normal },
                    workspace: self.shared.is_workspace_name(dependency),
                    rename: None,
                    features: features.clone(),
                    default_features: true,
                };
                workspace.crates.push(synthetic(crate_dir, vec![dep]));
            }
            Mutation::RenameWorkspaceDependency {
                crate_dir,
                dependency,
            } => {
                let dep = DepInfo {
                    name: dependency.clone(),
                    kind: DepKind::Normal,
                    workspace: true,
                    rename: Some(format!("{}_alias", dependency.replace('-', "_"))),
                    features: Vec::new(),
                    default_features: true,
                };
                workspace.crates.push(synthetic(crate_dir, vec![dep]));
            }
            Mutation::DropLints { crate_dir } => {
                let mut info = synthetic(crate_dir, Vec::new());
                info.lints_workspace = false;
                workspace.crates.push(info);
            }
            Mutation::UndeclaredCrate { crate_dir } => {
                workspace.crates.push(synthetic(crate_dir, Vec::new()));
            }
            Mutation::StrayManifest { crate_dir } => {
                tree.add_file(&format!("{crate_dir}/Cargo.toml"), "[package]\n");
            }
            Mutation::CrateRoot { crate_dir, content } => {
                let root = format!("{crate_dir}/src/lib.rs");
                tree.add_file(&root, content);
                let mut info = synthetic(crate_dir, Vec::new());
                info.roots.push(root);
                workspace.crates.push(info);
            }
        }
        (tree, workspace)
    }
}
