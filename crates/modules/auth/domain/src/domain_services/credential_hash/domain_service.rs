use sha2::{Digest, Sha256};

/// The unsalted SHA-256 hex digest a bearer credential is stored and looked up by. Mint and the
/// per-request lookup must agree, so both call this.
pub fn credential_hash(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
