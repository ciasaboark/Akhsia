/// Error types for wrapper operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrapperError {
    /// The file is not an Akhsia wrapped file.
    NotWrapped,
    /// The wrapper version is not supported.
    UnsupportedVersion(u16),
    /// The header is invalid.
    InvalidHeader,
    /// The header recovery block is invalid.
    InvalidHeaderRecoveryBlock,
    /// The footer is invalid.
    InvalidFooter,
    /// The checksum table is invalid.
    InvalidChecksumTable,
    /// Corruption detected but potentially recoverable.
    CorruptButRecoverable,
    /// Corruption beyond recovery capability.
    CorruptBeyondRecovery,
    /// The payload exceeds the maximum allowed size.
    PayloadTooLarge,
    /// The final payload hash does not match.
    PayloadHashMismatch,
    /// The payload could not be decoded (e.g., invalid JSON).
    PayloadDecodeFailed,
    /// An I/O error occurred.
    Io,
}
