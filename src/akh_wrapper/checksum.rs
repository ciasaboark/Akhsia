use crate::akh_wrapper::hash::blake3_hash;

/// Encode a ShardChecksumEntryV1 to exactly 64 bytes.
pub fn encode_checksum_entry_v1(entry: &crate::akh_wrapper::ShardChecksumEntryV1) -> [u8; 64] {
    let mut bytes = [0u8; 64];
    let mut offset = 0;

    // group_index: u64 (LE)
    bytes[offset..offset + 8].copy_from_slice(&entry.group_index.to_le_bytes());
    offset += 8;

    // shard_index: u16 (LE)
    bytes[offset..offset + 2].copy_from_slice(&entry.shard_index.to_le_bytes());
    offset += 2;

    // shard_role: u8
    bytes[offset] = entry.shard_role;
    offset += 1;

    // reserved0: u8 (must be zero)
    bytes[offset] = entry.reserved0;
    offset += 1;

    // shard_offset: u64 (LE)
    bytes[offset..offset + 8].copy_from_slice(&entry.shard_offset.to_le_bytes());
    offset += 8;

    // shard_length: u32 (LE)
    bytes[offset..offset + 4].copy_from_slice(&entry.shard_length.to_le_bytes());
    offset += 4;

    // checksum: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&entry.checksum);
    offset += 32;

    // reserved1: [u8; 8] (must be zero)
    bytes[offset..offset + 8].copy_from_slice(&entry.reserved1);

    bytes
}

/// Compute the BLAKE3 checksum used for a shard entry.
pub fn shard_checksum(bytes: &[u8]) -> [u8; 32] {
    blake3_hash(bytes)
}

/// Decode a ShardChecksumEntryV1 from exactly 64 bytes.
pub fn decode_checksum_entry_v1(
    bytes: &[u8; 64],
) -> Result<crate::akh_wrapper::ShardChecksumEntryV1, crate::akh_wrapper::WrapperError> {
    if bytes.len() != 64 {
        return Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable);
    }

    let mut offset = 0;

    // group_index: u64 (LE)
    let group_index = u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]);
    offset += 8;

    // shard_index: u16 (LE)
    let shard_index = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
    offset += 2;

    // shard_role: u8
    let shard_role = bytes[offset];
    offset += 1;

    // reserved0: u8 (must be zero)
    let reserved0 = bytes[offset];
    if reserved0 != 0 {
        return Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable);
    }
    offset += 1;

    // shard_offset: u64 (LE)
    let shard_offset = u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]);
    offset += 8;

    // shard_length: u32 (LE)
    let shard_length = u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]);
    offset += 4;

    // checksum: [u8; 32]
    let checksum = [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
        bytes[offset + 8],
        bytes[offset + 9],
        bytes[offset + 10],
        bytes[offset + 11],
        bytes[offset + 12],
        bytes[offset + 13],
        bytes[offset + 14],
        bytes[offset + 15],
        bytes[offset + 16],
        bytes[offset + 17],
        bytes[offset + 18],
        bytes[offset + 19],
        bytes[offset + 20],
        bytes[offset + 21],
        bytes[offset + 22],
        bytes[offset + 23],
        bytes[offset + 24],
        bytes[offset + 25],
        bytes[offset + 26],
        bytes[offset + 27],
        bytes[offset + 28],
        bytes[offset + 29],
        bytes[offset + 30],
        bytes[offset + 31],
    ];
    offset += 32;

    // reserved1: [u8; 8] (must be zero)
    let reserved1 = [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ];
    if reserved1 != [0, 0, 0, 0, 0, 0, 0, 0] {
        return Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable);
    }

    Ok(crate::akh_wrapper::ShardChecksumEntryV1 {
        group_index,
        shard_index,
        shard_role,
        reserved0,
        shard_offset,
        shard_length,
        checksum,
        reserved1,
    })
}

/// Encode a checksum table as contiguous bytes.
pub fn encode_checksum_table(entries: &[crate::akh_wrapper::ShardChecksumEntryV1]) -> Vec<u8> {
    let total_size = entries.len() * 64;
    let mut bytes = Vec::with_capacity(total_size);

    for entry in entries {
        let entry_bytes = encode_checksum_entry_v1(entry);
        bytes.extend_from_slice(&entry_bytes);
    }

    bytes
}

