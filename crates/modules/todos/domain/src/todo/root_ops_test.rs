use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::id::TodoId;
use super::root::TodoRoot;
use super::root_ops::{CreateInput, UpdateInput, complete, create, update};

const TODO: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 00:00 UTC);

fn fresh() -> TodoRoot {
    create(CreateInput {
        id: TODO,
        organization_id: ORG,
        title: "Buy milk".to_owned(),
        now: NOW,
    })
}

#[test]
fn create_constructs_an_incomplete_todo_with_the_given_id_title_org_and_timestamps() {
    assert_eq!(
        fresh(),
        TodoRoot {
            id: TODO,
            organization_id: ORG,
            title: "Buy milk".to_owned(),
            completed: false,
            created_at: NOW,
            updated_at: NOW,
        }
    );
}

#[test]
fn update_replaces_title_completed_and_advances_updated_at_preserving_id_org_created_at() {
    let updated = update(
        &fresh(),
        UpdateInput {
            title: "Buy oat milk".to_owned(),
            completed: true,
            now: LATER,
        },
    );

    assert_eq!(
        updated,
        TodoRoot {
            id: TODO,
            organization_id: ORG,
            title: "Buy oat milk".to_owned(),
            completed: true,
            created_at: NOW,
            updated_at: LATER,
        }
    );
}

#[test]
fn complete_flips_completed_to_true_and_re_stamps_updated_at_without_touching_the_title() {
    let completed = complete(&fresh(), LATER);

    assert_eq!(
        (completed.completed, completed.title, completed.updated_at),
        (true, "Buy milk".to_owned(), LATER)
    );
}

#[test]
fn complete_is_idempotent_completing_an_already_done_todo_just_re_stamps_updated_at() {
    let once = complete(&fresh(), NOW);
    let twice = complete(&once, LATER);

    assert_eq!((twice.completed, twice.updated_at), (true, LATER));
}

#[test]
fn update_and_complete_return_new_instances_without_mutating_the_input() {
    let todo = fresh();
    update(
        &todo,
        UpdateInput {
            title: "changed".to_owned(),
            completed: true,
            now: LATER,
        },
    );
    complete(&todo, LATER);

    assert_eq!(todo, fresh());
}
