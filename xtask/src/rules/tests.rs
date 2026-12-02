use pretty_assertions::assert_eq;

use crate::engine::{Engine, Mutation};
use crate::tree::SourceTree;
use crate::workspace::{CrateInfo, DepInfo, DepKind, Workspace};

const MANIFEST: &str = include_str!("../../../crates/architecture.toml");

fn engine() -> Engine {
    match Engine::load(MANIFEST) {
        Ok(engine) => engine,
        Err(errors) => panic!("the manifest refused to load:\n{}", errors.join("\n")),
    }
}

fn workspace_root() -> SourceTree {
    tree(&[(
        "Cargo.toml",
        "[workspace]\nmembers = []\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
    )])
}

fn tree(files: &[(&str, &str)]) -> SourceTree {
    let mut tree = SourceTree::default();
    for (path, content) in files {
        tree.add_file(path, content);
    }
    tree
}

fn rules_reported(engine: &Engine, tree: &SourceTree, workspace: &Workspace) -> Vec<String> {
    let mut rules: Vec<String> = engine
        .check(tree, workspace)
        .into_iter()
        .map(|finding| finding.rule)
        .collect();
    rules.sort();
    rules.dedup();
    rules
}

fn module_crate(dir: &str, name: &str, deps: &[(&str, bool)]) -> CrateInfo {
    CrateInfo {
        name: name.to_owned(),
        dir: dir.to_owned(),
        manifest: String::new(),
        lints_workspace: true,
        deps: deps
            .iter()
            .map(|(dep, workspace)| DepInfo {
                name: (*dep).to_owned(),
                kind: DepKind::Normal,
                workspace: *workspace,
                rename: None,
                features: Vec::new(),
                default_features: true,
                optional: false,
            })
            .collect(),
        roots: Vec::new(),
        features: std::collections::BTreeMap::new(),
    }
}

#[test]
fn the_real_manifest_loads_and_every_rule_refuses_its_probe() {
    let engine = engine();
    assert!(engine.rules.len() > 50);
}

#[test]
fn a_rule_that_does_not_refuse_its_probe_refuses_to_load() {
    let vacuous = r#"
version = 1

[[requires]]
id = "vacuous"
files = ["crates/modules/{module}/application/src/commands/{concept}/handler.rs"]
requires = ["{dir}/handler_test.rs"]
message = "m"
probe = { path = "crates/modules/todos/application/src/commands/x/command.rs" }
"#;
    let errors = Engine::load(vacuous).err().unwrap_or_default();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("[vacuous] does not reject its own probe"));
}

#[test]
fn a_template_naming_an_uncaptured_name_is_reported() {
    let broken = r#"
version = 1

[[requires]]
id = "broken"
files = ["crates/modules/{module}/x.rs"]
requires = ["{nothing}/y.rs"]
message = "m"
probe = { path = "crates/modules/todos/x.rs" }
"#;
    let engine = Engine::load(broken).ok();
    let findings = engine
        .map(|engine| {
            engine.check(
                &tree(&[("crates/modules/todos/x.rs", "")]),
                &Workspace::default(),
            )
        })
        .unwrap_or_default();
    assert!(
        findings
            .iter()
            .any(|finding| finding.detail.contains("{nothing}"))
    );
}

#[test]
fn a_command_folder_admits_only_its_four_files() {
    let engine = engine();
    let found = engine.check_rule(
        "application-command",
        &tree(&[
            (
                "crates/modules/todos/application/src/commands/create_todo/mod.rs",
                "",
            ),
            (
                "crates/modules/todos/application/src/commands/create_todo/helpers.rs",
                "",
            ),
        ]),
        &Workspace::default(),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].file,
        "crates/modules/todos/application/src/commands/create_todo/helpers.rs"
    );
}

