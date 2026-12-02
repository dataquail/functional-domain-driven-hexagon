use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use walkdir::WalkDir;

/// The repository as the rules see it: repo-relative, `/`-separated paths. Loaded from disk for
/// a real run, built in memory for a rule's own probe.
#[derive(Debug, Default, Clone)]
pub struct SourceTree {
    pub files: BTreeMap<String, String>,
    pub dirs: BTreeSet<String>,
}

const WALKED_ROOTS: [&str; 2] = ["crates", "xtask"];
const SKIPPED_DIRS: [&str; 3] = ["target", "fixtures", ".git"];
const IGNORED_FILES: [&str; 1] = [".DS_Store"];

impl SourceTree {
    pub fn load(root: &Path) -> Result<Self, String> {
        let mut tree = Self::default();
        let workspace_manifest = root.join("Cargo.toml");
        if workspace_manifest.exists() {
            let content = std::fs::read_to_string(&workspace_manifest)
                .map_err(|error| format!("{}: {error}", workspace_manifest.display()))?;
            tree.add_file("Cargo.toml", &content);
        }
        for walked in WALKED_ROOTS {
            let start = root.join(walked);
            if !start.exists() {
                continue;
            }
            let walker = WalkDir::new(&start)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|entry| {
                    !(entry.file_type().is_dir()
                        && SKIPPED_DIRS.contains(&entry.file_name().to_string_lossy().as_ref()))
                });
            for entry in walker {
                let entry = entry.map_err(|error| format!("walking {walked}/: {error}"))?;
                let relative = entry
                    .path()
                    .strip_prefix(root)
                    .map_err(|error| error.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                if entry.file_type().is_dir() {
                    tree.add_dir(&relative);
                } else if !IGNORED_FILES.contains(&entry.file_name().to_string_lossy().as_ref()) {
                    let content = if relative.ends_with(".rs") || relative.ends_with(".toml") {
                        std::fs::read_to_string(entry.path())
                            .map_err(|error| format!("reading {relative}: {error}"))?
                    } else {
                        String::new()
                    };
                    tree.add_file(&relative, &content);
                }
            }
        }
        Ok(tree)
    }

    pub fn add_file(&mut self, path: &str, content: &str) {
        if let Some((parent, _)) = path.rsplit_once('/') {
            self.add_dir(parent);
        }
        self.files.insert(path.to_owned(), content.to_owned());
    }

    pub fn add_dir(&mut self, path: &str) {
        let mut current = String::new();
        for segment in path.split('/') {
            if !current.is_empty() {
                current.push('/');
            }
            current.push_str(segment);
            self.dirs.insert(current.clone());
        }
    }

    pub fn child_files<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.files
            .keys()
            .filter(move |path| parent_of(path) == dir)
            .map(String::as_str)
    }

    pub fn child_dirs<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.dirs
            .iter()
            .filter(move |path| path.as_str() != dir && parent_of(path) == dir)
            .map(String::as_str)
    }

    pub fn rust_files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files
            .iter()
            .filter(|(path, _)| path.ends_with(".rs"))
            .map(|(path, content)| (path.as_str(), content.as_str()))
    }
}

pub fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

pub fn basename(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

pub fn is_test_file(path: &str) -> bool {
    basename(path).ends_with("_test.rs")
}

/// Normalizes `a/b/../c` to `a/c`.
pub fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_a_file_adds_its_ancestors() {
        let mut tree = SourceTree::default();
        tree.add_file("a/b/c.rs", "");
        assert!(tree.dirs.contains("a"));
        assert!(tree.dirs.contains("a/b"));
        assert_eq!(
            tree.child_files("a/b").collect::<Vec<_>>(),
            vec!["a/b/c.rs"]
        );
        assert_eq!(tree.child_dirs("a").collect::<Vec<_>>(), vec!["a/b"]);
    }

    #[test]
    fn normalize_folds_parent_segments() {
        assert_eq!(normalize("a/b/../c/./d"), "a/c/d");
    }
}
