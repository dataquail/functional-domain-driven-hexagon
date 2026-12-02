use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::errors::UserCodeEntropyExhausted;
use super::id::DeviceGrantId;
use super::root::{DeviceGrantRoot, DeviceGrantStatus};
use super::root_ops::{StartInput, USER_CODE_ALPHABET, approve, start, to_user_code};

const ID: DeviceGrantId =
    DeviceGrantId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn started() -> DeviceGrantRoot {
    start(StartInput {
        id: ID,
        device_code_hash: "hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        now: NOW,
        ttl_seconds: 600,
    })
}

fn is_user_code(code: &str) -> bool {
    let (head, tail) = code.split_once('-').unwrap_or_default();
    let valid =
        |part: &str| part.len() == 4 && part.chars().all(|ch| USER_CODE_ALPHABET.contains(ch));
    valid(head) && valid(tail)
}

#[test]
fn start_creates_a_pending_unapproved_grant_with_a_ttld_expiry() {
    let grant = started();

    assert_eq!(grant.status, DeviceGrantStatus::Pending);
    assert_eq!((grant.user_id, grant.approved_at), (None, None));
    assert_eq!(grant.created_at, NOW);
    assert_eq!(grant.expires_at, NOW + Duration::seconds(600));
}

#[test]
fn approve_binds_the_grant_to_the_approving_user_and_stamps_approved_at() {
    let later = NOW + Duration::seconds(30);

    let approved = approve(&started(), USER, later);

    assert_eq!(approved.status, DeviceGrantStatus::Approved);
    assert_eq!(approved.user_id, Some(USER));
    assert_eq!(approved.approved_at, Some(later));
    assert_eq!(
        (approved.id, approved.expires_at),
        (ID, started().expires_at)
    );
}

#[test]
fn to_user_code_formats_8_chars_as_xxxx_xxxx_from_the_confusable_free_alphabet() {
    assert_eq!(
        to_user_code(&[0, 1, 2, 3, 4, 5, 6, 7]),
        Ok("ABCD-EFGH".to_owned())
    );
}

#[test]
fn to_user_code_maps_every_byte_into_the_alphabet_modulo_and_omits_0_o_1_i() {
    let code = to_user_code(&[255, 254, 253, 252, 251, 250, 249, 248]).unwrap();

    assert!(is_user_code(&code));
    assert!(!code.contains(['O', '0', '1', 'I']));
}

#[test]
fn to_user_code_consumes_the_first_8_usable_bytes_the_32_char_alphabet_divides_256_so_none_are_rejected()
 {
    assert_eq!(
        to_user_code(&[0, 1, 2, 3, 4, 5, 6, 7, 99, 99]),
        Ok("ABCD-EFGH".to_owned())
    );
}

#[test]
fn to_user_code_fails_when_there_are_too_few_bytes_to_build_8_characters() {
    assert_eq!(to_user_code(&[0, 1, 2]), Err(UserCodeEntropyExhausted {}));
}
