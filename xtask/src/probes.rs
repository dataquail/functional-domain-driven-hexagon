//! `cargo xtask arch-probes`: the `lint:rules` + `lint:edges` equivalent. Every rule's own probe
//! is planted in a copy of the fixture workspace and must be refused through the whole pipeline
//! (walk, `cargo metadata`, parse); the hand-written table below adds the allowed cases and the
//! cases owned by cargo-deny.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::engine::{Engine, Finding, Mutation};
use crate::tree::SourceTree;
use crate::workspace::Workspace;

const FIXTURE: &str = "xtask/fixtures/workspace";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// The xtask reports this rule.
    Refuses(&'static str),
    /// The xtask does not report this rule.
    Allows(&'static str),
    /// `cargo deny check bans licenses` fails with a ban.
    DenyRefuses,
    /// `cargo deny check bans licenses` passes.
    DenyAllows,
}

pub struct Case {
    pub name: &'static str,
    pub mutations: Vec<Mutation>,
    pub expect: Vec<Expect>,
}

fn write(path: &str, content: &str) -> Mutation {
    Mutation::WriteFile {
        path: path.to_owned(),
        content: content.to_owned(),
    }
}

fn depend(crate_dir: &str, dependency: &str) -> Mutation {
    Mutation::AddDependency {
        crate_dir: crate_dir.to_owned(),
        dependency: dependency.to_owned(),
        dev: false,
        features: Vec::new(),
    }
}

fn cqrs_manifest(feature: &str) -> String {
    format!(
        "[package]\nname = \"cqrs\"\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n\
         publish = false\n\n[features]\n{feature} = [\"dep:unit-of-work-core\"]\n\n[dependencies]\n\
         cqrs-core = {{ path = \"../cqrs-core\" }}\n\
         unit-of-work-core = {{ path = \"../unit-of-work-core\", optional = true }}\n\n\
         [lints]\nworkspace = true\n"
    )
}

const DOMAIN: &str = "crates/modules/todos/domain";
const QUERY: &str = "crates/modules/todos/application/src/queries/find_todo/handler.rs";
const HANDLER_HEAD: &str = "pub fn find_todo_handler() {}\n";

/// The cases the rules' own probes do not cover: what must stay allowed, the gaps a weaker tool
/// leaves (qualified paths, aliases, globs, macro bodies), and cargo-deny's bans.
pub fn table() -> Vec<Case> {
    use Expect::{Allows, DenyAllows, DenyRefuses, Refuses};
    vec![
        Case {
            name: "a query names its own branded id",
            mutations: vec![write(
                QUERY,
                &format!("use todos_domain::todo::id::TodoId;\n{HANDLER_HEAD}"),
            )],
            expect: vec![Allows("queries-read-models-only")],
        },
        Case {
            name: "a query names its own ACL port",
            mutations: vec![write(
                QUERY,
                &format!("use todos_domain::ports::acl::user_acl::UserAcl;\n{HANDLER_HEAD}"),
            )],
            expect: vec![Allows("queries-read-models-only")],
        },
        Case {
            name: "a query calls root ops by a fully qualified path, no use (cargo-pup misses this)",
            mutations: vec![write(
                QUERY,
                "pub fn find_todo_handler() { todos_domain::todo::root_ops::create(); }\n",
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "a query reaches root ops through a crate alias",
            mutations: vec![write(
                QUERY,
                "use todos_domain as d;\npub fn find_todo_handler() { d::todo::root_ops::create(); }\n",
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "a query glob-imports a subdomain",
            mutations: vec![write(
                QUERY,
                &format!("use todos_domain::todo::*;\n{HANDLER_HEAD}"),
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "a query names a repository inside a macro body",
            mutations: vec![write(
                QUERY,
                "pub fn find_todo_handler() { let _ = vec![todos_domain::ports::repositories::todo_repository::X]; }\n",
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "a query test seeds through the repository fake",
            mutations: vec![write(
                "crates/modules/todos/application/src/queries/find_todo/handler_integration_test.rs",
                "use todos_domain::todo::root_ops;\n",
            )],
            expect: vec![Allows("queries-read-models-only")],
        },
        Case {
            name: "an ACL adapter names the imports crate",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/acl/user/acl_live.rs",
                "use todos_imports::user_access_queries;\n",
            )],
            expect: vec![Allows("infrastructure-imports-only-in-acl")],
        },
        Case {
            name: "an event adapter names the imports crate",
            mutations: vec![write(
                "crates/modules/todos/interface/src/events/user/event_adapter.rs",
                "use todos_imports::user_access_domain_events;\n",
            )],
            expect: vec![Allows("interface-imports-only-in-events")],
        },
        Case {
            name: "SQL inside format! addressing another module's schema",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/repositories/todo/repository_live.rs",
                "pub fn q() -> String { format!(\"SELECT * FROM \\\"user\\\".users WHERE id = {}\", 1) }\n",
            )],
            expect: vec![Refuses("no-cross-schema-sql")],
        },
        Case {
            name: "the role module addresses platform.roles",
            mutations: vec![write(
                "crates/modules/role/infrastructure/src/repositories/role/repository_live.rs",
                "pub const Q: &str = \"SELECT * FROM platform.roles\";\n",
            )],
            expect: vec![Allows("no-cross-schema-sql")],
        },
        Case {
            name: "the role module addresses a role schema it does not own",
            mutations: vec![write(
                "crates/modules/role/infrastructure/src/repositories/role/repository_live.rs",
                "pub const Q: &str = \"SELECT * FROM role.roles\";\n",
            )],
            expect: vec![Refuses("no-cross-schema-sql")],
        },
        Case {
            name: "SQL in a test file is not checked",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/repositories/todo/repository_live_integration_test.rs",
                "const Q: &str = \"TRUNCATE x; SELECT * FROM \\\"user\\\".users\";\n",
            )],
            expect: vec![Allows("no-cross-schema-sql")],
        },
        Case {
            name: "a login endpoint carries a unit token with a coverage header",
            mutations: vec![
                write(
                    "crates/modules/todos/interface/src/http/login/endpoint.rs",
                    "pub fn login() {}\n",
                ),
                write(
                    "crates/modules/todos/interface/src/http/login/endpoint_test.rs",
                    "// Coverage: the OIDC flow is covered by Playwright and the session repository test.\n",
                ),
            ],
            expect: vec![
                Allows("endpoint-integration-test"),
                Allows("login-logout-endpoint-unit-token"),
            ],
        },
        Case {
            name: "a login endpoint unit token without the coverage header",
            mutations: vec![
                write(
                    "crates/modules/todos/interface/src/http/login/endpoint.rs",
                    "pub fn login() {}\n",
                ),
                write(
                    "crates/modules/todos/interface/src/http/login/endpoint_test.rs",
                    "#[test]\nfn x() {}\n",
                ),
            ],
            expect: vec![Refuses("login-logout-endpoint-unit-token")],
        },
        Case {
            name: "an endpoint names a client port its module provides as an http dep",
            mutations: vec![write(
                "crates/modules/todos/interface/src/http/create_todo/endpoint.rs",
                "use todos_domain::ports::clients::mailer_client::MailerClient;\n",
            )],
            expect: vec![Refuses("endpoints-reach-use-cases")],
        },
        Case {
            name: "endpoint_groups wires a client port its module provides as an http dep",
            mutations: vec![write(
                "crates/modules/todos/interface/src/http/endpoint_groups.rs",
                "use todos_domain::ports::clients::mailer_client::MailerClient;\n",
            )],
            expect: vec![
                Allows("endpoint-groups-wire-client-ports"),
                Allows("endpoints-reach-use-cases"),
            ],
        },
        Case {
            name: "an endpoint names a repository port",
            mutations: vec![write(
                "crates/modules/todos/interface/src/http/create_todo/endpoint.rs",
                "use todos_domain::ports::repositories::todo_repository::TodoRepository;\n",
            )],
            expect: vec![Refuses("endpoints-reach-use-cases")],
        },
        Case {
            name: "an endpoint names an infrastructure client_live",
            mutations: vec![write(
                "crates/modules/todos/interface/src/http/create_todo/endpoint.rs",
                "use todos_infrastructure::clients::mailer::client_live::MailerClientLive;\n",
            )],
            expect: vec![Refuses("endpoints-reach-use-cases")],
        },
        Case {
            name: "an endpoint names a self-contained infrastructure client",
            mutations: vec![write(
                "crates/modules/todos/interface/src/http/create_todo/endpoint.rs",
                "use todos_infrastructure::clients::stripe::client::StripeClient;\n",
            )],
            expect: vec![Refuses("endpoints-reach-use-cases")],
        },
        Case {
            name: "a subdomain names another subdomain",
            mutations: vec![write(
                "crates/modules/todos/domain/src/todo/root_ops.rs",
                "use crate::tag::id::TagId;\n",
            )],
            expect: vec![Refuses("subdomain-isolation")],
        },
        Case {
            name: "a repository port names its own root",
            mutations: vec![write(
                "crates/modules/todos/domain/src/ports/repositories/todo_repository.rs",
                "use crate::todo::root::TodoRoot;\npub trait TodoRepository { fn find_one(&self) -> Option<TodoRoot>; }\n",
            )],
            expect: vec![
                Allows("repository-vocabulary"),
                Allows("ports-declare-types-only"),
            ],
        },
        Case {
            name: "domain test code may unwrap",
            mutations: vec![write(
                "crates/modules/todos/domain/src/todo/root_ops_test.rs",
                "#[test]\nfn x() { Some(1).unwrap(); }\n",
            )],
            expect: vec![Allows("domain-no-panics")],
        },
        Case {
            name: "cargo-deny: the database crate wraps tokio-postgres",
            mutations: vec![],
            expect: vec![DenyAllows],
        },
        Case {
            name: "an infrastructure crate takes platform-infra for its persistence helpers",
            mutations: vec![depend(
                "crates/modules/todos/infrastructure",
                "platform-infra",
            )],
            expect: vec![Allows("module-infrastructure")],
        },
        Case {
            name: "a repository names a platform-infra Live",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/repositories/todo/repository_live.rs",
                "use platform_infra::database::transaction_driver_live::TransactionDriverLive;\n",
            )],
            expect: vec![Refuses("lives-only-at-composition-roots")],
        },
        Case {
            name: "a repository names a platform-infra Live by its re-exported name",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/repositories/todo/repository_live.rs",
                "use platform_infra::database::TransactionDriverLive;\n",
            )],
            expect: vec![Refuses("lives-only-at-composition-roots")],
        },
        Case {
            name: "a repository names platform-infra's spec compiler",
            mutations: vec![write(
                "crates/modules/todos/infrastructure/src/repositories/todo/repository_live.rs",
                "use platform_infra::database::criteria_to_where;\n",
            )],
            expect: vec![Allows("lives-only-at-composition-roots")],
        },
        Case {
            name: "cargo-deny: tokio-postgres outside database",
            mutations: vec![depend("crates/modules/todos/application", "tokio-postgres")],
            expect: vec![DenyRefuses, Refuses("module-application")],
        },
        Case {
            name: "cargo-deny: deadpool-postgres outside database",
            mutations: vec![depend(
                "crates/modules/todos/infrastructure",
                "deadpool-postgres",
            )],
            expect: vec![DenyRefuses, Refuses("module-infrastructure")],
        },
        Case {
            name: "cargo-deny: axum in a domain crate",
            mutations: vec![depend("crates/modules/todos/domain", "axum")],
            expect: vec![DenyRefuses, Refuses("module-domain")],
        },
        Case {
            name: "cargo-deny: axum in an interface crate",
            mutations: vec![depend("crates/modules/todos/interface", "axum")],
            expect: vec![DenyAllows, Allows("module-interface")],
        },
        Case {
            name: "cargo-deny: reqwest in an application crate",
            mutations: vec![depend("crates/modules/todos/application", "reqwest")],
            expect: vec![DenyRefuses, Refuses("module-application")],
        },
        Case {
            name: "cargo-deny: reqwest in an infrastructure crate (outbound HTTP is the HttpClient port)",
            mutations: vec![depend("crates/modules/todos/infrastructure", "reqwest")],
            expect: vec![DenyRefuses, Refuses("module-infrastructure")],
        },
        Case {
            name: "cargo-deny: openssl anywhere",
            mutations: vec![depend("crates/platform-infra", "openssl")],
            expect: vec![DenyRefuses, Refuses("platform-infra")],
        },
        Case {
            name: "cargo-deny: an exports crate taken by a non-imports crate",
            mutations: vec![depend("crates/modules/todos/application", "user-exports")],
            expect: vec![DenyRefuses, Refuses("module-application")],
        },
        Case {
            name: "an imports crate takes another module's exports",
            mutations: vec![],
            expect: vec![Allows("module-imports"), DenyAllows],
        },
        Case {
            name: "a domain names the kernel, cqrs-core and unit-of-work-core",
            mutations: vec![],
            expect: vec![
                Allows("module-domain"),
                Allows("domain-kernel-without-application"),
            ],
        },
        Case {
            name: "a domain takes unit-of-work, not its core",
            mutations: vec![depend(DOMAIN, "unit-of-work")],
            expect: vec![Refuses("module-domain")],
        },
        Case {
            name: "a domain turns the kernel's application feature on through its defaults",
            mutations: vec![write(
                "crates/kernel/Cargo.toml",
                "[package]\nname = \"kernel\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\
                 license = \"MIT\"\npublish = false\n\n[features]\ndefault = [\"full\"]\n\
                 full = [\"application\"]\napplication = []\n\n[lints]\nworkspace = true\n",
            )],
            expect: vec![Refuses("domain-kernel-without-application")],
        },
        Case {
            name: "an application crate turns the kernel's application feature on",
            mutations: vec![Mutation::AddDependency {
                crate_dir: "crates/modules/todos/application".to_owned(),
                dependency: "kernel".to_owned(),
                dev: false,
                features: vec!["application".to_owned()],
            }],
            expect: vec![
                Allows("domain-kernel-without-application"),
                Allows("module-application"),
            ],
        },
        Case {
            name: "cqrs-core takes a runtime",
            mutations: vec![depend("crates/libs/cqrs-core", "tokio")],
            expect: vec![Refuses("lib-cqrs-core")],
        },
        Case {
            name: "cqrs takes unit-of-work-core, optional, for its testing samples",
            mutations: vec![write(
                "crates/libs/cqrs/Cargo.toml",
                &cqrs_manifest("testing"),
            )],
            expect: vec![Allows("lib-cqrs")],
        },
        Case {
            name: "cqrs turns unit-of-work-core on outside its testing feature",
            mutations: vec![write(
                "crates/libs/cqrs/Cargo.toml",
                &cqrs_manifest("default"),
            )],
            expect: vec![Refuses("lib-cqrs")],
        },
        Case {
            name: "cqrs takes unit-of-work-core unconditionally",
            mutations: vec![depend("crates/libs/cqrs", "unit-of-work-core")],
            expect: vec![Refuses("lib-cqrs")],
        },
        Case {
            name: "cqrs takes the unit-of-work runtime",
            mutations: vec![depend("crates/libs/cqrs", "unit-of-work")],
            expect: vec![Refuses("lib-cqrs")],
        },
    ]
}