#[test]
fn literal_folders_beat_captures() {
    let engine = engine();
    let ports = tree(&[(
        "crates/modules/todos/domain/src/ports/repositories/mod.rs",
        "",
    )]);
    assert!(
        engine
            .check_rule("domain-subdomain", &ports, &Workspace::default())
            .is_empty()
    );
    assert!(
        engine
            .check_rule("domain-ports", &ports, &Workspace::default())
            .is_empty()
    );
}

#[test]
fn a_handler_owes_its_test_and_passes_with_it() {
    let engine = engine();
    let handler = "crates/modules/todos/application/src/commands/create_todo/handler.rs";
    let without = engine.check_rule(
        "command-handler-test",
        &tree(&[(handler, "")]),
        &Workspace::default(),
    );
    assert_eq!(without.len(), 1);
    let with = engine.check_rule(
        "command-handler-test",
        &tree(&[
            (handler, ""),
            (
                "crates/modules/todos/application/src/commands/create_todo/handler_test.rs",
                "",
            ),
        ]),
        &Workspace::default(),
    );
    assert!(with.is_empty());
}

#[test]
fn login_is_exempt_from_the_integration_test_but_owes_a_token() {
    let engine = engine();
    let endpoint = "crates/modules/auth/interface/src/http/login/endpoint.rs";
    let token = "crates/modules/auth/interface/src/http/login/endpoint_test.rs";
    let files = tree(&[(endpoint, ""), (token, "// coverage: Playwright\n")]);
    assert!(
        engine
            .check_rule("endpoint-integration-test", &files, &Workspace::default())
            .is_empty()
    );
    assert!(
        engine
            .check_rule(
                "login-logout-endpoint-unit-token",
                &files,
                &Workspace::default()
            )
            .is_empty()
    );
}

#[test]
fn the_root_is_named_for_its_subdomain() {
    let engine = engine();
    let path = "crates/modules/todos/domain/src/api_token/root.rs";
    let good = tree(&[(path, "pub struct ApiTokenRoot { pub id: u8 }\n")]);
    assert!(
        engine
            .check_rule("root-named-for-subdomain", &good, &Workspace::default())
            .is_empty()
    );
    let bad = tree(&[(path, "pub struct TokenRoot;\n")]);
    assert_eq!(
        engine
            .check_rule("root-named-for-subdomain", &bad, &Workspace::default())
            .len(),
        1
    );
}

#[test]
fn a_handler_is_named_for_its_folder() {
    let engine = engine();
    let path = "crates/modules/todos/application/src/queries/find_todo/handler.rs";
    let wrong = tree(&[(path, "pub fn other_handler() {}\nfn private_handler() {}\n")]);
    let found = engine.check_rule("one-handler-per-file", &wrong, &Workspace::default());
    assert_eq!(found.len(), 1);
    assert!(found[0].detail.contains("find_todo_handler"));
}

#[test]
fn exports_declare_only_their_own_grants() {
    let engine = engine();
    let path = "crates/modules/user/exports/src/lib.rs";
    let good = tree(&[(
        path,
        "#![forbid(unsafe_code)]\npub mod user_access_queries { pub use x::Y; }\n",
    )]);
    assert!(
        engine
            .check_rule("exports-declare-grants-only", &good, &Workspace::default())
            .is_empty()
    );
    let foreign = tree(&[(path, "pub mod role_access_queries {}\npub use x::Y;\n")]);
    assert_eq!(
        engine
            .check_rule(
                "exports-declare-grants-only",
                &foreign,
                &Workspace::default()
            )
            .len(),
        2
    );
}

#[test]
fn exports_admit_a_consumer_qualified_grant_of_their_own_module_only() {
    let engine = engine();
    let path = "crates/modules/user/exports/src/lib.rs";
    let count = |source: &str| {
        engine
            .check_rule(
                "exports-declare-grants-only",
                &tree(&[(path, source)]),
                &Workspace::default(),
            )
            .len()
    };
    assert_eq!(count("pub mod user_sign_in_access_queries {}\n"), 0);
    assert_eq!(count("pub mod zz_peer_queries {}\n"), 1);
    assert_eq!(count("pub mod role_access_queries {}\n"), 1);
    assert_eq!(count("pub mod role_sign_in_access_queries {}\n"), 1);
    assert_eq!(count("pub mod user_sign_in_queries {}\n"), 1);
}