/// Build checksum entries for one recovery group.
pub fn build_checksum_entries_for_group(
    group_index: u64,
    data_shards: &[Vec<u8>],
    parity_shards: &[Vec<u8>],
    data_start_offset: u64,
    parity_start_offset: u64,
    shard_size: u32,
) -> Vec<crate::akh_wrapper::ShardChecksumEntryV1> {
    let mut entries = Vec::with_capacity(data_shards.len() + parity_shards.len());
    let shard_size = shard_size as u64;

    for (shard_index, shard) in data_shards.iter().enumerate() {
        let shard_offset = data_start_offset + shard_size * shard_index as u64;
        entries.push(crate::akh_wrapper::ShardChecksumEntryV1 {
            group_index,
            shard_index: shard_index as u16,
            shard_role: 0,
            reserved0: 0,
            shard_offset,
            shard_length: shard.len() as u32,
            checksum: shard_checksum(shard),
            reserved1: [0; 8],
        });
    }

    for (shard_index, shard) in parity_shards.iter().enumerate() {
        let shard_offset = parity_start_offset + shard_size * shard_index as u64;
        entries.push(crate::akh_wrapper::ShardChecksumEntryV1 {
            group_index,
            shard_index: shard_index as u16,
            shard_role: 1,
            reserved0: 0,
            shard_offset,
            shard_length: shard.len() as u32,
            checksum: shard_checksum(shard),
            reserved1: [0; 8],
        });
    }

    entries
}

/// Decode a checksum table from bytes.
pub fn decode_checksum_table(
    bytes: &[u8],
    expected_entry_count: usize,
) -> Result<Vec<crate::akh_wrapper::ShardChecksumEntryV1>, crate::akh_wrapper::WrapperError> {
    // Table length must be a multiple of 64 bytes
    if bytes.len() % 64 != 0 {
        return Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable);
    }

    // Entry count must match expected
    let actual_entry_count = bytes.len() / 64;
    if actual_entry_count != expected_entry_count {
        return Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable);
    }

    let mut entries = Vec::with_capacity(expected_entry_count);
    let mut offset = 0;

    for _ in 0..expected_entry_count {
        let entry_bytes: [u8; 64] = [
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
            bytes[offset + 8],
            bytes[offset + 9],
            bytes[offset + 10],
            bytes[offset + 11],
            bytes[offset + 12],
            bytes[offset + 13],
            bytes[offset + 14],
            bytes[offset + 15],
            bytes[offset + 16],
            bytes[offset + 17],
            bytes[offset + 18],
            bytes[offset + 19],
            bytes[offset + 20],
            bytes[offset + 21],
            bytes[offset + 22],
            bytes[offset + 23],
            bytes[offset + 24],
            bytes[offset + 25],
            bytes[offset + 26],
            bytes[offset + 27],
            bytes[offset + 28],
            bytes[offset + 29],
            bytes[offset + 30],
            bytes[offset + 31],
            bytes[offset + 32],
            bytes[offset + 33],
            bytes[offset + 34],
            bytes[offset + 35],
            bytes[offset + 36],
            bytes[offset + 37],
            bytes[offset + 38],
            bytes[offset + 39],
            bytes[offset + 40],
            bytes[offset + 41],
            bytes[offset + 42],
            bytes[offset + 43],
            bytes[offset + 44],
            bytes[offset + 45],
            bytes[offset + 46],
            bytes[offset + 47],
            bytes[offset + 48],
            bytes[offset + 49],
            bytes[offset + 50],
            bytes[offset + 51],
            bytes[offset + 52],
            bytes[offset + 53],
            bytes[offset + 54],
            bytes[offset + 55],
            bytes[offset + 56],
            bytes[offset + 57],
            bytes[offset + 58],
            bytes[offset + 59],
            bytes[offset + 60],
            bytes[offset + 61],
            bytes[offset + 62],
            bytes[offset + 63],
        ];
        entries.push(decode_checksum_entry_v1(&entry_bytes)?);
        offset += 64;
    }

    Ok(entries)
}

