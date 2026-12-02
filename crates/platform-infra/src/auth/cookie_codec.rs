use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::config::Redacted;

/// Seals a cookie value as `<id>.<base64url HMAC-SHA256(secret, id)>`: a script that can read
/// the cookie cannot mint or alter one. Signs the session and the PKCE cookie alike.
#[derive(Clone)]
pub struct CookieCodec {
    secret: Redacted,
}

impl CookieCodec {
    pub fn new(secret: Redacted) -> Self {
        Self { secret }
    }

    pub fn for_secret(secret: impl Into<String>) -> Self {
        Self::new(Redacted::new(secret))
    }

    // HMAC takes a key of any length, so `None` is unreachable; both callers fail closed on it.
    fn signature(&self, id: &str) -> Option<String> {
        let mut mac =
            <Hmac<Sha256> as KeyInit>::new_from_slice(self.secret.expose().as_bytes()).ok()?;
        mac.update(id.as_bytes());
        Some(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }

    pub fn sign(&self, id: &str) -> String {
        format!("{id}.{}", self.signature(id).unwrap_or_default())
    }

    /// The id a sealed value carries, if its signature is this secret's.
    pub fn verify(&self, raw: &str) -> Option<String> {
        let dot = raw.rfind('.').filter(|&dot| dot > 0)?;
        let (id, signature) = (&raw[..dot], &raw[dot + 1..]);
        let expected = self.signature(id)?;
        let matches = signature.len() == expected.len()
            && bool::from(signature.as_bytes().ct_eq(expected.as_bytes()));
        matches.then(|| id.to_owned())
    }
}
