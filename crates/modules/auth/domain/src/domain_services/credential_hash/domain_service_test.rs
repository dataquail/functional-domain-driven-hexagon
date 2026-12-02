use pretty_assertions::{assert_eq, assert_ne};

use super::domain_service::credential_hash;

#[test]
fn hashes_deterministically_and_differs_across_inputs() {
    assert_eq!(credential_hash("pat_a_b"), credential_hash("pat_a_b"));
    assert_ne!(credential_hash("pat_a_b"), credential_hash("pat_a_c"));
    assert_eq!(credential_hash("anything").len(), 64);
}

#[test]
fn is_the_sha256_hex_digest() {
    assert_eq!(
        credential_hash("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
