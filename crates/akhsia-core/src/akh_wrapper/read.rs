use crate::akh_wrapper::{
    AKH_KNOWN_FLAGS, AKH_V1_FOOTER_MAGIC, AKH_V1_FOOTER_SIZE, AKH_V1_HEADER_MAGIC,
    AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, ReadStatus, RecoveryConfigV1, WrappedReadResult,
    WrapperError, blake3_hash, calculate_v1_file_layout, decode_checksum_table, decode_footer_v1,
    decode_header_v1, hash_footer_v1, hash_header_v1, reassemble_payload, reconstruct_shards,
};

/// Try to parse legacy JSON and only accept the unwrapped report shape.
fn is_valid_legacy_report_json(bytes: &[u8]) -> bool {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => return false,
    };

    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let parsed: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(_) => return false,
    };

    let Some(report) = parsed.as_object() else {
        return false;
    };

    matches!(
        report.get("format_version"),
        Some(serde_json::Value::Number(_))
    ) && matches!(report.get("report"), Some(serde_json::Value::Object(_)))
}

/// Return true when the bytes look like a v1 wrapper by either boundary.
///
/// We accept the wrapper when either the header magic at the start or the
/// footer magic at the end is intact. That allows the reader to recover from a
/// damaged header even when the opening magic byte has been corrupted.
fn looks_like_v1_wrapper(bytes: &[u8]) -> bool {
    bytes.starts_with(&AKH_V1_HEADER_MAGIC)
        || (bytes.len() >= AKH_V1_FOOTER_SIZE as usize
            && bytes[bytes.len() - AKH_V1_FOOTER_SIZE as usize
                ..bytes.len() - AKH_V1_FOOTER_SIZE as usize + AKH_V1_FOOTER_MAGIC.len()]
                == AKH_V1_FOOTER_MAGIC)
}

/// Decode the footer from the tail of the file and validate its own hash.
fn read_and_validate_footer(bytes: &[u8]) -> Result<crate::akh_wrapper::AkhFooterV1, WrapperError> {
    if bytes.len() < AKH_V1_FOOTER_SIZE as usize {
        return Err(WrapperError::InvalidFooter);
    }

    let footer_offset = bytes.len() - AKH_V1_FOOTER_SIZE as usize;
    let footer_bytes: [u8; 192] = bytes[footer_offset..bytes.len()]
        .try_into()
        .map_err(|_| WrapperError::InvalidFooter)?;
    let footer = decode_footer_v1(&footer_bytes)?;

    if hash_footer_v1(&footer) != footer.footer_hash {
        return Err(WrapperError::InvalidFooter);
    }

    if footer.file_length != bytes.len() as u64 {
        return Err(WrapperError::InvalidFooter);
    }

    Ok(footer)
}

/// Return the fixed header recovery block bytes from the front of the file.
fn read_header_recovery_block(
    bytes: &[u8],
) -> Result<[u8; AKH_V1_HEADER_RECOVERY_BLOCK_SIZE as usize], WrapperError> {
    let start = crate::akh_wrapper::AKH_V1_HEADER_SIZE as usize;
    let end = start
        .checked_add(AKH_V1_HEADER_RECOVERY_BLOCK_SIZE as usize)
        .ok_or(WrapperError::InvalidHeaderRecoveryBlock)?;

    if end > bytes.len() {
        return Err(WrapperError::InvalidHeaderRecoveryBlock);
    }

    bytes[start..end]
        .try_into()
        .map_err(|_| WrapperError::InvalidHeaderRecoveryBlock)
}

