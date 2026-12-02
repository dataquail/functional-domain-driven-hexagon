use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::SessionId;
use super::root::SessionRoot;
use super::root_ops::{CreateInput, create, touch};

const ID: SessionId = SessionId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session(subject: &str) -> SessionRoot {
    create(CreateInput {
        id: ID,
        user_id: USER,
        subject: subject.to_owned(),
        now: NOW,
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

#[test]
fn create_populates_required_fields_and_starts_unrevoked() {
    let session = session("identity-sub-1");

    assert_eq!(
        (session.id, session.user_id, session.subject.as_str()),
        (ID, USER, "identity-sub-1")
    );
    assert_eq!(session.revoked_at, None);
    assert_eq!((session.created_at, session.last_used_at), (NOW, NOW));
}

#[test]
fn create_computes_expires_at_as_now_plus_ttl_seconds() {
    assert_eq!(session("s").expires_at, NOW + Duration::seconds(3600));
}

#[test]
fn create_computes_absolute_expires_at_as_now_plus_absolute_ttl_seconds_and_is_later_than_expires_at()
 {
    let session = session("s");

    assert_eq!(session.absolute_expires_at, NOW + Duration::seconds(43200));
    assert!(session.expires_at < session.absolute_expires_at);
}

#[test]
fn touch_advances_expires_at_to_now_plus_ttl_seconds_and_updates_last_used_at() {
    let later = NOW + Duration::seconds(1800);

    let touched = touch(&session("s"), later, 3600);

    assert_eq!(touched.expires_at, later + Duration::seconds(3600));
    assert_eq!(touched.last_used_at, later);
}

#[test]
fn touch_clamps_expires_at_to_absolute_expires_at_when_the_new_window_would_exceed_the_cap() {
    let seed = session("s");
    let near_cap = NOW + Duration::seconds(43000);

    let touched = touch(&seed, near_cap, 3600);

    assert_eq!(touched.expires_at, seed.absolute_expires_at);
    assert_eq!(touched.last_used_at, near_cap);
}

#[test]
fn touch_preserves_identity_ownership_subject_created_at_absolute_expires_at_revoked_at() {
    let seed = session("s");

    let touched = touch(&seed, NOW + Duration::seconds(60), 3600);

    assert_eq!(
        SessionRoot {
            expires_at: seed.expires_at,
            last_used_at: seed.last_used_at,
            ..touched
        },
        seed
    );
}