/// File layout for v1, representing all region offsets and sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V1FileLayout {
    /// Offset of header recovery block (immediately after header)
    pub header_recovery_offset: u64,
    /// Offset of payload region (next 4 KiB boundary after header recovery)
    pub payload_offset: u64,
    /// Number of recovery groups stored in the file.
    pub recovery_group_count: u64,
    /// Physical byte length of the padded data-shard region.
    pub payload_region_length: u64,
    /// Offset of primary checksum table (after payload)
    pub checksum_table_primary_offset: u64,
    /// Length of the primary checksum table.
    pub checksum_table_primary_length: u64,
    /// Offset of parity region (after primary checksum table)
    pub parity_offset: u64,
    /// Length of the parity region.
    pub parity_length: u64,
    /// Offset of backup checksum table (after parity)
    pub checksum_table_backup_offset: u64,
    /// Length of the backup checksum table.
    pub checksum_table_backup_length: u64,
    /// Offset of footer (at end of file)
    pub footer_offset: u64,
    /// Total file size
    pub file_size: u64,
}

impl V1FileLayout {
    /// Returns the byte range covered by the payload region in the file.
    pub fn payload_range(&self) -> std::ops::Range<usize> {
        let start = self.payload_offset as usize;
        let end = start
            .checked_add(self.payload_region_length as usize)
            .expect("v1 payload range overflow");
        start..end
    }

    /// Returns the byte range covered by the primary checksum-table copy.
    pub fn primary_checksum_range(&self) -> std::ops::Range<usize> {
        let start = self.checksum_table_primary_offset as usize;
        let end = start
            .checked_add(self.checksum_table_primary_length as usize)
            .expect("v1 checksum range overflow");
        start..end
    }

    /// Returns the byte range covered by the backup checksum-table copy.
    pub fn backup_checksum_range(&self) -> std::ops::Range<usize> {
        let start = self.checksum_table_backup_offset as usize;
        let end = start
            .checked_add(self.checksum_table_backup_length as usize)
            .expect("v1 checksum range overflow");
        start..end
    }

    /// Returns the byte range covered by the parity region.
    pub fn parity_range(&self) -> std::ops::Range<usize> {
        let start = self.parity_offset as usize;
        let end = start
            .checked_add(self.parity_length as usize)
            .expect("v1 parity range overflow");
        start..end
    }
}

/// Rounds a value up to the next multiple of `alignment`.
pub fn align_up(value: u64, alignment: u64) -> u64 {
    if alignment == 0 {
        return value;
    }

    let remainder = value % alignment;
    if remainder == 0 {
        value
    } else {
        value
            .checked_add(alignment - remainder)
            .expect("v1 layout alignment overflow")
    }
}

/// Returns the number of recovery groups needed to store the payload.
pub fn compute_recovery_group_count(data_shards: u16, shard_size: u32, payload_length: u64) -> u64 {
    if data_shards == 0 || shard_size == 0 || payload_length == 0 {
        return 0;
    }

    let group_payload_capacity = (data_shards as u64)
        .checked_mul(shard_size as u64)
        .expect("v1 layout group capacity overflow");

    payload_length.div_ceil(group_payload_capacity)
}

/// Returns the physical byte length occupied by the padded data-shard region.
pub fn compute_payload_region_length(
    data_shards: u16,
    shard_size: u32,
    recovery_group_count: u64,
) -> u64 {
    (data_shards as u64)
        .checked_mul(shard_size as u64)
        .and_then(|value| value.checked_mul(recovery_group_count))
        .expect("v1 payload region overflow")
}

/// Returns the number of checksum entries stored in one checksum-table copy.
pub fn compute_checksum_entry_count(
    data_shards: u16,
    parity_shards: u16,
    recovery_group_count: u64,
) -> usize {
    (data_shards as u64 + parity_shards as u64)
        .checked_mul(recovery_group_count)
        .expect("v1 checksum table entry count overflow") as usize
}

/// Returns the length of one checksum-table copy in bytes.
pub fn compute_checksum_table_length(
    data_shards: u16,
    parity_shards: u16,
    recovery_group_count: u64,
) -> u64 {
    (compute_checksum_entry_count(data_shards, parity_shards, recovery_group_count) as u64)
        .checked_mul(crate::akh_wrapper::AKH_V1_CHECKSUM_ENTRY_SIZE as u64)
        .expect("v1 checksum table length overflow")
}

