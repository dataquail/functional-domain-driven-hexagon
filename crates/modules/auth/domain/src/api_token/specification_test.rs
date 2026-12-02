use kernel::ddd::{Criteria, Scalar, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::ApiTokenId;
use super::root::ApiTokenRoot;
use super::root_ops::{MintInput, mint};
use super::specification::{for_user, is_expired, with_hash, with_id};

const ID: ApiTokenId = ApiTokenId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_ID: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const OTHER_USER: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn minted(expires_at: Option<OffsetDateTime>) -> ApiTokenRoot {
    mint(MintInput {
        id: ID,
        user_id: USER,
        token_hash: "hash".to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: NOW,
        expires_at,
    })
}

fn active() -> ApiTokenRoot {
    minted(Some(NOW + Duration::days(90)))
}

#[test]
fn with_id_matches_the_token_with_the_given_id_and_no_other() {
    assert!(with_id(ID).is_satisfied_by(&active()));
    assert!(!with_id(OTHER_ID).is_satisfied_by(&active()));
}

#[test]
fn with_id_carries_an_eq_criteria_over_the_id_column() {
    assert_eq!(
        with_id(ID).criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Uuid(ID.into_uuid()),
        }
    );
}

#[test]
fn with_hash_matches_the_token_with_the_given_hash_and_no_other() {
    assert!(with_hash("hash").is_satisfied_by(&active()));
    assert!(!with_hash("other").is_satisfied_by(&active()));
}

#[test]
fn with_hash_carries_an_eq_criteria_over_the_token_hash_column() {
    assert_eq!(
        with_hash("hash").criteria(),
        &Criteria::Eq {
            field: "tokenHash",
            value: Scalar::Text("hash".to_owned()),
        }
    );
}

#[test]
fn for_user_matches_the_owners_active_tokens_and_excludes_revoked_or_foreign_ones() {
    let revoked = ApiTokenRoot {
        revoked_at: Some(NOW),
        ..active()
    };

    assert!(for_user(USER).is_satisfied_by(&active()));
    assert!(!for_user(USER).is_satisfied_by(&revoked));
    assert!(!for_user(OTHER_USER).is_satisfied_by(&active()));
}

#[test]
fn for_user_carries_an_and_of_the_user_id_eq_and_the_revoked_at_is_null() {
    assert_eq!(
        for_user(USER).criteria(),
        &Criteria::And(vec![
            Criteria::Eq {
                field: "userId",
                value: Scalar::Uuid(USER.into_uuid()),
            },
            Criteria::IsNull { field: "revokedAt" },
        ])
    );
}

#[test]
fn is_expired_is_false_before_the_expiry_instant_and_true_at_after_it() {
    let expires_at = NOW + Duration::days(90);
    let token = minted(Some(expires_at));

    assert!(!is_expired(&token, NOW));
    assert!(is_expired(&token, expires_at));
    assert!(is_expired(&token, expires_at + Duration::seconds(1)));
}

#[test]
fn is_expired_treats_an_absent_expires_at_as_non_expiring() {
    assert!(!is_expired(&minted(None), NOW + Duration::days(100_000)));
}
