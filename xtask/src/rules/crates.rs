use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{CrateCheck, CrateCheckKind, CrateFeatureRule, CrateKind, Manifest};
use crate::pattern::{Pattern, render};
use crate::syntax::has_inner_forbid_unsafe;
use crate::tree::{basename, parent_of};
use crate::workspace::{DepKind, manifest_line};

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>, rules: &mut Vec<Box<dyn Rule>>) {
    for rule in &manifest.crate_feature {
        match Pattern::path(&rule.crates) {
            Ok(crates) => rules.push(Box::new(FeatureRule {
                rule: rule.clone(),
                crates,
            })),
            Err(error) => errors.push(format!("[{}] {error}", rule.id)),
        }
    }
    for kind in &manifest.crates {
        rules.push(Box::new(KindRule { kind: kind.clone() }));
    }
    for check in &manifest.crate_check {
        rules.push(Box::new(CheckRule {
            check: check.clone(),
        }));
    }
}

/// A crate kind's dependency allowlist: deny-by-default, workspace and external separately,
/// `{module}` captured from the crate's path so "own module" is expressible.
struct KindRule {
    kind: CrateKind,
}

impl KindRule {
    fn allowed(
        &self,
        templates: &[String],
        name: &str,
        captures: &crate::pattern::Captures,
    ) -> bool {
        templates.iter().any(|template| {
            render(template, captures)
                .ok()
                .and_then(|rendered| Pattern::path(&rendered).ok())
                .is_some_and(|pattern| pattern.is_match(name))
        })
    }
}

impl Rule for KindRule {
    fn id(&self) -> &str {
        &self.kind.id
    }

