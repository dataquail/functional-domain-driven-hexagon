use std::collections::BTreeSet;

use pretty_assertions::assert_eq;

use crate::migrator::{MIGRATIONS, MODULE_SCHEMAS};

fn files_on_disk() -> BTreeSet<String> {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");

    std::fs::read_dir(directory)
        .expect("the migrations directory exists")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter_map(|file| file.strip_suffix(".sql").map(str::to_owned))
        .collect()
}

#[test]
fn registers_exactly_the_migration_files_on_disk() {
    let registered: BTreeSet<String> = MIGRATIONS
        .iter()
        .map(|migration| format!("{:04}_{}", migration.id, migration.name))
        .collect();

    assert_eq!(registered, files_on_disk());
}

#[test]
fn orders_every_migration_by_a_contiguous_id() {
    let ids: Vec<i32> = MIGRATIONS.iter().map(|migration| migration.id).collect();
    let expected: Vec<i32> = (1..=25).collect();

    assert_eq!(ids, expected);
    assert_eq!(MIGRATIONS[0].name, "create_schema_user");
    assert_eq!(MIGRATIONS[1].name, "create_schema_organization");
}

#[test]
fn creates_a_schema_for_every_module_that_owns_one() {
    for schema in MODULE_SCHEMAS {
        let name = format!("create_schema_{schema}");
        assert!(
            MIGRATIONS.iter().any(|migration| migration.name == name),
            "no migration named {name}"
        );
    }
}

#[test]
fn embeds_a_statement_in_every_migration() {
    for migration in MIGRATIONS {
        assert!(
            migration.sql.trim_end().ends_with(';'),
            "{} is empty",
            migration.name
        );
    }
}
