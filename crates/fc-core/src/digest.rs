//! Stable content digests: FNV-1a (64-bit) over a value's JSON, written as
//! 16 hex digits. Unlike `std`'s hasher they don't change between runs or
//! Rust versions, so they can name cached files on disk (§9.4).

use serde::Serialize;

/// The digest of `value`'s JSON.
pub fn digest<T: Serialize + ?Sized>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("a model value serialises");
    format!("{:016x}", fnv1a64(&bytes))
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_fnv1a_and_follows_the_content() {
        // FNV-1a test vectors.
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(digest(&[1, 2]), digest(&[1, 2]));
        assert_ne!(digest(&[1, 2]), digest(&[2, 1]));
        assert_eq!(digest("x").len(), 16);
    }
}