pub fn run(engine: &Engine, repo_root: &Path, out: &mut impl Write) -> Result<bool, String> {
    let fixture = repo_root.join(FIXTURE);
    let scratch = repo_root
        .join("target")
        .join("arch-probes")
        .join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&scratch);
    let deny_config = repo_root.join("deny.toml");
    let mut refused = 0;
    let mut allowed = 0;
    let mut failures: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();

    let baseline = scratch.join("baseline");
    copy_dir(&fixture, &baseline)?;
    let findings = check_dir(engine, &baseline)?;
    if findings.is_empty() {
        allowed += 1;
        lines.push("allowed  [*] the fixture workspace passes every rule".to_owned());
    } else {
        failures.push(format!(
            "the fixture baseline must pass every rule, but:\n{}",
            render_findings(&findings)
        ));
    }
    let (tree, workspace) = load_dir(&baseline)?;
    let vacant = engine.vacant(&tree, &workspace);
    if !vacant.is_empty() {
        failures.push(format!(
            "these rules select nothing in the fixture, so its probes prove nothing about them: {}",
            vacant.join(", ")
        ));
    }

    for (index, rule) in engine.rules.iter().enumerate() {
        let case_dir = scratch.join(format!("rule-{index}"));
        copy_dir(&baseline, &case_dir)?;
        let mutation = rule.probe();
        plant_on_disk(&case_dir, &mutation)?;
        let findings = check_dir(engine, &case_dir)?;
        if findings.iter().any(|finding| finding.rule == rule.id()) {
            refused += 1;
            lines.push(format!("refused  [{}] its own probe", rule.id()));
        } else {
            failures.push(format!(
                "[{}] did not refuse its own probe {mutation:?} in the fixture",
                rule.id()
            ));
        }
    }

    let mut tally = Tally {
        refused,
        allowed,
        failures,
        lines: Vec::new(),
    };
    run_table(
        engine,
        &baseline,
        &scratch.join("fixture"),
        table(),
        false,
        &deny_config,
        &mut tally,
    )?;

    let real = scratch.join("real");
    copy_real(repo_root, &real)?;
    let findings = check_real(engine, &real)?;
    if findings.is_empty() {
        tally.allowed += 1;
        tally.lines.push(
            "allowed  [*] a copy of the real workspace passes every rule, slack included"
                .to_owned(),
        );
    } else {
        tally.failures.push(format!(
            "the real workspace must pass every rule, but:\n{}",
            render_findings(&findings)
        ));
    }
    run_table(
        engine,
        &real,
        &scratch.join("real-case"),
        real_table(),
        true,
        &deny_config,
        &mut tally,
    )?;
    for line in lines.iter().chain(&tally.lines) {
        let _ = writeln!(out, "{line}");
    }
    let Tally {
        refused,
        allowed,
        failures,
        ..
    } = tally;

    let _ = std::fs::remove_dir_all(&scratch);
    let _ = writeln!(
        out,
        "\narch-probes: {refused} refused, {allowed} allowed, {} failed",
        failures.len()
    );
    for failure in &failures {
        let _ = writeln!(out, "FAILED: {failure}");
    }
    Ok(failures.is_empty())
}