#[test]
fn queries_may_name_ids_and_acl_ports_only() {
    let engine = engine();
    let path = "crates/modules/todos/application/src/queries/find_todo/handler.rs";
    let source = "use todos_domain::todo::id::TodoId;\n\
                  use todos_domain::ports::acl::user_acl::UserAcl;\n\
                  use todos_domain::todo::root::TodoRoot;\n\
                  fn f() { todos_domain::todo::specification::active(); }\n";
    let found = engine.check_rule(
        "queries-read-models-only",
        &tree(&[(path, source)]),
        &Workspace::default(),
    );
    let lines: Vec<usize> = found.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, vec![3, 4]);
}

#[test]
fn the_crate_graph_is_an_allowlist_with_own_module_captures() {
    let engine = engine();
    let workspace = Workspace {
        crates: vec![
            module_crate(
                "crates/modules/todos/application",
                "todos-application",
                &[
                    ("todos-domain", true),
                    ("user-domain", true),
                    ("serde", false),
                    ("axum", false),
                ],
            ),
            module_crate(
                "crates/modules/todos/imports",
                "todos-imports",
                &[("user-exports", true)],
            ),
        ],
    };
    let found = engine.check(&workspace_root(), &workspace);
    let details: Vec<&str> = found
        .iter()
        .map(|finding| finding.detail.as_str())
        .collect();
    assert_eq!(found.len(), 2, "{details:?}");
    assert!(details[0].contains("`axum`") || details[1].contains("`axum`"));
    assert!(
        details
            .iter()
            .any(|detail| detail.contains("`user-domain`"))
    );
}

#[test]
fn an_undeclared_crate_and_a_misnamed_package_are_reported() {
    let engine = engine();
    let workspace = Workspace {
        crates: vec![
            module_crate("crates/modules/todos/helpers", "todos-helpers", &[]),
            module_crate("crates/modules/todos/domain", "todo-domain", &[]),
        ],
    };
    let rules = rules_reported(&engine, &workspace_root(), &workspace);
    assert_eq!(rules, vec!["crate-kind-declared", "module-domain"]);
}

#[test]
fn cross_schema_sql_is_reported_with_the_module_schema() {
    let engine = engine();
    let path = "crates/modules/role/infrastructure/src/repositories/role/repository_live.rs";
    let own = tree(&[(path, "const Q: &str = \"SELECT * FROM platform.roles\";\n")]);
    assert!(
        engine
            .check_rule("no-cross-schema-sql", &own, &Workspace::default())
            .is_empty()
    );
    let foreign = tree(&[(
        path,
        "const Q: &str = \"SELECT * FROM \\\"user\\\".users\";\n",
    )]);
    let found = engine.check_rule("no-cross-schema-sql", &foreign, &Workspace::default());
    assert_eq!(found.len(), 1);
    assert!(found[0].detail.contains("`platform` schema"));
}

#[test]
fn every_rule_probe_plants_in_memory() {
    let engine = engine();
    for rule in &engine.rules {
        let (tree, workspace) = engine.plant_in_memory(&rule.probe());
        assert!(
            !engine.check_rule(rule.id(), &tree, &workspace).is_empty(),
            "{}",
            rule.id()
        );
    }
}

#[test]
fn mutations_name_what_they_plant() {
    let mutation = Mutation::WriteFile {
        path: "a/b/".into(),
        content: String::new(),
    };
    let (tree, _) = engine().plant_in_memory(&mutation);
    assert!(tree.dirs.contains("a/b"));
}