/// Recover the v1 header from the raw header bytes and the header parity block.
///
/// The reader prefers the on-disk header when it is intact. If the header no
/// longer parses or its hash does not match the value recorded in the footer,
/// we fall back to Reed-Solomon recovery using the header parity block.
fn recover_header(
    header_bytes: &[u8; 256],
    header_recovery_block: &[u8; AKH_V1_HEADER_RECOVERY_BLOCK_SIZE as usize],
    footer: &crate::akh_wrapper::AkhFooterV1,
) -> Result<(crate::akh_wrapper::AkhHeaderV1, bool), WrapperError> {
    if let Ok(header) = decode_header_v1(header_bytes) {
        if hash_header_v1(&header) == footer.header_hash {
            return Ok((header, false));
        }
    }

    if blake3_hash(header_recovery_block) != footer.header_recovery_hash {
        return Err(WrapperError::InvalidHeaderRecoveryBlock);
    }

    let mut shards = vec![None, Some(header_recovery_block.to_vec())];

    let recovered_shards = reconstruct_shards(&mut shards, 1, 1)?;
    let recovered_header_bytes: [u8; 256] = recovered_shards[0]
        .clone()
        .try_into()
        .map_err(|_| WrapperError::InvalidHeaderRecoveryBlock)?;
    let mut header = decode_header_v1(&recovered_header_bytes)?;
    header.header_recovery_hash = footer.header_recovery_hash;
    header.header_hash = footer.header_hash;

    if hash_header_v1(&header) != footer.header_hash {
        return Err(WrapperError::InvalidHeader);
    }

    Ok((header, true))
}

/// Read an unversioned `.akh` file, falling back from the wrapper to legacy JSON.
pub fn read_unversioned_akh(path: &std::path::Path) -> Result<WrappedReadResult, WrapperError> {
    let bytes = std::fs::read(path).map_err(|_| WrapperError::Io)?;
    read_unversioned_akh_bytes(&bytes)
}

/// The same for the bytes of a file that were read already, or that come from somewhere other than a path, such as
/// the stream that a file manager hands over.
pub fn read_unversioned_akh_bytes(bytes: &[u8]) -> Result<WrappedReadResult, WrapperError> {
    // Prefer the wrapper path when either boundary looks like the v1 format.
    // That lets us recover files whose header magic byte has been damaged while
    // still avoiding false positives for legacy JSON.
    if looks_like_v1_wrapper(bytes) {
        return read_v1_akh_bytes(bytes);
    }

    if is_valid_legacy_report_json(bytes) {
        return Ok(WrappedReadResult {
            payload: bytes.to_vec(),
            status: ReadStatus::Clean,
            repaired_groups: Vec::new(),
            repaired_shards: Vec::new(),
            warnings: Vec::new(),
            flags: 0,
        });
    }

    Err(WrapperError::NotWrapped)
}

/// Read a v1 wrapped file from disk and recover any damaged shard groups.
pub fn read_v1_akh(path: &std::path::Path) -> Result<WrappedReadResult, WrapperError> {
    let bytes = std::fs::read(path).map_err(|_| WrapperError::Io)?;
    read_v1_akh_bytes(&bytes)
}