fn render_findings(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return "  (nothing)".to_owned();
    }
    findings
        .iter()
        .map(|finding| {
            format!(
                "  {}:{} [{}] {}",
                finding.file, finding.line, finding.rule, finding.detail
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn load_dir(dir: &Path) -> Result<(SourceTree, Workspace), String> {
    Ok((SourceTree::load(dir)?, Workspace::load(dir)?))
}

fn check_dir(engine: &Engine, dir: &Path) -> Result<Vec<Finding>, String> {
    let tree = SourceTree::load(dir)?;
    let (workspace, metadata_failure) = crate::engine::workspace_or_finding(dir);
    let mut findings = engine.check(&tree, &workspace);
    findings.extend(metadata_failure);
    Ok(findings)
}

/// Whether `cargo deny check bans licenses` passes on the workspace at `dir` under the
/// repository's own deny.toml.
fn cargo_deny(dir: &Path, config: &Path) -> Result<bool, String> {
    std::fs::copy(config, dir.join("deny.toml"))
        .map_err(|error| format!("copying deny.toml: {error}"))?;
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()))
        .current_dir(dir)
        .args(["deny", "--log-level", "error", "check", "bans", "licenses"])
        .output()
        .map_err(|error| {
            format!(
                "running cargo deny (install it with `cargo install --locked cargo-deny`): {error}"
            )
        })?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("no such command") {
        return Err("cargo-deny is not installed: `cargo install --locked cargo-deny`".to_owned());
    }
    if !output.status.success() && !stderr.contains("banned") {
        return Err(format!(
            "cargo deny failed for a reason other than a ban:\n{stderr}"
        ));
    }
    Ok(output.status.success())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    for entry in walkdir::WalkDir::new(from)
        .into_iter()
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            name != "target" && name != "Cargo.lock"
        })
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let relative = entry
            .path()
            .strip_prefix(from)
            .map_err(|error| error.to_string())?;
        let target = to.join(relative);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)
                .map_err(|error| format!("{}: {error}", target.display()))?;
        } else {
            std::fs::copy(entry.path(), &target)
                .map_err(|error| format!("{}: {error}", target.display()))?;
        }
    }
    Ok(())
}