/// Returns the length of the parity region in bytes.
pub fn compute_parity_region_length(
    parity_shards: u16,
    shard_size: u32,
    recovery_group_count: u64,
) -> u64 {
    (parity_shards as u64)
        .checked_mul(shard_size as u64)
        .and_then(|value| value.checked_mul(recovery_group_count))
        .expect("v1 parity region overflow")
}

/// Calculate the deterministic v1 file layout based on recover
/// configuration and payload size.
pub fn calculate_v1_file_layout(
    data_shards: u16,
    parity_shards: u16,
    shard_size: u32,
    payload_length: u64,
) -> V1FileLayout {
    let recovery_group_count =
        compute_recovery_group_count(data_shards, shard_size, payload_length);

    // 256-byte header starts at offset 0
    // Header recovery block immediately follows (256 bytes)
    let header_recovery_offset = 256u64;

    // Payload starts at next 4 KiB boundary after header recovery
    let header_recovery_end = header_recovery_offset
        .checked_add(256)
        .expect("v1 layout header recovery overflow");
    let payload_offset = ((header_recovery_end + 4095) / 4096) * 4096;

    // Calculate region lengths from the padded data-shard layout.
    let payload_region_length =
        compute_payload_region_length(data_shards, shard_size, recovery_group_count);
    let checksum_table_size =
        compute_checksum_table_length(data_shards, parity_shards, recovery_group_count);
    let parity_length =
        compute_parity_region_length(parity_shards, shard_size, recovery_group_count);

    // Primary checksum table follows the padded data region.
    let checksum_table_primary_offset = align_up(
        payload_offset
            .checked_add(payload_region_length)
            .expect("v1 primary checksum offset overflow"),
        4096,
    );

    // Parity region follows the primary checksum table.
    let parity_offset = checksum_table_primary_offset
        .checked_add(checksum_table_size)
        .expect("v1 parity offset overflow");

    // Backup checksum table follows parity.
    let checksum_table_backup_offset = parity_offset
        .checked_add(parity_length)
        .expect("v1 backup checksum offset overflow");

    // Footer at end of file (192 bytes)
    let footer_offset = checksum_table_backup_offset
        .checked_add(checksum_table_size)
        .expect("v1 footer offset overflow");
    let file_size = footer_offset
        .checked_add(192)
        .expect("v1 file size overflow");

    V1FileLayout {
        header_recovery_offset,
        payload_offset,
        recovery_group_count,
        payload_region_length,
        checksum_table_primary_offset,
        checksum_table_primary_length: checksum_table_size,
        parity_offset,
        parity_length,
        checksum_table_backup_offset,
        checksum_table_backup_length: checksum_table_size,
        footer_offset,
        file_size,
    }
}

#[cfg(test)]
mod checksum_tests {
    use super::*;

    #[test]
    fn checksum_entry_v1_serializes_to_exact_64_bytes() {
        let entry = crate::akh_wrapper::ShardChecksumEntryV1 {
            group_index: 0,
            shard_index: 5,
            shard_role: 0,
            reserved0: 0,
            shard_offset: 0x1000,
            shard_length: 4096,
            checksum: [0xAA; 32],
            reserved1: [0; 8],
        };

        let bytes = encode_checksum_entry_v1(&entry);
        assert_eq!(
            bytes.len(),
            64,
            "Entry should serialize to exactly 64 bytes"
        );

        // Verify the magic layout positions
        assert_eq!(&bytes[8..10], &5u16.to_le_bytes()); // shard_index
        assert_eq!(bytes[10], 0); // shard_role
        assert_eq!(&bytes[12..20], &0x1000u64.to_le_bytes()); // shard_offset
    }

