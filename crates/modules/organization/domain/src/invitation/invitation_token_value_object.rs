const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The bytes an invitation token is drawn from; the command reads them from `Crypto`.
pub const TOKEN_BYTES: usize = 32;

/// The bearer secret an invitee presents: random bytes as unpadded base64url, so it travels in a
/// URL path unescaped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitationTokenValueObject(String);

impl InvitationTokenValueObject {
    pub fn from_random_bytes(bytes: &[u8]) -> Self {
        let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let group = chunk.iter().enumerate().fold(0u32, |acc, (index, byte)| {
                acc | u32::from(*byte) << (16 - 8 * index)
            });
            for sextet in 0..=chunk.len() {
                let index = (group >> (18 - 6 * sextet)) & 0x3f;
                if let Some(&symbol) = ALPHABET.get(index as usize) {
                    encoded.push(char::from(symbol));
                }
            }
        }
        Self(encoded)
    }

    pub fn into_string(self) -> String {
        self.0
    }
}