fn stub_manifest(name: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\npublish = false\n\n[lints]\nworkspace = true\n"
    )
}

fn write_crate(dir: &Path, name: &str) -> Result<(), String> {
    write_file(&dir.join("Cargo.toml"), &stub_manifest(name))?;
    write_file(&dir.join("src/lib.rs"), "#![forbid(unsafe_code)]\n")
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, content).map_err(|error| format!("{}: {error}", path.display()))
}

/// The directory of the fixture crate named `name`, or a stub created for it under `vendor/`,
/// outside the workspace, standing in for a registry crate.
fn crate_path(root: &Path, name: &str) -> Result<PathBuf, String> {
    for entry in walkdir::WalkDir::new(root.join("crates")) {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.file_name() == "Cargo.toml" {
            let text = std::fs::read_to_string(entry.path()).map_err(|error| error.to_string())?;
            if text.contains(&format!("name = \"{name}\"")) {
                return entry
                    .path()
                    .parent()
                    .map(Path::to_path_buf)
                    .ok_or_else(|| "a manifest without a parent".to_owned());
            }
        }
    }
    let stub = root.join("vendor").join(name);
    if !stub.exists() {
        write_file(
            &stub.join("Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\npublish = false\n"
            ),
        )?;
        write_file(&stub.join("src/lib.rs"), "#![forbid(unsafe_code)]\n")?;
    }
    Ok(stub)
}

