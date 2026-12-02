use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::ApiTokenId;
use super::root::ApiTokenRoot;
use super::root_ops::{API_TOKEN_PREFIX, MintInput, assemble_token, display_prefix, mint, touch};

const ID: ApiTokenId = ApiTokenId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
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

#[test]
fn mint_populates_required_fields_and_starts_unrevoked() {
    let expires_at = NOW + Duration::days(90);
    let token = minted(Some(expires_at));

    assert_eq!(
        token,
        ApiTokenRoot {
            id: ID,
            user_id: USER,
            token_hash: "hash".to_owned(),
            prefix: "pat_abcd1234".to_owned(),
            label: "ci".to_owned(),
            expires_at: Some(expires_at),
            revoked_at: None,
            created_at: NOW,
            last_used_at: NOW,
        }
    );
}

#[test]
fn touch_advances_last_used_at_but_never_extends_expires_at() {
    let expires_at = NOW + Duration::days(90);
    let seed = minted(Some(expires_at));
    let later = NOW + Duration::days(1);

    let touched = touch(&seed, later);

    assert_eq!(touched.last_used_at, later);
    assert_eq!(touched.expires_at, Some(expires_at));
    assert_eq!(
        (touched.id, touched.created_at, touched.token_hash),
        (seed.id, seed.created_at, seed.token_hash)
    );
}

#[test]
fn assembles_the_wire_format_pat_public_id_secret() {
    assert_eq!(
        assemble_token("abcd1234", "secret"),
        format!("{API_TOKEN_PREFIX}_abcd1234_secret")
    );
}

#[test]
fn derives_a_non_secret_display_prefix_that_omits_the_secret() {
    let token = assemble_token("abcd1234", "supersecretvalue");
    let prefix = display_prefix("abcd1234");

    assert_eq!(prefix, "pat_abcd1234");
    assert!(!prefix.contains("supersecretvalue"));
    assert!(token.starts_with(&prefix));
}