    #[test]
    fn checksum_entry_v1_roundtrips_without_data_loss() {
        let original = crate::akh_wrapper::ShardChecksumEntryV1 {
            group_index: 0,
            shard_index: 5,
            shard_role: 0,
            reserved0: 0,
            shard_offset: 0x1000,
            shard_length: 4096,
            checksum: [0xAA; 32],
            reserved1: [0; 8],
        };

        let bytes = encode_checksum_entry_v1(&original);
        let decoded = decode_checksum_entry_v1(&bytes).expect("Decoding should succeed");

        assert_eq!(decoded.group_index, original.group_index);
        assert_eq!(decoded.shard_index, original.shard_index);
        assert_eq!(decoded.shard_role, original.shard_role);
        assert_eq!(decoded.shard_offset, original.shard_offset);
        assert_eq!(decoded.shard_length, original.shard_length);
        assert_eq!(decoded.checksum, original.checksum);
    }

    #[test]
    fn checksum_table_length_matches_entry_count() {
        let entries = vec![
            crate::akh_wrapper::ShardChecksumEntryV1 {
                group_index: 0,
                shard_index: 0,
                shard_role: 0,
                reserved0: 0,
                shard_offset: 0,
                shard_length: 0,
                checksum: [0; 32],
                reserved1: [0; 8],
            };
            3
        ];

        // Should encode successfully
        let bytes = encode_checksum_table(&entries);
        assert_eq!(bytes.len(), 192); // 3 * 64

        // Should decode successfully
        let decoded = decode_checksum_table(&bytes, 3).expect("Decoding should succeed");
        assert_eq!(decoded.len(), 3);
    }

    #[test]
    fn checksum_table_rejects_invalid_length() {
        // Not a multiple of 64
        let bad_bytes = vec![0u8; 100];

        let result = decode_checksum_table(&bad_bytes, 2);
        assert_eq!(
            result,
            Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable)
        );
    }

    #[test]
    fn checksum_table_rejects_wrong_entry_count() {
        let entries = vec![
            crate::akh_wrapper::ShardChecksumEntryV1 {
                group_index: 0,
                shard_index: 0,
                shard_role: 0,
                reserved0: 0,
                shard_offset: 0,
                shard_length: 0,
                checksum: [0; 32],
                reserved1: [0; 8],
            };
            3
        ];

        let bytes = encode_checksum_table(&entries);

        // Request wrong entry count
        let result = decode_checksum_table(&bytes, 5);
        assert_eq!(
            result,
            Err(crate::akh_wrapper::WrapperError::InvalidChecksumTable)
        );
    }

    #[test]
    fn checksum_table_primary_and_backup_are_identical() {
        let entries = vec![
            crate::akh_wrapper::ShardChecksumEntryV1 {
                group_index: 0,
                shard_index: 0,
                shard_role: 0,
                reserved0: 0,
                shard_offset: 0,
                shard_length: 0,
                checksum: [0xAA; 32],
                reserved1: [0; 8],
            };
            3
        ];

        let primary = encode_checksum_table(&entries);
        let backup = encode_checksum_table(&entries);

        assert_eq!(
            primary, backup,
            "Primary and backup tables should be identical"
        );
    }

    #[test]
    fn file_layout_helpers_place_regions_at_expected_offsets() {
        let layout = calculate_v1_file_layout(20, 2, 4096, 1024);

        // Header at offset 0
        // Header recovery at offset 256
        assert_eq!(layout.header_recovery_offset, 256);

        // Payload at next 4 KiB boundary after header recovery
        assert_eq!(layout.payload_offset, 4096);

        // A single 20x4096 data region should be reserved for the first group.
        assert_eq!(layout.payload_region_length, 20 * 4096);
        assert_eq!(layout.payload_range(), 4096..4096 + 20 * 4096);

        // The checksum tables should mirror one another exactly.
        let primary_range = layout.primary_checksum_range();
        let backup_range = layout.backup_checksum_range();
        assert_eq!(
            primary_range.len(),
            backup_range.len(),
            "Primary and backup checksum tables should have the same size."
        );
        assert!(
            backup_range.start > primary_range.start,
            "The backup checksum table should be placed after the primary copy."
        );
        assert_eq!(
            layout.checksum_table_primary_length,
            layout.checksum_table_backup_length
        );

        // The parity region should be sized to one full recovery group.
        assert_eq!(layout.parity_range().len(), 2 * 4096);

        // Footer at end (192 bytes)
        assert_eq!(layout.footer_offset, layout.file_size - 192);
    }
}
