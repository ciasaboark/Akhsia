use blake3::Hasher;

/// Compute BLAKE3-256 hash of the given bytes.
pub fn blake3_hash(data: &[u8]) -> [u8; 32] {
    let mut hasher = Hasher::new();
    hasher.update(data);
    let result = hasher.finalize();
    result.into()
}
