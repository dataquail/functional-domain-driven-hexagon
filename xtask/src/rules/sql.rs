use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use super::Selector;
use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{Manifest, SqlRule};
use crate::syntax::string_literals;
use crate::tree::is_test_file;

pub fn compile(manifest: &Manifest, errors: &mut Vec<String>, rules: &mut Vec<Box<dyn Rule>>) {
    for rule in &manifest.sql {
        if !rule.paths.iter().all(|path| path.contains("{module}")) {
            errors.push(format!("[{}] every path must capture {{module}}", rule.id));
        }
        rules.push(Box::new(Sql {
            selector: Selector::new(&rule.id, &rule.paths, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
}

/// Set-returning functions, values lists and keywords that follow FROM/UPDATE without naming a
/// table.
const NOT_A_TABLE: [&str; 6] = [
    "unnest",
    "values",
    "generate_series",
    "jsonb_to_recordset",
    "set",
    "lateral",
];
/// `ON CONFLICT … DO UPDATE SET x = excluded.x` names the proposed row, not a schema.
const NOT_A_SCHEMA: [&str; 1] = ["excluded"];

static SQL_START: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?is)^\s*(SELECT|INSERT|UPDATE|DELETE|WITH)\s").ok());
static TABLE_REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b(?P<keyword>FROM|JOIN|INSERT\s+INTO|UPDATE|DELETE\s+FROM)\s+(?:"?(?P<schema>[a-z_][a-z0-9_]*)"?\s*\.\s*)?"?(?P<table>[a-z_][a-z0-9_]*)"?(?P<call>\s*\()?"#,
    )
    .ok()
});
static CTE_NAME: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:WITH(?:\s+RECURSIVE)?|,)\s+([a-z_][a-z0-9_]*)\s+AS\s*\(").ok()
});
static LINE_COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?m)--.*$").ok());
static BLOCK_COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").ok());

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlProblem {
    Unqualified { table: String },
    ForeignSchema { schema: String, table: String },
}

/// The table references of one SQL statement that do not address `own_schema`.
pub fn sql_problems(text: &str, own_schema: &str) -> Vec<SqlProblem> {
    let (Some(start), Some(reference), Some(cte), Some(line), Some(block)) = (
        SQL_START.as_ref(),
        TABLE_REFERENCE.as_ref(),
        CTE_NAME.as_ref(),
        LINE_COMMENT.as_ref(),
        BLOCK_COMMENT.as_ref(),
    ) else {
        return Vec::new();
    };
    if !start.is_match(text) {
        return Vec::new();
    }
    let without_line = line.replace_all(text, "");
    let text = block.replace_all(&without_line, "");
    let local_names: BTreeSet<String> = cte
        .captures_iter(&text)
        .filter_map(|found| found.get(1).map(|name| name.as_str().to_lowercase()))
        .collect();
    let mut problems = Vec::new();
    let mut reported = BTreeSet::new();
    for found in reference.captures_iter(&text) {
        let Some(table) = found.name("table").map(|table| table.as_str().to_owned()) else {
            continue;
        };
        let lower = table.to_lowercase();
        let keyword = found
            .name("keyword")
            .map_or(String::new(), |k| k.as_str().to_uppercase());
        let reads = keyword == "FROM" || keyword == "JOIN";
        if reads && found.name("call").is_some() {
            continue;
        }
        match found
            .name("schema")
            .map(|schema| schema.as_str().to_lowercase())
        {
            None => {
                if NOT_A_TABLE.contains(&lower.as_str()) || local_names.contains(&lower) {
                    continue;
                }
                if reported.insert(lower.clone()) {
                    problems.push(SqlProblem::Unqualified { table });
                }
            }
            Some(schema) => {
                if schema == own_schema || NOT_A_SCHEMA.contains(&schema.as_str()) {
                    continue;
                }
                if reported.insert(format!("{schema}.{lower}")) {
                    problems.push(SqlProblem::ForeignSchema { schema, table });
                }
            }
        }
    }
    problems
}

struct Sql {
    rule: SqlRule,
    selector: Selector,
}

fn own_schema<'a>(schema_by_module: &'a BTreeMap<String, String>, module: &'a str) -> &'a str {
    schema_by_module.get(module).map_or(module, String::as_str)
}

impl Rule for Sql {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "sql"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, file) in cx.rust_files() {
            if is_test_file(path) {
                continue;
            }
            let Some(captures) = self.selector.captures(path) else {
                continue;
            };
            let Some(module) = captures.get("module") else {
                continue;
            };
            let schema = own_schema(&cx.shared.schema_by_module, module);
            for literal in string_literals(file) {
                for problem in sql_problems(&literal.value, schema) {
                    let detail = match problem {
                        SqlProblem::Unqualified { table } => format!(
                            "table `{table}` is not schema-qualified; address it as `\"{schema}\".{table}`"
                        ),
                        SqlProblem::ForeignSchema {
                            schema: foreign,
                            table,
                        } => format!(
                            "module `{module}` owns the `{schema}` schema and must not address `{foreign}.{table}`"
                        ),
                    };
                    out.push(Finding {
                        file: path.to_owned(),
                        line: literal.line,
                        rule: self.rule.id.clone(),
                        detail,
                        message: self.rule.message.clone(),
                    });
                }
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        cx.rust_files()
            .any(|(path, _)| !is_test_file(path) && self.selector.captures(path).is_some())
    }

    fn probe(&self) -> Mutation {
        Mutation::WriteFile {
            path: self.rule.probe.path.clone(),
            content: self.rule.probe.source.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn own_schema_passes_quoted_or_not() {
        assert!(sql_problems(r#"SELECT * FROM "user".users WHERE id = $1"#, "user").is_empty());
        assert!(sql_problems("SELECT * FROM todos.todos", "todos").is_empty());
    }

    #[test]
    fn a_foreign_schema_is_reported() {
        assert_eq!(
            sql_problems(
                r#"SELECT * FROM todos.todos JOIN "user".users u ON true"#,
                "todos"
            ),
            vec![SqlProblem::ForeignSchema {
                schema: "user".into(),
                table: "users".into()
            }]
        );
    }

    #[test]
    fn an_unqualified_table_is_reported() {
        assert_eq!(
            sql_problems("delete from sessions where id = $1", "auth"),
            vec![SqlProblem::Unqualified {
                table: "sessions".into()
            }]
        );
    }

    #[test]
    fn functions_ctes_and_upserts_are_not_tables() {
        let text = "WITH picked AS (SELECT id FROM unnest($1::uuid[]) AS id) \
                    INSERT INTO platform.roles (id) SELECT id FROM picked \
                    ON CONFLICT (id) DO UPDATE SET id = excluded.id \
                    RETURNING EXTRACT(EPOCH FROM now())";
        assert!(sql_problems(text, "platform").is_empty());
    }

    #[test]
    fn text_that_is_not_a_statement_is_ignored() {
        assert!(sql_problems("failed to read from cache", "todos").is_empty());
    }

    #[test]
    fn comments_are_stripped() {
        assert!(
            sql_problems("SELECT 1 -- FROM other.table\n FROM todos.todos", "todos").is_empty()
        );
    }
}
