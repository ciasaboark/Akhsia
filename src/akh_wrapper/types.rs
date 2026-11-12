/// V1 wrapper magic bytes for header.
pub const AKH_V1_HEADER_MAGIC: [u8; 8] = *b"AKHWRAP1";

/// V1 wrapper magic bytes for footer.
pub const AKH_V1_FOOTER_MAGIC: [u8; 8] = *b"AKHENDV1";

/// V1 wrapper format version.
pub const AKH_V1_WRAPPER_VERSION: u16 = 1;

/// V1 header size in bytes.
pub const AKH_V1_HEADER_SIZE: u16 = 256;

/// V1 footer size in bytes.
pub const AKH_V1_FOOTER_SIZE: u16 = 192;

/// V1 header recovery block size in bytes.
pub const AKH_V1_HEADER_RECOVERY_BLOCK_SIZE: u16 = 256;

/// V1 checksum entry size in bytes.
pub const AKH_V1_CHECKSUM_ENTRY_SIZE: u16 = 64;

/// Header flag bit 0: the file is a template. When it is clear the file is a report.
pub const AKH_FLAG_TEMPLATE: u32 = 1 << 0;

/// The header flag bits this version understands. Other bits are ignored, and reported once on
/// stderr when a file is read.
pub const AKH_KNOWN_FLAGS: u32 = AKH_FLAG_TEMPLATE;

/// Recovery configuration for v1 wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryConfigV1 {
    /// Number of data shards per recovery group.
    pub data_shards: u16,
    /// Number of parity shards per recovery group.
    pub parity_shards: u16,
    /// Size of each shard in bytes.
    pub shard_size: u32,
}

impl Default for RecoveryConfigV1 {
    fn default() -> Self {
        Self {
            data_shards: 20,
            parity_shards: 2,
            shard_size: 4096,
        }
    }
}

/// akh v1 header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AkhHeaderV1 {
    pub magic: [u8; 8],
    pub wrapper_version: u16,
    pub header_size: u16,
    pub flags: u32,
    pub payload_offset: u64,
    pub payload_length: u64,
    pub header_recovery_offset: u64,
    pub header_recovery_length: u64,
    pub checksum_table_primary_offset: u64,
    pub checksum_table_primary_length: u64,
    pub checksum_table_backup_offset: u64,
    pub checksum_table_backup_length: u64,
    pub recovery_offset: u64,
    pub recovery_length: u64,
    pub footer_offset: u64,
    pub checksum_type: u16,
    pub recovery_type: u16,
    pub data_shards: u16,
    pub parity_shards: u16,
    pub shard_size: u32,
    pub recovery_group_count: u64,
    pub payload_hash: [u8; 32],
    pub checksum_table_hash: [u8; 32],
    pub header_recovery_hash: [u8; 32],
    pub header_hash: [u8; 32],
    pub reserved: [u8; 4],
}

/// akh v1 footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AkhFooterV1 {
    pub magic: [u8; 8],
    pub wrapper_version: u16,
    pub footer_size: u16,
    pub file_length: u64,
    pub payload_hash: [u8; 32],
    pub checksum_table_hash: [u8; 32],
    pub header_hash: [u8; 32],
    pub header_recovery_hash: [u8; 32],
    pub footer_hash: [u8; 32],
    pub reserved: [u8; 12],
}

/// akh v1 checksum entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardChecksumEntryV1 {
    pub group_index: u64,
    pub shard_index: u16,
    pub shard_role: u8,
    pub reserved0: u8,
    pub shard_offset: u64,
    pub shard_length: u32,
    pub checksum: [u8; 32],
    pub reserved1: [u8; 8],
}

/// Status of a read operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadStatus {
    /// No recovery was needed.
    Clean,
    /// Recovery was successful.
    Recovered,
    /// Partial recovery, but payload hash mismatch.
    PartiallyRecovered,
    /// Read failed.
    Failed,
}

/// Result of wrapped read operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedReadResult {
    pub payload: Vec<u8>,
    pub status: ReadStatus,
    pub repaired_groups: Vec<u64>,
    pub repaired_shards: Vec<(u64, u16)>,
    pub warnings: Vec<String>,
    /// The header flags of the file, all bits as written. A file that is not wrapped has none.
    pub flags: u32,
}

