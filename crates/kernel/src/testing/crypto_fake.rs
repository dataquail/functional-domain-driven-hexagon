use std::sync::atomic::{AtomicU64, Ordering};

use crate::ports::Crypto;

const COUNTER_BYTES: usize = 4;

/// Each `random_bytes` call answers the next counter value, little-endian, repeated across the
/// buffer: every prefix of four or more bytes is unique per call, so ids stay unique and
/// repeatable across runs.
#[derive(Default)]
pub struct CryptoFake {
    counter: AtomicU64,
}

impl CryptoFake {
    pub fn new() -> Self {
        Self::default()
    }
}

fn counter_bytes(size: usize, counter: u64) -> Vec<u8> {
    let le = counter.to_le_bytes();
    le.iter()
        .take(COUNTER_BYTES)
        .copied()
        .cycle()
        .take(size)
        .collect()
}

impl Crypto for CryptoFake {
    fn random_bytes(&self, size: usize) -> Vec<u8> {
        let counter = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        counter_bytes(size, counter)
    }
}