fn edit_manifest(
    path: &Path,
    edit: impl FnOnce(&mut toml::Table) -> Result<(), String>,
) -> Result<(), String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut table: toml::Table = text
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    edit(&mut table)?;
    let rendered = toml::to_string(&table).map_err(|error| error.to_string())?;
    write_file(path, &rendered)
}

fn dependency_table<'a>(
    table: &'a mut toml::Table,
    key: &str,
) -> Result<&'a mut toml::Table, String> {
    table
        .entry(key)
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or_else(|| format!("`{key}` is not a table"))
}

fn path_dependency(path: &Path, package: Option<&str>) -> toml::Value {
    let mut spec = toml::Table::new();
    spec.insert(
        "path".to_owned(),
        toml::Value::String(path.to_string_lossy().into_owned()),
    );
    if let Some(package) = package {
        spec.insert(
            "package".to_owned(),
            toml::Value::String(package.to_owned()),
        );
    }
    toml::Value::Table(spec)
}

pub fn plant_on_disk(root: &Path, mutation: &Mutation) -> Result<(), String> {
    match mutation {
        Mutation::WriteFile { path, content } => match path.strip_suffix('/') {
            Some(dir) => std::fs::create_dir_all(root.join(dir)).map_err(|error| error.to_string()),
            None => write_file(&root.join(path), content),
        },
        Mutation::AddDependency {
            crate_dir,
            dependency,
            dev,
            features,
        } => {
            let target = crate_path(root, dependency)?;
            edit_manifest(&root.join(crate_dir).join("Cargo.toml"), |table| {
                let key = if *dev {
                    "dev-dependencies"
                } else {
                    "dependencies"
                };
                let mut entry = path_dependency(&target, None);
                if !features.is_empty()
                    && let Some(inline) = entry.as_table_mut()
                {
                    inline.insert(
                        "features".to_owned(),
                        toml::Value::Array(
                            features.iter().cloned().map(toml::Value::String).collect(),
                        ),
                    );
                }
                dependency_table(table, key)?.insert(dependency.clone(), entry);
                Ok(())
            })
        }
        Mutation::RenameWorkspaceDependency {
            crate_dir,
            dependency,
        } => {
            let target = crate_path(root, dependency)?;
            edit_manifest(&root.join(crate_dir).join("Cargo.toml"), |table| {
                dependency_table(table, "dependencies")?.insert(
                    format!("{}_alias", dependency.replace('-', "_")),
                    path_dependency(&target, Some(dependency)),
                );
                Ok(())
            })
        }
        Mutation::DropLints { crate_dir } => {
            edit_manifest(&root.join(crate_dir).join("Cargo.toml"), |table| {
                table.remove("lints");
                Ok(())
            })
        }
        Mutation::UndeclaredCrate { crate_dir } | Mutation::StrayManifest { crate_dir } => {
            write_crate(&root.join(crate_dir), "zz-probe")
        }
        Mutation::CrateRoot { crate_dir, content } => {
            write_file(&root.join(crate_dir).join("src/lib.rs"), content)
        }
        Mutation::AppendFile { path, content } => {
            let target = root.join(path);
            let existing = std::fs::read_to_string(&target)
                .map_err(|error| format!("{}: {error}", target.display()))?;
            write_file(&target, &format!("{existing}\n{content}"))
        }
        Mutation::DropDependency {
            crate_dir,
            dependency,
        } => edit_manifest(&root.join(crate_dir).join("Cargo.toml"), |table| {
            for key in ["dependencies", "dev-dependencies"] {
                if let Some(deps) = table.get_mut(key).and_then(toml::Value::as_table_mut) {
                    deps.remove(dependency);
                }
            }
            Ok(())
        }),
    }
}

