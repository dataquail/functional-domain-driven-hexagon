use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cargo_metadata::{DependencyKind, MetadataCommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepKind {
    Normal,
    Dev,
    Build,
}

impl DepKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "dependency",
            Self::Dev => "dev-dependency",
            Self::Build => "build-dependency",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DepInfo {
    pub name: String,
    pub kind: DepKind,
    pub workspace: bool,
    pub rename: Option<String>,
    /// The features this dependency edge enables explicitly.
    pub features: Vec<String>,
    pub default_features: bool,
    pub optional: bool,
}

#[derive(Debug, Clone)]
pub struct CrateInfo {
    pub name: String,
    /// Repo-relative directory holding the crate's Cargo.toml.
    pub dir: String,
    pub manifest: String,
    pub lints_workspace: bool,
    pub deps: Vec<DepInfo>,
    /// Repo-relative paths of every target's root source file.
    pub roots: Vec<String>,
    /// The crate's `[features]` table.
    pub features: BTreeMap<String, Vec<String>>,
}

impl CrateInfo {
    /// Whether enabling `requested` (plus `default`, when `default_features`) turns `feature` on,
    /// following `[features]` entries transitively.
    pub fn enables(&self, requested: &[String], default_features: bool, feature: &str) -> bool {
        let mut pending: Vec<String> = requested.to_vec();
        if default_features {
            pending.push("default".to_owned());
        }
        let mut seen = BTreeSet::new();
        while let Some(next) = pending.pop() {
            if next == feature {
                return true;
            }
            if seen.insert(next.clone())
                && let Some(implied) = self.features.get(&next)
            {
                pending.extend(implied.iter().filter(|entry| !entry.contains('/')).cloned());
            }
        }
        false
    }
}

#[derive(Debug, Default, Clone)]
pub struct Workspace {
    pub crates: Vec<CrateInfo>,
}

impl Workspace {
    pub fn load(root: &Path) -> Result<Self, String> {
        let metadata = MetadataCommand::new()
            .manifest_path(root.join("Cargo.toml"))
            .no_deps()
            .exec()
            .map_err(|error| format!("cargo metadata: {error}"))?;
        let canonical_root = root
            .canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))?;
        let relative = |path: &Path| -> String {
            let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            canonical
                .strip_prefix(&canonical_root)
                .unwrap_or(&canonical)
                .to_string_lossy()
                .replace('\\', "/")
        };
        let members: BTreeSet<String> = metadata
            .workspace_packages()
            .iter()
            .map(|package| package.name.to_string())
            .collect();
        let mut crates = Vec::new();
        for package in metadata.workspace_packages() {
            let manifest_path = package.manifest_path.as_std_path();
            let manifest = std::fs::read_to_string(manifest_path)
                .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
            let dir = relative(manifest_path.parent().unwrap_or(manifest_path));
            let deps = package
                .dependencies
                .iter()
                .map(|dependency| DepInfo {
                    name: dependency.name.clone(),
                    kind: match dependency.kind {
                        DependencyKind::Development => DepKind::Dev,
                        DependencyKind::Build => DepKind::Build,
                        _ => DepKind::Normal,
                    },
                    workspace: dependency.path.is_some() && members.contains(&dependency.name),
                    rename: dependency.rename.clone(),
                    features: dependency.features.clone(),
                    default_features: dependency.uses_default_features,
                    optional: dependency.optional,
                })
                .collect();
            let roots = package
                .targets
                .iter()
                .map(|target| relative(target.src_path.as_std_path()))
                .collect();
            crates.push(CrateInfo {
                name: package.name.to_string(),
                lints_workspace: lints_workspace(&manifest),
                dir,
                manifest,
                deps,
                roots,
                features: package
                    .features
                    .iter()
                    .map(|(name, implied)| (name.clone(), implied.clone()))
                    .collect(),
            });
        }
        crates.sort_by(|a, b| a.dir.cmp(&b.dir));
        Ok(Self { crates })
    }
}

pub fn lints_workspace(manifest: &str) -> bool {
    manifest
        .parse::<toml::Table>()
        .ok()
        .and_then(|table| table.get("lints")?.as_table()?.get("workspace")?.as_bool())
        .unwrap_or(false)
}

/// The 1-based line of a manifest that declares `dependency`, or 1.
pub fn manifest_line(manifest: &str, dependency: &str) -> usize {
    manifest
        .lines()
        .position(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with(&format!("{dependency} "))
                || trimmed.starts_with(&format!("{dependency}="))
                || trimmed.starts_with(&format!("{dependency}."))
                || trimmed.contains(&format!("dependencies.{dependency}]"))
        })
        .map_or(1, |index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enables_follows_features_and_defaults() {
        let info = CrateInfo {
            name: "kernel".to_owned(),
            dir: "crates/kernel".to_owned(),
            manifest: String::new(),
            lints_workspace: true,
            deps: Vec::new(),
            roots: Vec::new(),
            features: BTreeMap::from([
                ("default".to_owned(), vec!["full".to_owned()]),
                (
                    "full".to_owned(),
                    vec!["application".to_owned(), "dep:cqrs".to_owned()],
                ),
                ("application".to_owned(), Vec::new()),
            ]),
        };
        assert!(info.enables(&[], true, "application"));
        assert!(!info.enables(&[], false, "application"));
        assert!(info.enables(&["application".to_owned()], false, "application"));
        assert!(!info.enables(&["other".to_owned()], false, "application"));
    }

    #[test]
    fn lints_workspace_reads_the_lints_table() {
        assert!(lints_workspace("[lints]\nworkspace = true\n"));
        assert!(!lints_workspace("[package]\nname = \"x\"\n"));
    }

    #[test]
    fn manifest_line_finds_the_dependency() {
        let manifest = "[package]\nname = \"x\"\n\n[dependencies]\nkernel.workspace = true\n";
        assert_eq!(manifest_line(manifest, "kernel"), 5);
        assert_eq!(manifest_line(manifest, "absent"), 1);
    }
}
