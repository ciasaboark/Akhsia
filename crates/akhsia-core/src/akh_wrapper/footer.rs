/// Serialize an AkhFooterV1 to exactly 192 bytes in little-endian format.
pub fn encode_footer_v1(footer: &crate::akh_wrapper::AkhFooterV1) -> [u8; 192] {
    let mut bytes = [0u8; 192];
    let mut offset = 0;

    // magic: [u8; 8]
    bytes[offset..offset + 8].copy_from_slice(&footer.magic);
    offset += 8;

    // wrapper_version: u16 (LE)
    bytes[offset..offset + 2].copy_from_slice(&footer.wrapper_version.to_le_bytes());
    offset += 2;

    // footer_size: u16 (LE)
    bytes[offset..offset + 2].copy_from_slice(&footer.footer_size.to_le_bytes());
    offset += 2;

    // file_length: u64 (LE)
    bytes[offset..offset + 8].copy_from_slice(&footer.file_length.to_le_bytes());
    offset += 8;

    // payload_hash: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&footer.payload_hash);
    offset += 32;

    // checksum_table_hash: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&footer.checksum_table_hash);
    offset += 32;

    // header_hash: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&footer.header_hash);
    offset += 32;

    // header_recovery_hash: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&footer.header_recovery_hash);
    offset += 32;

    // footer_hash: [u8; 32]
    bytes[offset..offset + 32].copy_from_slice(&footer.footer_hash);
    offset += 32;

    // reserved: [u8; 12] (must be zero)
    bytes[offset..offset + 12].copy_from_slice(&footer.reserved);

    debug_assert_eq!(
        offset + 12,
        192,
        "Footer encoding should produce exactly 192 bytes"
    );

    bytes
}

