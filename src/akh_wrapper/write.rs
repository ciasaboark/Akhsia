use crate::akh_wrapper::{
    AKH_V1_FOOTER_MAGIC, AKH_V1_FOOTER_SIZE, AKH_V1_HEADER_MAGIC,
    AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, AKH_V1_HEADER_SIZE, AKH_V1_WRAPPER_VERSION, AkhFooterV1,
    AkhHeaderV1, RecoveryConfigV1, WrapperError, blake3_hash, build_checksum_entries_for_group,
    build_header_recovery_block, calculate_v1_file_layout, encode_checksum_table, encode_footer_v1,
    encode_header_v1, generate_parity_shards, hash_footer_v1, hash_header_v1,
    split_into_data_shards,
};

/// Write a payload as a v1 wrapped file with no header flags set: a report.
pub fn write_v1_akh(
    path: &std::path::Path,
    payload: &[u8],
    config: RecoveryConfigV1,
) -> Result<(), WrapperError> {
    write_v1_akh_with_flags(path, payload, config, 0)
}

/// Write a payload as a v1 wrapped file with the given header flags, such as `AKH_FLAG_TEMPLATE`.
pub fn write_v1_akh_with_flags(
    path: &std::path::Path,
    payload: &[u8],
    config: RecoveryConfigV1,
    flags: u32,
) -> Result<(), WrapperError> {
    // Enforce 100 MiB payload cap for v1
    const MAX_PAYLOAD_SIZE: u64 = 100 * 1024 * 1024;
    let payload_length = payload.len() as u64;
    if payload_length > MAX_PAYLOAD_SIZE {
        return Err(WrapperError::PayloadTooLarge);
    }

    // Calculate file layout using checked arithmetic
    let layout = calculate_v1_file_layout(
        config.data_shards,
        config.parity_shards,
        config.shard_size,
        payload_length,
    );

    // Create a file-sized buffer filled with zeros so that every region we do
    // not explicitly populate stays deterministic and easy to validate.
    let mut file_bytes = vec![0u8; layout.file_size as usize];

    let group_capacity = (config.data_shards as usize) * (config.shard_size as usize);
    let parity_group_length = (config.parity_shards as usize) * (config.shard_size as usize);
    let mut checksum_entries = Vec::new();

    for group_index in 0..layout.recovery_group_count as usize {
        let group_start = group_index * group_capacity;
        let group_end = (group_start + group_capacity).min(payload.len());
        let group_payload = if group_start < payload.len() {
            &payload[group_start..group_end]
        } else {
            &[]
        };

        let data_shards =
            split_into_data_shards(group_payload, config.data_shards, config.shard_size);
        let parity_shards = generate_parity_shards(&data_shards, config.parity_shards);

        let data_region_offset = layout.payload_offset as usize + group_index * group_capacity;
        let parity_region_offset =
            layout.parity_offset as usize + group_index * parity_group_length;

        for (shard_index, shard) in data_shards.iter().enumerate() {
            let shard_offset = data_region_offset + shard_index * config.shard_size as usize;
            file_bytes[shard_offset..shard_offset + shard.len()].copy_from_slice(shard);
        }

        for (shard_index, shard) in parity_shards.iter().enumerate() {
            let shard_offset = parity_region_offset + shard_index * config.shard_size as usize;
            file_bytes[shard_offset..shard_offset + shard.len()].copy_from_slice(shard);
        }

        checksum_entries.extend(build_checksum_entries_for_group(
            group_index as u64,
            &data_shards,
            &parity_shards,
            data_region_offset as u64,
            parity_region_offset as u64,
            config.shard_size,
        ));
    }

    let checksum_table_bytes = encode_checksum_table(&checksum_entries);
    let checksum_table_hash = blake3_hash(&checksum_table_bytes);
    let payload_hash = blake3_hash(payload);

    // Build the header in two passes so the recovery hash can be computed from a
    // stable header image without creating a circular dependency.
    let mut header = AkhHeaderV1 {
        magic: AKH_V1_HEADER_MAGIC,
        wrapper_version: AKH_V1_WRAPPER_VERSION,
        header_size: AKH_V1_HEADER_SIZE,
        flags,
        payload_offset: layout.payload_offset,
        payload_length,
        header_recovery_offset: layout.header_recovery_offset,
        header_recovery_length: AKH_V1_HEADER_RECOVERY_BLOCK_SIZE as u64,
        checksum_table_primary_offset: layout.checksum_table_primary_offset,
        checksum_table_primary_length: layout.checksum_table_primary_length,
        checksum_table_backup_offset: layout.checksum_table_backup_offset,
        checksum_table_backup_length: layout.checksum_table_backup_length,
        recovery_offset: layout.parity_offset,
        recovery_length: layout.parity_length,
        footer_offset: layout.footer_offset,
        checksum_type: 1,
        recovery_type: 2,
        data_shards: config.data_shards,
        parity_shards: config.parity_shards,
        shard_size: config.shard_size,
        recovery_group_count: layout.recovery_group_count,
        payload_hash,
        checksum_table_hash,
        header_recovery_hash: [0; 32],
        header_hash: [0; 32],
        reserved: [0; 4],
    };

    let header_recovery_image = {
        let mut header_copy = header.clone();
        header_copy.header_recovery_hash = [0; 32];
        header_copy.header_hash = [0; 32];
        encode_header_v1(&header_copy)
    };
    let header_recovery_block = build_header_recovery_block(&header_recovery_image);
    header.header_recovery_hash = blake3_hash(&header_recovery_block);
    header.header_hash = hash_header_v1(&header);

    let header_bytes = encode_header_v1(&header);
    file_bytes[0..256].copy_from_slice(&header_bytes);

    // Write the recovery block immediately after the header.  It is stored as
    // raw bytes so the reader can repair the header before decoding the rest of
    // the file.
    let header_recovery_offset = layout.header_recovery_offset as usize;
    file_bytes[header_recovery_offset..header_recovery_offset + header_recovery_block.len()]
        .copy_from_slice(&header_recovery_block);

    // The padded data shards and parity shards have already been written into
    // the corresponding regions above.  We now materialize the checksum tables,
    // which are duplicated so either copy can be used during recovery.
    let primary_checksum_offset = layout.checksum_table_primary_offset as usize;
    let checksum_table_end = primary_checksum_offset + checksum_table_bytes.len();
    file_bytes[primary_checksum_offset..checksum_table_end].copy_from_slice(&checksum_table_bytes);

    let backup_checksum_offset = layout.checksum_table_backup_offset as usize;
    let backup_checksum_end = backup_checksum_offset + checksum_table_bytes.len();
    file_bytes[backup_checksum_offset..backup_checksum_end].copy_from_slice(&checksum_table_bytes);

    let mut footer = AkhFooterV1 {
        magic: AKH_V1_FOOTER_MAGIC,
        wrapper_version: AKH_V1_WRAPPER_VERSION,
        footer_size: AKH_V1_FOOTER_SIZE,
        file_length: layout.file_size,
        payload_hash,
        checksum_table_hash,
        header_hash: header.header_hash,
        header_recovery_hash: header.header_recovery_hash,
        footer_hash: [0; 32],
        reserved: [0; 12],
    };
    footer.footer_hash = hash_footer_v1(&footer);

    let footer_bytes = encode_footer_v1(&footer);
    let footer_offset = layout.footer_offset as usize;
    file_bytes[footer_offset..footer_offset + 192].copy_from_slice(&footer_bytes);

    // Write to a temp file first for atomic replacement
    let tmp_path = path.with_extension("akh.tmp");

    std::fs::write(&tmp_path, &file_bytes).map_err(|_| WrapperError::Io)?;

    // Fsync the temp file
    if let Ok(file) = std::fs::File::open(&tmp_path) {
        let _ = file.sync_all();
    }

    // Atomically replace the target file
    std::fs::rename(&tmp_path, path).map_err(|_| WrapperError::Io)?;

    Ok(())
}