#[test]
fn a_message_missing_from_its_group_is_reported_and_passes_once_named() {
    let engine = engine();
    let command = (
        "crates/modules/todos/application/src/commands/create_todo/command.rs",
        "pub struct CreateTodoCommand;\nimpl cqrs::Message for CreateTodoCommand {}\n",
    );
    let group = |named: &str| {
        format!(
            "pub mod create_todo;\ncqrs::command_group! {{\n    pub struct TodosCommandGroup;\n    \
             pub struct TodosCommandHandlers {{ create_todo: create_todo::command::{named} }}\n}}\n"
        )
    };
    let mod_rs = "crates/modules/todos/application/src/commands/mod.rs";
    let missing = engine.check_rule(
        "messages-belong-to-a-group",
        &tree(&[command, (mod_rs, &group("OtherCommand"))]),
        &Workspace::default(),
    );
    assert_eq!(missing.len(), 1);
    let named = engine.check_rule(
        "messages-belong-to-a-group",
        &tree(&[command, (mod_rs, &group("CreateTodoCommand"))]),
        &Workspace::default(),
    );
    assert!(named.is_empty());
}

#[test]
fn a_message_in_a_test_only_module_or_test_file_owes_no_group() {
    let engine = engine();
    let findings = engine.check_rule(
        "messages-belong-to-a-group",
        &tree(&[
            (
                "crates/modules/todos/application/src/commands/create_todo/command.rs",
                "#[cfg(test)]\nmod fixtures { impl cqrs::Message for Local {} }\n",
            ),
            (
                "crates/modules/todos/application/src/commands/create_todo/handler_test.rs",
                "impl cqrs::Message for Local {}\n",
            ),
        ]),
        &Workspace::default(),
    );
    assert!(findings.is_empty());
}

#[test]
fn events_owe_their_wire_test() {
    let engine = engine();
    let events = "crates/modules/todos/domain/src/todo/events.rs";
    let without = engine.check_rule("events-test", &tree(&[(events, "")]), &Workspace::default());
    assert_eq!(without.len(), 1);
    let with = engine.check_rule(
        "events-test",
        &tree(&[
            (events, ""),
            ("crates/modules/todos/domain/src/todo/events_test.rs", ""),
        ]),
        &Workspace::default(),
    );
    assert!(with.is_empty());
}

#[test]
fn an_allowlist_entry_no_crate_takes_is_slack() {
    let engine = engine();
    let workspace = Workspace {
        crates: vec![module_crate(
            "crates/modules/todos/domain",
            "todos-domain",
            &[("kernel", true)],
        )],
    };
    let slack: Vec<String> = engine
        .slack(&workspace)
        .into_iter()
        .map(|finding| finding.detail)
        .collect();
    assert!(
        slack.iter().any(|detail| detail.contains("grants `serde`")),
        "{slack:?}"
    );
    assert!(
        !slack
            .iter()
            .any(|detail| detail.contains("grants `kernel`")),
        "{slack:?}"
    );
}

#[test]
fn an_only_entry_refuses_the_modules_it_does_not_name() {
    let engine = engine();
    let workspace = Workspace {
        crates: vec![
            module_crate(
                "crates/modules/todos/domain",
                "todos-domain",
                &[("sha2", false)],
            ),
            module_crate(
                "crates/modules/auth/domain",
                "auth-domain",
                &[("sha2", false)],
            ),
        ],
    };
    let found = engine.check_rule("module-domain", &workspace_root(), &workspace);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].file.contains("todos"));
}

#[test]
fn unsafe_is_found_in_code_tests_and_macro_bodies_but_not_comments() {
    use crate::syntax::unsafe_lines;
    let text = "// unsafe\nfn a() { unsafe {} }\nmacro_rules! m { () => { unsafe { } } }\nconst S: &str = \"unsafe\";\n#[cfg(test)]\nmod t { unsafe fn b() {} }\n";
    assert_eq!(unsafe_lines(text), vec![2, 3, 6]);
}
