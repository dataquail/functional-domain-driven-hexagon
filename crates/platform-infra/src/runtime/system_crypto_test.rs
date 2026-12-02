use kernel::ports::Crypto;
use uuid::{Variant, Version};

use crate::runtime::SystemCrypto;

#[test]
fn answers_as_many_bytes_as_asked_and_different_bytes_each_call() {
    let first = SystemCrypto.random_bytes(32);
    let second = SystemCrypto.random_bytes(32);

    assert_eq!(first.len(), 32);
    assert_ne!(first, second);
}

#[test]
fn mints_version_4_uuids() {
    let id = SystemCrypto.random_uuid_v4();

    assert_eq!(id.get_version(), Some(Version::Random));
    assert_eq!(id.get_variant(), Variant::RFC4122);
    assert_ne!(id, SystemCrypto.random_uuid_v4());
}