/// The same for the bytes of a v1 wrapped file that were read already.
pub fn read_v1_akh_bytes(bytes: &[u8]) -> Result<WrappedReadResult, WrapperError> {
    if bytes.len() < crate::akh_wrapper::AKH_V1_HEADER_SIZE as usize + AKH_V1_FOOTER_SIZE as usize {
        return Err(WrapperError::InvalidHeader);
    }

    let header_bytes: [u8; 256] = bytes[0..256]
        .try_into()
        .map_err(|_| WrapperError::InvalidHeader)?;
    let footer = read_and_validate_footer(&bytes)?;
    let direct_header = decode_header_v1(&header_bytes);
    let (header, header_recovered) = match direct_header {
        Ok(header) if hash_header_v1(&header) == footer.header_hash => (header, false),
        _ => {
            let header_recovery_block = read_header_recovery_block(&bytes)?;
            recover_header(&header_bytes, &header_recovery_block, &footer)?
        }
    };

    if header.payload_hash != footer.payload_hash
        || header.checksum_table_hash != footer.checksum_table_hash
        || header.header_hash != footer.header_hash
    {
        return Err(WrapperError::PayloadHashMismatch);
    }

    let entry_count = header.recovery_group_count as usize
        * (header.data_shards as usize + header.parity_shards as usize);

    let primary_start = header.checksum_table_primary_offset as usize;
    let primary_end = primary_start
        .checked_add(header.checksum_table_primary_length as usize)
        .ok_or(WrapperError::InvalidChecksumTable)?;
    let backup_start = header.checksum_table_backup_offset as usize;
    let backup_end = backup_start
        .checked_add(header.checksum_table_backup_length as usize)
        .ok_or(WrapperError::InvalidChecksumTable)?;

    if primary_end > bytes.len() || backup_end > bytes.len() {
        return Err(WrapperError::InvalidChecksumTable);
    }

    let primary_bytes = &bytes[primary_start..primary_end];
    let backup_bytes = &bytes[backup_start..backup_end];
    let primary_table = decode_checksum_table(primary_bytes, entry_count).ok();
    let backup_table = decode_checksum_table(backup_bytes, entry_count).ok();
    let primary_matches_hash = blake3_hash(primary_bytes) == header.checksum_table_hash;
    let backup_matches_hash = blake3_hash(backup_bytes) == header.checksum_table_hash;

    let checksum_table = match (primary_matches_hash, backup_matches_hash) {
        (true, true) => {
            let primary_table = primary_table.ok_or(WrapperError::InvalidChecksumTable)?;
            let backup_table = backup_table.ok_or(WrapperError::InvalidChecksumTable)?;
            if primary_table != backup_table {
                return Err(WrapperError::InvalidChecksumTable);
            }
            primary_table
        }
        (true, false) => primary_table.ok_or(WrapperError::InvalidChecksumTable)?,
        (false, true) => backup_table.ok_or(WrapperError::InvalidChecksumTable)?,
        (false, false) => return Err(WrapperError::InvalidChecksumTable),
    };

    let mut repaired_groups = Vec::new();
    let mut repaired_shards = Vec::new();
    let mut recovered_data_shards =
        Vec::with_capacity(header.recovery_group_count as usize * header.data_shards as usize);
    let mut any_repaired = false;

    for group_index in 0..header.recovery_group_count as usize {
        let group_start =
            group_index * (header.data_shards as usize + header.parity_shards as usize);
        let group_end = group_start + header.data_shards as usize + header.parity_shards as usize;
        let group_entries = &checksum_table[group_start..group_end];

        let mut shard_bytes: Vec<Option<Vec<u8>>> = Vec::with_capacity(group_entries.len());
        let mut group_has_damage = false;

        for entry in group_entries {
            let shard_start = entry.shard_offset as usize;
            let shard_end = shard_start
                .checked_add(entry.shard_length as usize)
                .ok_or(WrapperError::InvalidChecksumTable)?;

            if shard_end > bytes.len() {
                shard_bytes.push(None);
                group_has_damage = true;
                repaired_shards.push((group_index as u64, entry.shard_index));
                continue;
            }

            let shard = bytes[shard_start..shard_end].to_vec();
            if blake3_hash(&shard) != entry.checksum {
                shard_bytes.push(None);
                group_has_damage = true;
                repaired_shards.push((group_index as u64, entry.shard_index));
            } else {
                shard_bytes.push(Some(shard));
            }
        }

        let recovered_group = if group_has_damage {
            any_repaired = true;
            repaired_groups.push(group_index as u64);
            reconstruct_shards(
                &mut shard_bytes,
                header.data_shards as usize,
                header.parity_shards as usize,
            )?
        } else {
            shard_bytes
                .into_iter()
                .map(|shard| shard.ok_or(WrapperError::CorruptBeyondRecovery))
                .collect::<Result<Vec<_>, _>>()?
        };

        recovered_data_shards.extend(
            recovered_group
                .into_iter()
                .take(header.data_shards as usize),
        );
    }

    let _payload_start = header.payload_offset as usize;
    let payload_end = _payload_start
        .checked_add(header.payload_length as usize)
        .ok_or(WrapperError::InvalidHeader)?;
    if payload_end > bytes.len() {
        return Err(WrapperError::InvalidHeader);
    }

    let payload = reassemble_payload(&recovered_data_shards, header.payload_length);
    let payload_hash = blake3_hash(&payload);
    let mut warnings = Vec::new();

    let status = if payload_hash == footer.payload_hash {
        if header_recovered || any_repaired {
            ReadStatus::Recovered
        } else {
            ReadStatus::Clean
        }
    } else if header_recovered || any_repaired {
        warnings.push(String::from(
            "Recovered one or more shard groups, but the reconstructed payload hash did not match the file metadata.",
        ));
        ReadStatus::PartiallyRecovered
    } else {
        return Err(WrapperError::PayloadHashMismatch);
    };

    // Bits this version does not know are ignored, but not silently.
    let unknown_flags = header.flags & !AKH_KNOWN_FLAGS;
    if unknown_flags != 0 {
        let message = format!(
            "the file sets header flag bits this version does not know (0x{unknown_flags:08x}); they are ignored."
        );
        eprintln!("{message}");
        warnings.push(message);
    }

    Ok(WrappedReadResult {
        payload,
        status,
        repaired_groups,
        repaired_shards,
        warnings,
        flags: header.flags,
    })
}

