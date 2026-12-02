use pretty_assertions::assert_eq;

use crate::auth::CookieCodec;

#[test]
fn signs_as_the_ts_codec_does() {
    // createHmac("sha256", "secret").update("abc").digest("base64url")
    let codec = CookieCodec::for_secret("secret");
    assert_eq!(
        codec.sign("abc"),
        "abc.mUba1OAOkT_Ivo5dP34RCkqegy-D-wnDRShdeGONig4"
    );
}

#[test]
fn verifies_what_it_signed_and_answers_the_id() {
    let codec = CookieCodec::for_secret("0".repeat(64));
    let sealed = codec.sign("session-1.with.dots");
    assert_eq!(
        codec.verify(&sealed),
        Some("session-1.with.dots".to_owned())
    );
}

#[test]
fn refuses_a_forged_tampered_or_shapeless_value() {
    let codec = CookieCodec::for_secret("secret");
    let other = CookieCodec::for_secret("other");
    let sealed = codec.sign("abc");

    assert_eq!(codec.verify(&other.sign("abc")), None);
    assert_eq!(codec.verify(&sealed.replacen("abc", "abd", 1)), None);
    assert_eq!(codec.verify(&format!("{sealed}x")), None);
    assert_eq!(codec.verify("no-dot"), None);
    assert_eq!(codec.verify(".leading-dot"), None);
    assert_eq!(codec.verify(""), None);
}
