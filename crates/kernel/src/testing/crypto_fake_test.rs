use pretty_assertions::{assert_eq, assert_ne};

use crate::ports::Crypto;
use crate::testing::CryptoFake;

#[test]
fn mints_distinct_ids_and_a_counter_in_the_leading_bytes() {
    let crypto = CryptoFake::new();
    let first = crypto.random_uuid_v4();
    let second = crypto.random_uuid_v4();

    assert_ne!(first, second);
    assert_eq!(first.get_version_num(), 4);
    assert_eq!(crypto.random_bytes(2), vec![3, 0]);
}

#[test]
fn repeats_the_counter_across_a_longer_buffer() {
    let crypto = CryptoFake::new();
    assert_eq!(crypto.random_bytes(6), vec![1, 0, 0, 0, 1, 0]);
}