struct Tally {
    refused: usize,
    allowed: usize,
    failures: Vec<String>,
    lines: Vec<String>,
}

fn run_table(
    engine: &Engine,
    base: &Path,
    scratch: &Path,
    cases: Vec<Case>,
    slack: bool,
    deny_config: &Path,
    tally: &mut Tally,
) -> Result<(), String> {
    let loaded = if slack { Some(load_dir(base)?) } else { None };
    for (index, case) in cases.into_iter().enumerate() {
        let in_memory = case
            .mutations
            .iter()
            .all(|mutation| matches!(mutation, Mutation::AppendFile { .. }))
            && !case
                .expect
                .iter()
                .any(|expect| matches!(expect, Expect::DenyRefuses | Expect::DenyAllows));
        if let (true, Some((tree, workspace))) = (in_memory, &loaded) {
            let mut tree = tree.clone();
            for mutation in &case.mutations {
                if let Mutation::AppendFile { path, content } = mutation {
                    let existing = tree.files.get(path).cloned().ok_or_else(|| {
                        format!(
                            "{}: appending to {path}, which the tree does not hold",
                            case.name
                        )
                    })?;
                    tree.add_file(path, &format!("{existing}\n{content}"));
                }
            }
            let mut findings = engine.check(&tree, workspace);
            findings.extend(engine.slack(workspace));
            judge(&case, &findings, None, deny_config, tally)?;
            continue;
        }
        let case_dir = scratch.join(index.to_string());
        copy_dir(base, &case_dir)?;
        if base.join("Cargo.lock").exists() {
            std::fs::copy(base.join("Cargo.lock"), case_dir.join("Cargo.lock"))
                .map_err(|error| format!("copying Cargo.lock: {error}"))?;
        }
        for mutation in &case.mutations {
            plant_on_disk(&case_dir, mutation)?;
        }
        let needs_xtask = case
            .expect
            .iter()
            .any(|expect| matches!(expect, Expect::Refuses(_) | Expect::Allows(_)));
        let findings = match (needs_xtask, slack) {
            (false, _) => Vec::new(),
            (true, false) => check_dir(engine, &case_dir)?,
            (true, true) => check_real(engine, &case_dir)?,
        };
        judge(&case, &findings, Some(&case_dir), deny_config, tally)?;
        let _ = std::fs::remove_dir_all(&case_dir);
    }
    Ok(())
}

fn judge(
    case: &Case,
    findings: &[Finding],
    case_dir: Option<&Path>,
    deny_config: &Path,
    tally: &mut Tally,
) -> Result<(), String> {
    let deny = |config: &Path| -> Result<bool, String> {
        case_dir.map_or_else(
            || Err(format!("{}: cargo-deny needs the case on disk", case.name)),
            |dir| cargo_deny(dir, config),
        )
    };
    {
        for expect in &case.expect {
            let (passed, label) = match expect {
                Expect::Refuses(rule) => (
                    findings.iter().any(|f| f.rule == *rule),
                    format!("refused  [{rule}]"),
                ),
                Expect::Allows(rule) => (
                    !findings.iter().any(|f| f.rule == *rule),
                    format!("allowed  [{rule}]"),
                ),
                Expect::DenyRefuses => (!deny(deny_config)?, "refused  [cargo-deny]".to_owned()),
                Expect::DenyAllows => (deny(deny_config)?, "allowed  [cargo-deny]".to_owned()),
            };
            if passed {
                if label.starts_with("refused") {
                    tally.refused += 1;
                } else {
                    tally.allowed += 1;
                }
                tally.lines.push(format!("{label} {}", case.name));
            } else {
                tally.failures.push(format!(
                    "{} — expected {expect:?}; the xtask reported:\n{}",
                    case.name,
                    render_findings(findings)
                ));
            }
        }
    }
    Ok(())
}

/// The real workspace as `arch` sees it: the root manifests and every crate, without build output
/// or the fixture.
fn copy_real(repo_root: &Path, to: &Path) -> Result<(), String> {
    for file in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"] {
        let from = repo_root.join(file);
        if from.exists() {
            write_file(
                &to.join(file),
                &std::fs::read_to_string(&from).map_err(|error| format!("{file}: {error}"))?,
            )?;
        }
    }
    copy_dir(&repo_root.join("crates"), &to.join("crates"))?;
    for entry in ["Cargo.toml", "README.md", "src"] {
        let from = repo_root.join("xtask").join(entry);
        if from.is_dir() {
            copy_dir(&from, &to.join("xtask").join(entry))?;
        } else if from.exists() {
            write_file(
                &to.join("xtask").join(entry),
                &std::fs::read_to_string(&from).map_err(|error| format!("{entry}: {error}"))?,
            )?;
        }
    }
    Ok(())
}

