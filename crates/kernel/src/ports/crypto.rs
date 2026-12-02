use uuid::Uuid;

/// Randomness, read by a use case and passed into the pure domain. Digests are not randomness
/// and are computed directly.
pub trait Crypto: Send + Sync + 'static {
    fn random_bytes(&self, size: usize) -> Vec<u8>;

    /// A v4 UUID over sixteen of [`Crypto::random_bytes`], version and variant bits set.
    fn random_uuid_v4(&self) -> Uuid {
        let mut bytes = [0u8; 16];
        for (slot, byte) in bytes.iter_mut().zip(self.random_bytes(16)) {
            *slot = byte;
        }
        uuid::Builder::from_random_bytes(bytes).into_uuid()
    }
}