/// V1 header recovery block.
pub type AkhHeaderRecoveryBlockV1 = [u8; 256];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapper_constants_match_v1_wire_format() {
        /*
         * Verify that the magic bytes, version, and fixed sizes match the wire
         * format specification.
         */
        assert_eq!(
            AKH_V1_HEADER_MAGIC, *b"AKHWRAP1",
            "Header magic should match spec."
        );
        assert_eq!(
            AKH_V1_FOOTER_MAGIC, *b"AKHENDV1",
            "Footer magic should match spec."
        );
        assert_eq!(
            AKH_V1_WRAPPER_VERSION, 1,
            "Wrapper version should be 1 in v1."
        );
        assert_eq!(AKH_V1_HEADER_SIZE, 256, "Header size should be 256 bytes.");
        assert_eq!(AKH_V1_FOOTER_SIZE, 192, "Footer size should be 192 bytes.");
        assert_eq!(
            AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, 256,
            "Header recovery block size should be 256 bytes."
        );
        assert_eq!(
            AKH_V1_CHECKSUM_ENTRY_SIZE, 64,
            "Checksum entry size should be 64 bytes."
        );
    }

    #[test]
    fn wrapper_public_types_expose_expected_fields() {
        /*
         * Verify that the wrapper moduleexports the named types and that the
         * fields listed in the universal spec are present.
         */

        /* Check RecoveryConfigV1 */
        let config = RecoveryConfigV1::default();
        assert_eq!(config.data_shards, 20, "Default data_shards should be 20.");
        assert_eq!(
            config.parity_shards, 2,
            "Default parity_shards should be 2."
        );
        assert_eq!(
            config.shard_size, 4096,
            "Default shard_size should be 4096."
        );

        /* Check AkhHeaderV1 */
        let header = AkhHeaderV1 {
            magic: [0; 8],
            wrapper_version: 0,
            header_size: 0,
            flags: 0,
            payload_offset: 0,
            payload_length: 0,
            header_recovery_offset: 0,
            header_recovery_length: 0,
            checksum_table_primary_offset: 0,
            checksum_table_primary_length: 0,
            checksum_table_backup_offset: 0,
            checksum_table_backup_length: 0,
            recovery_offset: 0,
            recovery_length: 0,
            footer_offset: 0,
            checksum_type: 0,
            recovery_type: 0,
            data_shards: 0,
            parity_shards: 0,
            shard_size: 0,
            recovery_group_count: 0,
            payload_hash: [0; 32],
            checksum_table_hash: [0; 32],
            header_recovery_hash: [0; 32],
            header_hash: [0; 32],
            reserved: [0; 4],
        };
        assert_eq!(header.magic, [0; 8], "Header magic field exists.");
        assert_eq!(
            header.wrapper_version, 0,
            "Header wrapper_version field exists."
        );
        assert_eq!(header.header_size, 0, "Header header_size field exists.");

        /* Check AkhFooterV1 */
        let footer = AkhFooterV1 {
            magic: [0; 8],
            wrapper_version: 0,
            footer_size: 0,
            file_length: 0,
            payload_hash: [0; 32],
            checksum_table_hash: [0; 32],
            header_hash: [0; 32],
            header_recovery_hash: [0; 32],
            footer_hash: [0; 32],
            reserved: [0; 12],
        };
        assert_eq!(footer.magic, [0; 8], "Footer magic field exists.");
        assert_eq!(
            footer.wrapper_version, 0,
            "Footer wrapper_version field exists."
        );

        /* Check ShardChecksumEntryV1 */
        let entry = ShardChecksumEntryV1 {
            group_index: 0,
            shard_index: 0,
            shard_role: 0,
            reserved0: 0,
            shard_offset: 0,
            shard_length: 0,
            checksum: [0; 32],
            reserved1: [0; 8],
        };
        assert_eq!(
            entry.group_index, 0,
            "Checksum entry group_index field exists."
        );
        assert_eq!(
            entry.shard_index, 0,
            "Checksum entry shard_index field exists."
        );

        /* Check ReadStatus */
        let _ = ReadStatus::Clean;
        let _ = ReadStatus::Recovered;
        let _ = ReadStatus::PartiallyRecovered;
        let _ = ReadStatus::Failed;

        /* Check WrappedReadResult */
        let result = WrappedReadResult {
            payload: Vec::new(),
            status: ReadStatus::Clean,
            repaired_groups: Vec::new(),
            repaired_shards: Vec::new(),
            warnings: Vec::new(),
            flags: 0,
        };
        assert!(result.payload.is_empty(), "Result payload field exists.");
        assert_eq!(
            result.status,
            ReadStatus::Clean,
            "Result status field exists."
        );

        /* Check AkhHeaderRecoveryBlockV1 type alias */
        let _block: AkhHeaderRecoveryBlockV1 = [0; 256];
    }

    #[test]
    fn wrapper_error_variants_are_distinct() {
        /*
         * Verify that the WrapperError enum includes the named variants and
         * that they are distinguishable by pattern matching.
         */
        let not_wrapped = crate::akh_wrapper::WrapperError::NotWrapped;
        let unsupported = crate::akh_wrapper::WrapperError::UnsupportedVersion(2);
        let invalid_header = crate::akh_wrapper::WrapperError::InvalidHeader;
        let invalid_header_recovery = crate::akh_wrapper::WrapperError::InvalidHeaderRecoveryBlock;
        let invalid_footer = crate::akh_wrapper::WrapperError::InvalidFooter;
        let invalid_checksum = crate::akh_wrapper::WrapperError::InvalidChecksumTable;
        let corrupt_recoverable = crate::akh_wrapper::WrapperError::CorruptButRecoverable;
        let corrupt_beyond = crate::akh_wrapper::WrapperError::CorruptBeyondRecovery;
        let payload_too_large = crate::akh_wrapper::WrapperError::PayloadTooLarge;
        let hash_mismatch = crate::akh_wrapper::WrapperError::PayloadHashMismatch;
        let decode_failed = crate::akh_wrapper::WrapperError::PayloadDecodeFailed;
        let io_error = crate::akh_wrapper::WrapperError::Io;

        /* Pattern match to verify variants exist */
        match not_wrapped {
            crate::akh_wrapper::WrapperError::NotWrapped => {}
            _ => panic!("NotWrapped variant did not match"),
        }
        match unsupported {
            crate::akh_wrapper::WrapperError::UnsupportedVersion(v) if v == 2 => {}
            _ => panic!("UnsupportedVersion variant did not match"),
        }
        match invalid_header {
            crate::akh_wrapper::WrapperError::InvalidHeader => {}
            _ => panic!("InvalidHeader variant did not match"),
        }
        match invalid_header_recovery {
            crate::akh_wrapper::WrapperError::InvalidHeaderRecoveryBlock => {}
            _ => panic!("InvalidHeaderRecoveryBlock variant did not match"),
        }
        match invalid_footer {
            crate::akh_wrapper::WrapperError::InvalidFooter => {}
            _ => panic!("InvalidFooter variant did not match"),
        }
        match invalid_checksum {
            crate::akh_wrapper::WrapperError::InvalidChecksumTable => {}
            _ => panic!("InvalidChecksumTable variant did not match"),
        }
        match corrupt_recoverable {
            crate::akh_wrapper::WrapperError::CorruptButRecoverable => {}
            _ => panic!("CorruptButRecoverable variant did not match"),
        }
        match corrupt_beyond {
            crate::akh_wrapper::WrapperError::CorruptBeyondRecovery => {}
            _ => panic!("CorruptBeyondRecovery variant did not match"),
        }
        match payload_too_large {
            crate::akh_wrapper::WrapperError::PayloadTooLarge => {}
            _ => panic!("PayloadTooLarge variant did not match"),
        }
        match hash_mismatch {
            crate::akh_wrapper::WrapperError::PayloadHashMismatch => {}
            _ => panic!("PayloadHashMismatch variant did not match"),
        }
        match decode_failed {
            crate::akh_wrapper::WrapperError::PayloadDecodeFailed => {}
            _ => panic!("PayloadDecodeFailed variant did not match"),
        }
        match io_error {
            crate::akh_wrapper::WrapperError::Io => {}
            _ => panic!("Io variant did not match"),
        }
    }
}