fn check_real(engine: &Engine, dir: &Path) -> Result<Vec<Finding>, String> {
    let tree = SourceTree::load(dir)?;
    let (workspace, metadata_failure) = crate::engine::workspace_or_finding(dir);
    let mut findings = engine.check(&tree, &workspace);
    findings.extend(engine.slack(&workspace));
    findings.extend(metadata_failure);
    Ok(findings)
}

fn append(path: &str, content: &str) -> Mutation {
    Mutation::AppendFile {
        path: path.to_owned(),
        content: content.to_owned(),
    }
}

const REAL_TODOS: &str = "crates/modules/todos";
const REAL_QUERY: &str = "crates/modules/todos/application/src/queries/list_todos/handler.rs";
const REAL_COMMAND: &str = "crates/modules/todos/application/src/commands/create_todo/handler.rs";
const REAL_ENDPOINT: &str = "crates/modules/todos/interface/src/http/create/endpoint.rs";
const REAL_REPOSITORY: &str =
    "crates/modules/todos/infrastructure/src/repositories/todos/repository_live.rs";
const REAL_POLICY: &str =
    "crates/modules/todos/application/src/policies/is_todo_org_member_policy.rs";
const REAL_ORG_ACL: &str =
    "crates/modules/organization/infrastructure/src/acl/users_lookup/acl_live.rs";
const REAL_WALLET_EVENTS: &str =
    "crates/modules/wallet/interface/src/events/organization/event_adapter.rs";

