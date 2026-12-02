use kernel::ports::Crypto;
use rand::Rng;

/// Randomness from the thread-local CSPRNG, seeded from the operating system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCrypto;

impl Crypto for SystemCrypto {
    fn random_bytes(&self, size: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; size];
        rand::rng().fill_bytes(&mut bytes);
        bytes
    }
}