    fn family(&self) -> &'static str {
        "crate"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for info in &cx.workspace.crates {
            let Some((kind, captures)) = cx.shared.kind_of(&info.dir) else {
                continue;
            };
            if kind.kind.id != self.kind.id {
                continue;
            }
            let manifest_path = format!("{}/Cargo.toml", info.dir);
            if let Some(package) = &self.kind.package
                && let Ok(expected) = render(package, &captures)
                && expected != info.name
            {
                out.push(Finding {
                    file: manifest_path.clone(),
                    line: 1,
                    rule: self.kind.id.clone(),
                    detail: format!(
                        "the crate at `{}` is named `{}`; a {} crate is named `{expected}`",
                        info.dir, info.name, self.kind.id
                    ),
                    message: self.kind.message.clone(),
                });
            }
            for dep in &info.deps {
                let dev = dep.kind == DepKind::Dev;
                let mut templates = if dep.workspace {
                    self.kind.workspace.clone()
                } else {
                    self.kind.external.clone()
                };
                if dev {
                    templates.extend(if dep.workspace {
                        self.kind.dev_workspace.clone()
                    } else {
                        self.kind.dev_external.clone()
                    });
                }
                let module = captures.get("module").cloned().unwrap_or_default();
                if let Some(modules) = self.kind.only.get(&dep.name)
                    && !modules.contains(&module)
                {
                    out.push(Finding {
                        file: manifest_path.clone(),
                        line: manifest_line(&info.manifest, &dep.name),
                        rule: self.kind.id.clone(),
                        detail: format!(
                            "`{}` takes `{}`, which a {} crate may take only in {}",
                            info.name,
                            dep.name,
                            self.kind.id,
                            modules.join(", ")
                        ),
                        message: self.kind.message.clone(),
                    });
                }
                if let Some(features) = self.kind.optional.get(&dep.name)
                    && !dev
                {
                    let enabling: Vec<&String> = info
                        .features
                        .iter()
                        .filter(|(_, implied)| {
                            implied.iter().any(|entry| {
                                entry == &format!("dep:{}", dep.name)
                                    || entry == &dep.name
                                    || entry.starts_with(&format!("{}/", dep.name))
                            })
                        })
                        .map(|(feature, _)| feature)
                        .filter(|feature| !features.contains(feature))
                        .collect();
                    if !dep.optional || !enabling.is_empty() {
                        out.push(Finding {
                            file: manifest_path.clone(),
                            line: manifest_line(&info.manifest, &dep.name),
                            rule: self.kind.id.clone(),
                            detail: format!(
                                "`{}` takes `{}` {}; a {} crate takes it only as an optional \
                                 dependency of its {} feature",
                                info.name,
                                dep.name,
                                if dep.optional {
                                    format!(
                                        "through {}",
                                        enabling
                                            .iter()
                                            .map(|f| format!("`{f}`"))
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    )
                                } else {
                                    "unconditionally".to_owned()
                                },
                                self.kind.id,
                                features.join("/")
                            ),
                            message: self.kind.message.clone(),
                        });
                    }
                }
                if !self.allowed(&templates, &dep.name, &captures) {
                    out.push(Finding {
                        file: manifest_path.clone(),
                        line: manifest_line(&info.manifest, &dep.name),
                        rule: self.kind.id.clone(),
                        detail: format!(
                            "`{}` takes {} `{}` as a {}, which a {} crate may not",
                            info.name,
                            if dep.workspace {
                                "workspace crate"
                            } else {
                                "external crate"
                            },
                            dep.name,
                            dep.kind.label(),
                            self.kind.id
                        ),
                        message: self.kind.message.clone(),
                    });
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.workspace.crates.iter().any(|info| {
            cx.shared
                .kind_of(&info.dir)
                .is_some_and(|(kind, _)| kind.kind.id == self.kind.id)
        })
    }

    fn probe(&self) -> Mutation {
        Mutation::AddDependency {
            crate_dir: self.kind.probe.path.clone(),
            dependency: self.kind.probe.dependency.clone(),
            dev: self.kind.probe.dev,
            features: Vec::new(),
        }
    }
}

struct CheckRule {
    check: CrateCheck,
}

impl CheckRule {
    fn finding(&self, file: String, line: usize, detail: String) -> Finding {
        Finding {
            file,
            line,
            rule: self.check.id.clone(),
            detail,
            message: self.check.message.clone(),
        }
    }
}

impl Rule for CheckRule {
    fn id(&self) -> &str {
        &self.check.id
    }

    fn family(&self) -> &'static str {
        "crate-check"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        match self.check.check {
            CrateCheckKind::DeclaredKind => {
                for info in &cx.workspace.crates {
                    if cx.shared.kind_of(&info.dir).is_none() {
                        out.push(self.finding(
                            format!("{}/Cargo.toml", info.dir),
                            1,
                            format!(
                                "no crate kind in crates/architecture.toml declares `{}`",
                                info.dir
                            ),
                        ));
                    }
                }
            }
            CrateCheckKind::WorkspaceMember => {
                for path in cx.tree.files.keys() {
                    if basename(path) != "Cargo.toml" || path == "Cargo.toml" {
                        continue;
                    }
                    let dir = parent_of(path);
                    if !cx.workspace.crates.iter().any(|info| info.dir == dir) {
                        out.push(self.finding(
                            path.clone(),
                            1,
                            format!("`{dir}` holds a Cargo.toml but is not a workspace member"),
                        ));
                    }
                }
            }
            CrateCheckKind::NoRenamedWorkspaceDeps => {
                for info in &cx.workspace.crates {
                    for dep in info.deps.iter().filter(|dep| dep.workspace) {
                        if let Some(rename) = &dep.rename {
                            out.push(self.finding(
                                format!("{}/Cargo.toml", info.dir),
                                manifest_line(&info.manifest, rename),
                                format!(
                                    "`{}` takes `{}` under the name `{rename}`",
                                    info.name, dep.name
                                ),
                            ));
                        }
                    }
                }
            }
            CrateCheckKind::LintsWorkspace => {
                for info in &cx.workspace.crates {
                    if !info.lints_workspace {
                        out.push(self.finding(
                            format!("{}/Cargo.toml", info.dir),
                            1,
                            format!("`{}` does not inherit the workspace lints", info.name),
                        ));
                    }
                }
            }
            CrateCheckKind::WorkspaceForbidsUnsafe => {
                let forbids = cx
                    .tree
                    .files
                    .get("Cargo.toml")
                    .and_then(|text| text.parse::<toml::Table>().ok())
                    .and_then(|table| {
                        table
                            .get("workspace")?
                            .get("lints")?
                            .get("rust")?
                            .get("unsafe_code")?
                            .as_str()
                            .map(|level| level == "forbid")
                    })
                    .unwrap_or(false);
                if !forbids {
                    out.push(self.finding(
                        "Cargo.toml".to_owned(),
                        1,
                        "the workspace does not set `[workspace.lints.rust] unsafe_code = \"forbid\"`"
                            .to_owned(),
                    ));
                }
            }
            CrateCheckKind::ForbidUnsafe => {
                for info in &cx.workspace.crates {
                    for root in &info.roots {
                        if let Some(file) = cx.parsed(root)
                            && !has_inner_forbid_unsafe(file)
                        {
                            out.push(self.finding(
                                root.clone(),
                                1,
                                format!(
                                    "the crate root of `{}` lacks #![forbid(unsafe_code)]",
                                    info.name
                                ),
                            ));
                        }
                    }
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        !cx.workspace.crates.is_empty()
    }

    fn probe(&self) -> Mutation {
        let crate_dir = self.check.probe.path.clone();
        match self.check.check {
            CrateCheckKind::DeclaredKind => Mutation::UndeclaredCrate { crate_dir },
            CrateCheckKind::WorkspaceMember => Mutation::StrayManifest { crate_dir },
            CrateCheckKind::NoRenamedWorkspaceDeps => Mutation::RenameWorkspaceDependency {
                crate_dir,
                dependency: self
                    .check
                    .probe
                    .dependency
                    .clone()
                    .unwrap_or_else(|| "kernel".to_owned()),
            },
            CrateCheckKind::LintsWorkspace => Mutation::DropLints { crate_dir },
            CrateCheckKind::WorkspaceForbidsUnsafe => Mutation::WriteFile {
                path: "Cargo.toml".to_owned(),
                content: "[workspace]\nresolver = \"3\"\nmembers = [\"xtask\"]\n".to_owned(),
            },
            CrateCheckKind::ForbidUnsafe => Mutation::CrateRoot {
                crate_dir,
                content: "pub fn probe() {}\n".to_owned(),
            },
        }
    }
}

/// A dependency a crate may take only with some features off (the kernel's `application` half).
struct FeatureRule {
    rule: CrateFeatureRule,
    crates: Pattern,
}

impl Rule for FeatureRule {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "crate-feature"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        let target = cx
            .workspace
            .crates
            .iter()
            .find(|info| info.name == self.rule.dependency);
        for info in cx
            .workspace
            .crates
            .iter()
            .filter(|info| self.crates.is_match(&info.dir))
        {
            for dep in info
                .deps
                .iter()
                .filter(|dep| dep.name == self.rule.dependency)
            {
                for feature in &self.rule.forbid {
                    let explicit = dep.features.iter().any(|enabled| enabled == feature);
                    let implied = target.is_some_and(|target| {
                        target.enables(&dep.features, dep.default_features, feature)
                    });
                    if explicit || implied {
                        out.push(Finding {
                            file: format!("{}/Cargo.toml", info.dir),
                            line: manifest_line(&info.manifest, &dep.name),
                            rule: self.rule.id.clone(),
                            detail: format!(
                                "`{}` takes `{}` with its `{feature}` feature on{}",
                                info.name,
                                dep.name,
                                if explicit {
                                    ""
                                } else {
                                    " (through its default features)"
                                }
                            ),
                            message: self.rule.message.clone(),
                        });
                    }
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.workspace.crates.iter().any(|info| {
            self.crates.is_match(&info.dir)
                && info.deps.iter().any(|dep| dep.name == self.rule.dependency)
        })
    }

    fn probe(&self) -> Mutation {
        Mutation::AddDependency {
            crate_dir: self.rule.probe.path.clone(),
            dependency: self.rule.dependency.clone(),
            dev: false,
            features: self.rule.probe.features.clone(),
        }
    }
}