#[cfg(test)]
mod write_tests {
    use super::*;

    /// Isolates each report in the host's writable temporary directory so tests
    /// work on Windows and do not collide with concurrent test processes.
    fn temporary_report_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("akhsia-{name}-{}.akh", uuid::Uuid::new_v4()))
    }

    /// A successful save must populate the wrapper header. Do not skip these
    /// assertions when writing fails: that previously concealed invalid /tmp
    /// assumptions on Windows.
    #[test]
    fn save_report_writes_v1_wrapper_header() {
        let payload = b"test payload";
        let config = RecoveryConfigV1::default();
        let temp_path = temporary_report_path("header");

        let _ = std::fs::remove_file(&temp_path);

        write_v1_akh(&temp_path, &payload[..], config)
            .expect("Saving the header fixture should succeed.");

        {
            // Read back the file and check header
            let bytes = std::fs::read(&temp_path).expect("Failed to read saved file");
            assert_eq!(&bytes[0..8], &crate::akh_wrapper::AKH_V1_HEADER_MAGIC);
            assert_eq!(&bytes[8..10], &1u16.to_le_bytes());
            assert_eq!(&bytes[10..12], &256u16.to_le_bytes());
            assert_ne!(
                &bytes[0x7C..0x9C],
                &[0u8; 32],
                "The payload hash must be populated."
            );
            assert_ne!(
                &bytes[0x9C..0xBC],
                &[0u8; 32],
                "The checksum table hash must be populated."
            );
        }

        // Clean up
        let _ = std::fs::remove_file(&temp_path);
    }

    /// Exercise replacement of an existing report, not just creation of a new
    /// file. Readers must get the replacement payload with no staging file left.
    #[test]
    fn save_report_uses_atomic_replace_semantics() {
        let payload = b"test payload";
        let config = RecoveryConfigV1::default();
        let temp_path = temporary_report_path("atomic");

        let _ = std::fs::remove_file(&temp_path);

        write_v1_akh(&temp_path, b"original payload", config.clone())
            .expect("The original report should be created before testing replacement.");
        write_v1_akh(&temp_path, &payload[..], config)
            .expect("Replacing an existing report should succeed on every supported OS.");
        let bytes =
            std::fs::read(&temp_path).expect("The replacement report should remain readable.");
        assert!(bytes.windows(payload.len()).any(|window| window == payload));
        assert!(
            !temp_path.with_extension("akh.tmp").exists(),
            "The staging file should be consumed by replacement."
        );

        // Clean up
        let _ = std::fs::remove_file(&temp_path);
    }

    /// Require a real successful write before checking that serialization keeps
    /// the payload intact; a filesystem failure must not make this test pass.
    #[test]
    fn save_report_preserves_expected_payload_bytes() {
        let payload = b"test payload data";
        let config = RecoveryConfigV1::default();
        let temp_path = temporary_report_path("payload");

        let _ = std::fs::remove_file(&temp_path);

        write_v1_akh(&temp_path, &payload[..], config)
            .expect("Saving the payload fixture should succeed.");

        {
            let bytes = std::fs::read(&temp_path).expect("Failed to read saved file");
            assert!(bytes.len() > 0, "File should have content.");
            assert!(
                bytes.windows(payload.len()).any(|window| window == payload),
                "The original payload bytes should still appear in the wrapped file."
            );
        }

        // Clean up
        let _ = std::fs::remove_file(&temp_path);
    }

    /// Oversized payloads must be rejected independently of the host's temporary
    /// directory layout, before a report is written.
    #[test]
    fn payload_larger_than_v1_cap_is_rejected() {
        // 100 MiB + 1 byte
        let payload = vec![0u8; (100 * 1024 * 1024) as usize + 1];
        let config = RecoveryConfigV1::default();

        let temp_path = temporary_report_path("large");
        let _ = std::fs::remove_file(&temp_path);

        let result = write_v1_akh(&temp_path, &payload, config);

        // Clean up
        let _ = std::fs::remove_file(&temp_path);

        assert_eq!(result, Err(WrapperError::PayloadTooLarge));
    }

    /// Integrity metadata must actually be written, so fail immediately if the
    /// fixture cannot be saved rather than silently bypassing the assertions.
    #[test]
    fn save_report_populates_checksum_tables_and_footer_hashes() {
        let payload = b"checksum table verification payload";
        let config = RecoveryConfigV1::default();
        let temp_path = temporary_report_path("checksum");

        let _ = std::fs::remove_file(&temp_path);

        write_v1_akh(&temp_path, payload, config)
            .expect("Saving the integrity fixture should succeed.");

        {
            let bytes = std::fs::read(&temp_path).expect("Failed to read saved file");
            assert_ne!(
                &bytes[0xBC..0xDC],
                &[0u8; 32],
                "The header recovery hash must be populated."
            );
            assert_ne!(
                &bytes[0xDC..0xFC],
                &[0u8; 32],
                "The header hash must be populated."
            );

            let footer_offset = bytes.len() - crate::akh_wrapper::AKH_V1_FOOTER_SIZE as usize;
            assert_ne!(
                &bytes[footer_offset + 72..footer_offset + 104],
                &[0u8; 32],
                "The footer header hash must be populated."
            );
            assert_ne!(
                &bytes[footer_offset + 104..footer_offset + 136],
                &[0u8; 32],
                "The footer header recovery hash must be populated."
            );
        }

        let _ = std::fs::remove_file(&temp_path);
    }
}
