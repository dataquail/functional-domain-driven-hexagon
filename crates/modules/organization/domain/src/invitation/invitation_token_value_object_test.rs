use pretty_assertions::assert_eq;

use super::invitation_token_value_object::{InvitationTokenValueObject, TOKEN_BYTES};

fn encode(bytes: &[u8]) -> String {
    InvitationTokenValueObject::from_random_bytes(bytes).into_string()
}

#[test]
fn encodes_as_unpadded_base64url() {
    assert_eq!(encode(b""), "");
    assert_eq!(encode(b"f"), "Zg");
    assert_eq!(encode(b"fo"), "Zm8");
    assert_eq!(encode(b"foo"), "Zm9v");
    assert_eq!(encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn uses_the_url_safe_alphabet() {
    assert_eq!(encode(&[0xfb, 0xff, 0xbf]), "-_-_");
}

#[test]
fn a_token_of_thirty_two_bytes_is_forty_three_characters() {
    assert_eq!(encode(&[7; TOKEN_BYTES]).len(), 43);
}
