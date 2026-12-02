use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde::{Deserialize, Serialize};

/// What the login endpoint packs into the PKCE cookie and the callback unpacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PkcePayload {
    pub state: String,
    pub code_verifier: String,
}

pub const PKCE_COOKIE_NAME: &str = "oidc_pkce";

/// Long enough for the OIDC handshake, short enough that an abandoned one expires.
pub const PKCE_COOKIE_MAX_AGE_MS: i64 = 300_000;

// Node's base64url decoder takes padding or none, so a padded value still decodes.
const LENIENT_URL_SAFE: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

pub fn encode_pkce_payload(payload: &PkcePayload) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_string(payload).unwrap_or_default())
}

/// The payload, when `encoded` is base64url JSON of exactly that shape: it is browser input.
pub fn decode_pkce_payload(encoded: &str) -> Option<PkcePayload> {
    let json = LENIENT_URL_SAFE.decode(encoded).ok()?;
    serde_json::from_slice(&json).ok()
}