/// Deserialize an AkhFooterV1 from exactly 192 bytes.
pub fn decode_footer_v1(
    bytes: &[u8; 192],
) -> Result<crate::akh_wrapper::AkhFooterV1, crate::akh_wrapper::WrapperError> {
    if bytes.len() != 192 {
        return Err(crate::akh_wrapper::WrapperError::InvalidFooter);
    }

    let mut offset = 0;

    // magic: [u8; 8]
    let magic = [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ];
    if magic != crate::akh_wrapper::AKH_V1_FOOTER_MAGIC {
        return Err(crate::akh_wrapper::WrapperError::NotWrapped);
    }
    offset += 8;

    // wrapper_version: u16 (LE)
    let wrapper_version = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
    if wrapper_version != crate::akh_wrapper::AKH_V1_WRAPPER_VERSION {
        return Err(crate::akh_wrapper::WrapperError::UnsupportedVersion(
            wrapper_version,
        ));
    }
    offset += 2;

    // footer_size: u16 (LE)
    let footer_size = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
    if footer_size != crate::akh_wrapper::AKH_V1_FOOTER_SIZE {
        return Err(crate::akh_wrapper::WrapperError::InvalidFooter);
    }
    offset += 2;

    // file_length: u64 (LE)
    let file_length = u64::from_le_bytes([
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

    // payload_hash: [u8; 32]
    let payload_hash = [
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

    // checksum_table_hash: [u8; 32]
    let checksum_table_hash = [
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

    // header_hash: [u8; 32]
    let header_hash = [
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

    // header_recovery_hash: [u8; 32]
    let header_recovery_hash = [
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

    // footer_hash: [u8; 32]
    let footer_hash = [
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

    // reserved: [u8; 12] - must be zero in v1
    let reserved = [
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
    ];
    if reserved != [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] {
        return Err(crate::akh_wrapper::WrapperError::InvalidFooter);
    }

    Ok(crate::akh_wrapper::AkhFooterV1 {
        magic,
        wrapper_version,
        footer_size,
        file_length,
        payload_hash,
        checksum_table_hash,
        header_hash,
        header_recovery_hash,
        footer_hash,
        reserved,
    })
}

#[cfg(test)]
mod footer_tests {
    use super::*;

    #[test]
    fn footer_v1_serializes_to_exact_192_bytes() {
        let footer = crate::akh_wrapper::AkhFooterV1 {
            magic: crate::akh_wrapper::AKH_V1_FOOTER_MAGIC,
            wrapper_version: crate::akh_wrapper::AKH_V1_WRAPPER_VERSION,
            footer_size: crate::akh_wrapper::AKH_V1_FOOTER_SIZE,
            file_length: 0x6000,
            payload_hash: [0xAA; 32],
            checksum_table_hash: [0xBB; 32],
            header_hash: [0xCC; 32],
            header_recovery_hash: [0xDD; 32],
            footer_hash: [0xEE; 32],
            reserved: [0; 12],
        };

        let bytes = encode_footer_v1(&footer);
        assert_eq!(
            bytes.len(),
            192,
            "Footer should serialize to exactly 192 bytes"
        );

        // Verify magic bytes at offset 0
        assert_eq!(&bytes[0..8], &crate::akh_wrapper::AKH_V1_FOOTER_MAGIC);

        // Verify wrapper_version at offset 8
        assert_eq!(
            &bytes[8..10],
            &crate::akh_wrapper::AKH_V1_WRAPPER_VERSION.to_le_bytes()
        );

        // Verify footer_size at offset 10
        assert_eq!(
            &bytes[10..12],
            &crate::akh_wrapper::AKH_V1_FOOTER_SIZE.to_le_bytes()
        );

        // Verify reserved bytes at offset 0xB4 are zero
        assert_eq!(&bytes[0xB4..0xC0], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn footer_v1_roundtrips_without_data_loss() {
        let original = crate::akh_wrapper::AkhFooterV1 {
            magic: crate::akh_wrapper::AKH_V1_FOOTER_MAGIC,
            wrapper_version: crate::akh_wrapper::AKH_V1_WRAPPER_VERSION,
            footer_size: crate::akh_wrapper::AKH_V1_FOOTER_SIZE,
            file_length: 0x6000,
            payload_hash: [0xAA; 32],
            checksum_table_hash: [0xBB; 32],
            header_hash: [0xCC; 32],
            header_recovery_hash: [0xDD; 32],
            footer_hash: [0xEE; 32],
            reserved: [0; 12],
        };

        let bytes = encode_footer_v1(&original);
        let decoded = decode_footer_v1(&bytes).expect("Decoding should succeed");

        assert_eq!(decoded.magic, original.magic);
        assert_eq!(decoded.wrapper_version, original.wrapper_version);
        assert_eq!(decoded.footer_size, original.footer_size);
        assert_eq!(decoded.file_length, original.file_length);
        assert_eq!(decoded.payload_hash, original.payload_hash);
        assert_eq!(decoded.checksum_table_hash, original.checksum_table_hash);
        assert_eq!(decoded.header_hash, original.header_hash);
        assert_eq!(decoded.header_recovery_hash, original.header_recovery_hash);
        assert_eq!(decoded.footer_hash, original.footer_hash);
        assert_eq!(decoded.reserved, original.reserved);
    }

    #[test]
    fn footer_reserved_bytes_are_zeroed_and_rejected_when_dirty() {
        let mut bytes = [0u8; 192];
        bytes[0..8].copy_from_slice(&crate::akh_wrapper::AKH_V1_FOOTER_MAGIC);
        bytes[8..10].copy_from_slice(&crate::akh_wrapper::AKH_V1_WRAPPER_VERSION.to_le_bytes());
        bytes[10..12].copy_from_slice(&crate::akh_wrapper::AKH_V1_FOOTER_SIZE.to_le_bytes());
        // Leave reserved at 0xB4-0xBF as zeros

        bytes[0xB4] = 0xFF; // Corrupt a reserved byte

        let result = decode_footer_v1(&bytes);
        assert_eq!(result, Err(crate::akh_wrapper::WrapperError::InvalidFooter));
    }
}