/// `lint:edges` over the real tree: edges between the crates and tiers that exist, each with the
/// verdict the policy must give, judged against a fresh copy of the workspace.
pub fn real_table() -> Vec<Case> {
    use Expect::{Allows, DenyAllows, DenyRefuses, Refuses};
    let todos = |tier: &str| format!("{REAL_TODOS}/{tier}");
    vec![
        Case {
            name: "real: todos-domain takes database",
            mutations: vec![depend(&todos("domain"), "database")],
            expect: vec![Refuses("module-domain")],
        },
        Case {
            name: "real: todos-domain takes the cqrs runtime",
            mutations: vec![depend(&todos("domain"), "cqrs")],
            expect: vec![Refuses("module-domain")],
        },
        Case {
            name: "real: todos-domain turns the kernel's application feature on",
            mutations: vec![Mutation::AddDependency {
                crate_dir: todos("domain"),
                dependency: "kernel".to_owned(),
                dev: false,
                features: vec!["application".to_owned()],
            }],
            expect: vec![Refuses("domain-kernel-without-application")],
        },
        Case {
            name: "real: todos-application takes organization-exports",
            mutations: vec![depend(&todos("application"), "organization-exports")],
            expect: vec![Refuses("module-application"), DenyRefuses],
        },
        Case {
            name: "real: todos-imports takes organization-exports",
            mutations: vec![depend(&todos("imports"), "organization-exports")],
            expect: vec![Allows("module-imports"), DenyAllows],
        },
        Case {
            name: "real: todos-application takes axum",
            mutations: vec![depend(&todos("application"), "axum")],
            expect: vec![Refuses("module-application"), DenyRefuses],
        },
        Case {
            name: "real: todos-infrastructure takes reqwest (billing's SDK)",
            mutations: vec![depend(&todos("infrastructure"), "reqwest")],
            expect: vec![Refuses("module-infrastructure")],
        },
        Case {
            name: "real: platform-infra takes a module",
            mutations: vec![depend("crates/platform-infra", "todos-module")],
            expect: vec![Refuses("platform-infra")],
        },
        Case {
            name: "real: app takes the Worker entrypoint",
            mutations: vec![depend("crates/app", "platform-worker")],
            expect: vec![Refuses("app")],
        },
        Case {
            name: "real: app takes the workers-rs runtime",
            mutations: vec![depend("crates/app", "worker")],
            expect: vec![Refuses("app"), DenyRefuses],
        },
        Case {
            name: "real: organization's ACL adapter names its imports gateway",
            mutations: vec![append(
                REAL_ORG_ACL,
                "use organization_imports::user_access_queries as _;\n",
            )],
            expect: vec![
                Allows("infrastructure-imports-only-in-acl"),
                Allows("acl-adapters-translate-only"),
            ],
        },
        Case {
            name: "real: organization's ACL adapter reads the database",
            mutations: vec![append(REAL_ORG_ACL, "use database::Database as _;\n")],
            expect: vec![Refuses("acl-adapters-translate-only")],
        },
        Case {
            name: "real: todos' repository names the imports gateway",
            mutations: vec![append(
                REAL_REPOSITORY,
                "use todos_imports::role_access_queries as _;\n",
            )],
            expect: vec![Refuses("infrastructure-imports-only-in-acl")],
        },
        Case {
            name: "real: wallet's event adapter names its imports gateway",
            mutations: vec![append(
                REAL_WALLET_EVENTS,
                "use wallet_imports::organization_access_domain_events as _;\n",
            )],
            expect: vec![
                Allows("interface-imports-only-in-events"),
                Allows("event-adapters-translate"),
            ],
        },
        Case {
            name: "real: a todos endpoint names the imports gateway",
            mutations: vec![append(
                REAL_ENDPOINT,
                "use todos_imports::role_access_queries as _;\n",
            )],
            expect: vec![Refuses("interface-imports-only-in-events")],
        },
        Case {
            name: "real: a query names the todos repository",
            mutations: vec![append(
                REAL_QUERY,
                "use todos_domain::ports::repositories::todos_repository::TodosRepository as _;\n",
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "real: a query names a branded id",
            mutations: vec![append(
                REAL_QUERY,
                "use todos_domain::todo::id::TodoId as _;\n",
            )],
            expect: vec![Allows("queries-read-models-only")],
        },
        Case {
            name: "real: a query loads the aggregate root",
            mutations: vec![append(
                REAL_QUERY,
                "use todos_domain::todo::root::TodoRoot as _;\n",
            )],
            expect: vec![Refuses("queries-read-models-only")],
        },
        Case {
            name: "real: a command reads the database",
            mutations: vec![append(REAL_COMMAND, "use database::Database as _;\n")],
            expect: vec![Refuses("commands-no-database")],
        },
        Case {
            name: "real: a command handler calls root ops",
            mutations: vec![append(
                REAL_COMMAND,
                "use todos_domain::todo::root_ops as _;\n",
            )],
            expect: vec![Allows("root-ops-only-from-command-handlers")],
        },
        Case {
            name: "real: an endpoint calls root ops",
            mutations: vec![append(
                REAL_ENDPOINT,
                "use todos_domain::todo::root_ops as _;\n",
            )],
            expect: vec![
                Refuses("root-ops-only-from-command-handlers"),
                Refuses("endpoints-reach-use-cases"),
            ],
        },
        Case {
            name: "real: an endpoint reaches the persistence helpers",
            mutations: vec![append(
                REAL_ENDPOINT,
                "use platform_infra::database::criteria_to_where as _;\n",
            )],
            expect: vec![Refuses("endpoints-reach-use-cases")],
        },
        Case {
            name: "real: a policy names the todos repository",
            mutations: vec![append(
                REAL_POLICY,
                "use todos_domain::ports::repositories::todos_repository::TodosRepository as _;\n",
            )],
            expect: vec![Refuses("policies-read-models-only")],
        },
        Case {
            name: "real: the repository dispatches on the bus",
            mutations: vec![append(REAL_REPOSITORY, "use cqrs::CommandBus as _;\n")],
            expect: vec![Refuses("repositories-dumb-persistence")],
        },
        Case {
            name: "real: the repository addresses another module's schema",
            mutations: vec![append(
                REAL_REPOSITORY,
                "pub const ZZ: &str = \"SELECT id FROM \\\"user\\\".users\";\n",
            )],
            expect: vec![Refuses("no-cross-schema-sql")],
        },
        Case {
            name: "real: todos' module.rs provides role through role's platform surface",
            mutations: vec![append(
                "crates/modules/todos/module/src/module.rs",
                "use role_module::platform::RoleModule as _;\n",
            )],
            expect: vec![Refuses("platform-surface-only-at-roots")],
        },
        Case {
            name: "real: todos' module.rs provides role through role's wiring surface",
            mutations: vec![append(
                "crates/modules/todos/module/src/module.rs",
                "use role_module::module::RoleModule as _;\n",
            )],
            expect: vec![Allows("platform-surface-only-at-roots")],
        },
        Case {
            name: "real: unsafe in the Worker crate",
            mutations: vec![append(
                "crates/platform-worker/src/lib.rs",
                "pub fn zz() { unsafe {} }\n",
            )],
            expect: vec![Refuses("no-unsafe-code")],
        },
        Case {
            name: "real: unsafe in the xtask",
            mutations: vec![append("xtask/src/main.rs", "fn zz() { unsafe {} }\n")],
            expect: vec![Refuses("no-unsafe-code")],
        },
        Case {
            name: "real: unsafe in a test",
            mutations: vec![append(
                "crates/modules/todos/domain/src/todo/root_ops_test.rs",
                "fn zz() { unsafe {} }\n",
            )],
            expect: vec![Refuses("no-unsafe-code")],
        },
        Case {
            name: "real: database stops taking bytes, leaving its grant unused",
            mutations: vec![Mutation::DropDependency {
                crate_dir: "crates/database".to_owned(),
                dependency: "bytes".to_owned(),
            }],
            expect: vec![Refuses("allowlist-slack")],
        },
        Case {
            name: "real: the stock workspace has no slack",
            mutations: vec![],
            expect: vec![Allows("allowlist-slack"), DenyAllows],
        },
    ]
}