#[cfg(test)]
mod read_tests {
    use super::*;
    use crate::akh_wrapper::AKH_FLAG_TEMPLATE;

    fn temp_akh_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn wrapper_roundtrip_preserves_payload_bytes() {
        /*
         * This test exercises the full wrapper write/read path so we know the
         * file we write can be read back without the app needing to interpret
         * the wrapper internals manually.
         */
        let payload = b"end-to-end wrapper round trip payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_roundtrip.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config)
            .expect("wrapper write should succeed");

        let read_back = super::read_unversioned_akh(&path).expect("wrapper read should succeed");

        assert_eq!(
            read_back.status,
            ReadStatus::Clean,
            "A fresh write should read back as clean."
        );
        assert_eq!(
            read_back.payload, payload,
            "The payload must survive a clean round trip unchanged."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_report_has_no_flags_and_a_template_has_the_template_bit() {
        let payload = b"flag round trip payload".to_vec();
        let report_path = temp_akh_path("akhsia_wrapper_flags_report.akh");
        let template_path = temp_akh_path("akhsia_wrapper_flags_template.akt");
        crate::akh_wrapper::write_v1_akh(&report_path, &payload, RecoveryConfigV1::default())
            .expect("report write should succeed");
        crate::akh_wrapper::write_v1_akh_with_flags(
            &template_path,
            &payload,
            RecoveryConfigV1::default(),
            AKH_FLAG_TEMPLATE,
        )
        .expect("template write should succeed");

        let report = super::read_unversioned_akh(&report_path).expect("report reads");
        let template = super::read_unversioned_akh(&template_path).expect("template reads");
        assert_eq!(report.flags, 0);
        assert_eq!(template.flags, AKH_FLAG_TEMPLATE);
        assert_eq!(template.payload, payload);
        assert_eq!(template.status, ReadStatus::Clean);

        let _ = std::fs::remove_file(&report_path);
        let _ = std::fs::remove_file(&template_path);
    }

    #[test]
    fn unknown_flag_bits_are_accepted_and_kept() {
        // Version 1 files allow header flags: bits this version does not know are ignored.
        let payload = b"unknown flag payload".to_vec();
        let path = temp_akh_path("akhsia_wrapper_flags_unknown.akt");
        let flags = AKH_FLAG_TEMPLATE | (1 << 20);
        crate::akh_wrapper::write_v1_akh_with_flags(&path, &payload, RecoveryConfigV1::default(), flags)
            .expect("write should succeed");

        let read_back = super::read_unversioned_akh(&path).expect("a file with unknown flags reads");
        assert_eq!(read_back.flags, flags);
        assert_eq!(read_back.flags & AKH_KNOWN_FLAGS, AKH_FLAG_TEMPLATE);
        assert_eq!(read_back.payload, payload);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn header_recovery_keeps_the_flags() {
        let payload = b"flags survive header recovery".to_vec();
        let path = temp_akh_path("akhsia_wrapper_flags_recovery.akt");
        crate::akh_wrapper::write_v1_akh_with_flags(
            &path,
            &payload,
            RecoveryConfigV1::default(),
            AKH_FLAG_TEMPLATE,
        )
        .expect("write should succeed");

        let mut bytes = std::fs::read(&path).expect("saved file is readable");
        bytes[0x68] = 0xFF;
        std::fs::write(&path, &bytes).expect("damaged bytes are written back");

        let recovered = super::read_unversioned_akh(&path).expect("the header is recovered");
        assert_eq!(recovered.status, ReadStatus::Recovered);
        assert_eq!(recovered.flags, AKH_FLAG_TEMPLATE);
        assert_eq!(recovered.payload, payload);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_recovers_from_header_corruption_via_header_parity() {
        /*
         * We damage the checksum_type field because it is validated early and
         * therefore proves the reader can repair a broken header instead of
         * rejecting the file immediately.
         */
        let payload = b"header corruption recovery test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_header_recovery.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config)
            .expect("wrapper write should succeed");

        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");
        bytes[0x68] = 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let recovered = super::read_unversioned_akh(&path)
            .expect("wrapper read should recover the damaged header");

        assert_eq!(
            recovered.status,
            ReadStatus::Recovered,
            "A repaired header should be reported as recovered."
        );
        assert_eq!(
            recovered.payload, payload,
            "Recovered payload bytes must match the original data exactly."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_still_opens_when_header_recovery_block_is_corrupted_but_header_is_intact() {
        /*
         * The header parity block is there for repair. A clean file should
         * still open if that block is damaged, as long as the header itself is
         * still intact.
         */
        let payload = b"header parity damage test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_header_parity_damage.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config)
            .expect("wrapper write should succeed");

        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");
        bytes[256 + 17] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let read_back = super::read_unversioned_akh(&path)
            .expect("wrapper read should still succeed when only the header parity is damaged");

        assert_eq!(
            read_back.status,
            ReadStatus::Clean,
            "A damaged header parity block should not force recovery when the header is still valid."
        );
        assert_eq!(
            read_back.payload, payload,
            "The payload should still be readable without using the header recovery block."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_rejects_when_header_and_header_parity_are_both_corrupted() {
        /*
         * This test proves the header parity block is actually used for repair:
         * if both the header and its parity are damaged, the file should no
         * longer be openable.
         */
        let payload = b"header parity failure payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_header_and_parity_failure.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config)
            .expect("wrapper write should succeed");

        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");
        bytes[0x68] = 0xFF;
        bytes[256 + 17] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let result = super::read_unversioned_akh(&path);
        assert!(
            result.is_err(),
            "Damaging both the header and its parity block should make the file unrecoverable."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_recovers_from_deterministic_payload_corruption() {
        /*
         * We corrupt a fixed slice inside the first data shard so the test is
         * completely reproducible and does not depend on random damage.
         */
        let payload = b"deterministic payload corruption test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_recovery.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config.clone())
            .expect("wrapper write should succeed");

        let layout = calculate_v1_file_layout(
            config.data_shards,
            config.parity_shards,
            config.shard_size,
            payload.len() as u64,
        );
        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");

        let corruption_offset = layout.payload_offset as usize + 16;
        let corruption_end = corruption_offset + 8;
        bytes[corruption_offset..corruption_end]
            .copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0xBA, 0xAD, 0xF0, 0x0D]);
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let recovered = super::read_unversioned_akh(&path)
            .expect("wrapper read should recover from one corrupted shard");

        assert_eq!(
            recovered.status,
            ReadStatus::Recovered,
            "One damaged shard group should be reported as recovered."
        );
        assert_eq!(
            recovered.payload, payload,
            "Recovered payload bytes must match the original data exactly."
        );
        assert!(
            !recovered.repaired_groups.is_empty(),
            "The reader should report at least one repaired group."
        );
        assert!(
            !recovered.repaired_shards.is_empty(),
            "The reader should report at least one repaired shard."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_recovers_from_parity_shard_corruption() {
        /*
         * This test damages one parity shard only. The data shards are still
         * intact, so the file should remain readable and the damaged parity
         * shard should be repaired from the remaining shard set.
         */
        let payload = b"parity corruption recovery test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_parity_recovery.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config.clone())
            .expect("wrapper write should succeed");

        let layout = calculate_v1_file_layout(
            config.data_shards,
            config.parity_shards,
            config.shard_size,
            payload.len() as u64,
        );
        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");

        let corruption_offset = layout.parity_offset as usize + 32;
        bytes[corruption_offset] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let recovered = super::read_unversioned_akh(&path)
            .expect("wrapper read should recover from one corrupted parity shard");

        assert_eq!(
            recovered.status,
            ReadStatus::Recovered,
            "A damaged parity shard should be reported as recovered."
        );
        assert_eq!(
            recovered.payload, payload,
            "Recovered payload bytes must match the original data exactly."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_uses_backup_checksum_table_when_primary_is_corrupted() {
        /*
         * The duplicated checksum table exists so the reader can ignore a
         * damaged primary copy and use the backup copy instead.
         */
        let payload = b"primary checksum corruption test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_primary_checksum_damage.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config.clone())
            .expect("wrapper write should succeed");

        let layout = calculate_v1_file_layout(
            config.data_shards,
            config.parity_shards,
            config.shard_size,
            payload.len() as u64,
        );
        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");

        let corruption_offset = layout.checksum_table_primary_offset as usize + 11;
        bytes[corruption_offset] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let read_back = super::read_unversioned_akh(&path)
            .expect("wrapper read should fall back to the backup checksum table");

        assert_eq!(
            read_back.status,
            ReadStatus::Clean,
            "A checksum table copy repaired by duplication should not require payload recovery."
        );
        assert_eq!(
            read_back.payload, payload,
            "The payload should remain intact when only the primary checksum table is damaged."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_uses_primary_checksum_table_when_backup_is_corrupted() {
        /*
         * This mirrors the primary-copy test so we know either checksum table
         * copy can carry the file when the other one is damaged.
         */
        let payload = b"backup checksum corruption test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_backup_checksum_damage.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config.clone())
            .expect("wrapper write should succeed");

        let layout = calculate_v1_file_layout(
            config.data_shards,
            config.parity_shards,
            config.shard_size,
            payload.len() as u64,
        );
        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");

        let corruption_offset = layout.checksum_table_backup_offset as usize + 11;
        bytes[corruption_offset] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let read_back = super::read_unversioned_akh(&path)
            .expect("wrapper read should fall back to the primary checksum table");

        assert_eq!(
            read_back.status,
            ReadStatus::Clean,
            "A checksum table copy repaired by duplication should not require payload recovery."
        );
        assert_eq!(
            read_back.payload, payload,
            "The payload should remain intact when only the backup checksum table is damaged."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_fails_when_more_shards_are_damaged_than_parity_can_repair() {
        /*
         * Reed-Solomon recovery has a hard limit. If we damage too many shards
         * in the same recovery group, the reader should stop instead of
         * returning a silently corrupted payload.
         */
        let payload = b"too much shard damage payload for recovery".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_beyond_recovery.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config.clone())
            .expect("wrapper write should succeed");

        let layout = calculate_v1_file_layout(
            config.data_shards,
            config.parity_shards,
            config.shard_size,
            payload.len() as u64,
        );
        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");

        let data_start = layout.payload_offset as usize;
        bytes[data_start + 0] ^= 0xFF;
        bytes[data_start + config.shard_size as usize] ^= 0xFF;
        bytes[layout.parity_offset as usize + 0] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let result = super::read_unversioned_akh(&path);
        assert!(
            result.is_err(),
            "Damaging more shards than the parity count can repair should fail the read."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wrapper_rejects_footer_corruption() {
        /*
         * We do not have footer parity in v1, so a damaged footer should be a
         * hard failure rather than a recoverable condition.
         */
        let payload = b"footer corruption test payload".to_vec();
        let config = RecoveryConfigV1::default();
        let path = temp_akh_path("akhsia_wrapper_footer_damage.akh");

        let _ = std::fs::remove_file(&path);
        crate::akh_wrapper::write_v1_akh(&path, &payload, config)
            .expect("wrapper write should succeed");

        let mut bytes =
            std::fs::read(&path).expect("saved wrapper should be readable as raw bytes");
        let footer_offset = bytes.len() - crate::akh_wrapper::AKH_V1_FOOTER_SIZE as usize;
        bytes[footer_offset + 148] ^= 0xFF;
        std::fs::write(&path, &bytes).expect("corrupted bytes should be written back to disk");

        let result = super::read_unversioned_akh(&path);
        assert!(
            result.is_err(),
            "Damaging the footer should make the file unreadable in v1."
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn legacy_json_with_report_shape_is_detected_as_unwrapped() {
        /*
         * The legacy reader path should only accept something that actually
         * looks like an Akhsia report, not arbitrary JSON text.
         */
        let json = br#"{
            "format_version": 1,
            "created_with": { "app_name": "Akhsia", "app_version": "0.1.0" },
            "report": { "title": "test", "sql_variant": "sqlite", "query_text": "select 1" }
        }"#;
        assert!(
            is_valid_legacy_report_json(json),
            "A valid legacy report shape should be accepted."
        );
    }

    #[test]
    fn arbitrary_json_without_required_fields_is_rejected() {
        /*
         * We only want to fall back to the legacy importer when the payload
         * still has the expected top-level report shape.
         */
        let json = br#"{"hello":"world"}"#;
        assert!(
            !is_valid_legacy_report_json(json),
            "Arbitrary JSON should not be treated as a report file."
        );
    }
}
