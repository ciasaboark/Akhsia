use reed_solomon_erasure::galois_8::ReedSolomon;

/// Split a payload into data shards for a single recovery group.
pub fn split_into_data_shards(payload: &[u8], data_shards: u16, shard_size: u32) -> Vec<Vec<u8>> {
    let shard_size = shard_size as usize;
    let total_shards = data_shards as usize;
    let mut shards = Vec::with_capacity(total_shards);

    for i in 0..total_shards {
        let start = i * shard_size;
        let end = (start + shard_size).min(payload.len());

        if start < payload.len() {
            let mut shard = Vec::with_capacity(shard_size);
            shard.extend_from_slice(&payload[start..end]);
            // Pad the shard with zeros if needed
            shard.resize(shard_size, 0);
            shards.push(shard);
        } else {
            // Empty shard (padding)
            shards.push(vec![0u8; shard_size]);
        }
    }

    shards
}

/// Generate parity shards for a single recovery group.
pub fn generate_parity_shards(data_shards: &[Vec<u8>], parity_shards: u16) -> Vec<Vec<u8>> {
    let num_data = data_shards.len();
    let num_parity = parity_shards as usize;

    if num_data == 0 || num_parity == 0 {
        return Vec::new();
    }

    let shard_size = data_shards[0].len();
    for shard in data_shards {
        assert_eq!(
            shard.len(),
            shard_size,
            "All data shards in a group must have the same size"
        );
    }

    // Reed-Solomon expects all shards, including parity placeholders, in one
    // contiguous mutable slice.  We pre-size the parity shards to the same
    // width as the data shards so the encoder can fill them in place.
    let mut all_shards: Vec<Vec<u8>> = Vec::with_capacity(num_data + num_parity);
    all_shards.extend(data_shards.iter().cloned());
    all_shards.extend((0..num_parity).map(|_| vec![0u8; shard_size]));

    let rs = ReedSolomon::new(num_data, num_parity).expect("Failed to create Reed-Solomon encoder");
    rs.encode(&mut all_shards)
        .expect("Reed-Solomon encoding failed");

    all_shards.split_off(num_data)
}

/// Reconstruct a single recovery group using Reed-Solomon.
pub fn reconstruct_shards(
    shards: &mut [Option<Vec<u8>>],
    data_shards: usize,
    parity_shards: usize,
) -> Result<Vec<Vec<u8>>, crate::akh_wrapper::WrapperError> {
    if data_shards == 0 || shards.len() != data_shards + parity_shards {
        return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
    }

    let shard_size = shards
        .iter()
        .find_map(|shard| shard.as_ref().map(|bytes| bytes.len()))
        .ok_or(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery)?;

    for shard in shards.iter() {
        if let Some(bytes) = shard {
            if bytes.len() != shard_size {
                return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
            }
        }
    }

    let rs = ReedSolomon::new(data_shards, parity_shards)
        .map_err(|_| crate::akh_wrapper::WrapperError::CorruptBeyondRecovery)?;
    rs.reconstruct(shards)
        .map_err(|_| crate::akh_wrapper::WrapperError::CorruptBeyondRecovery)?;

    shards
        .iter()
        .map(|shard| {
            shard
                .clone()
                .ok_or(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery)
        })
        .collect()
}

/// Reassemble the data shards back into the exact payload length.
pub fn reassemble_payload(shards: &[Vec<u8>], payload_length: u64) -> Vec<u8> {
    let total_len = payload_length as usize;
    if total_len == 0 || shards.is_empty() {
        return Vec::new();
    }

    let mut payload = Vec::with_capacity(total_len);
    for shard in shards {
        if payload.len() >= total_len {
            break;
        }

        let copy_len = (total_len - payload.len()).min(shard.len());
        payload.extend_from_slice(&shard[..copy_len]);
    }

    payload
}

#[cfg(test)]
mod reed_solomon_tests {
    use super::*;

    #[test]
    fn split_into_data_shards_produces_fixed_width_shards() {
        let payload = vec![0xAB; 9];
        let shards = split_into_data_shards(&payload, 4, 4);

        assert_eq!(
            shards.len(),
            4,
            "The helper should always emit the requested shard count."
        );
        assert!(
            shards.iter().all(|shard| shard.len() == 4),
            "Each shard must be padded to the requested width."
        );
        assert_eq!(&shards[0], &[0xAB, 0xAB, 0xAB, 0xAB]);
        assert_eq!(&shards[1], &[0xAB, 0xAB, 0xAB, 0xAB]);
        assert_eq!(&shards[2], &[0xAB, 0x00, 0x00, 0x00]);
        assert_eq!(&shards[3], &[0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn parity_generation_produces_non_placeholder_bytes() {
        let data_shards = split_into_data_shards(&[1u8, 2, 3, 4, 5, 6, 7, 8], 2, 4);
        let parity = generate_parity_shards(&data_shards, 2);

        assert_eq!(parity.len(), 2, "Two parity shards should be generated.");
        assert!(
            parity
                .iter()
                .any(|shard| shard.iter().any(|byte| *byte != 0)),
            "Parity shards must not be all zeros."
        );
    }

    #[test]
    fn reconstruct_shards_repairs_a_missing_data_shard() {
        let data_shards = split_into_data_shards(&[10u8, 11, 12, 13, 14, 15, 16, 17], 2, 4);
        let parity_shards = generate_parity_shards(&data_shards, 2);

        let mut shards = vec![
            Some(data_shards[0].clone()),
            None,
            Some(parity_shards[0].clone()),
            Some(parity_shards[1].clone()),
        ];

        let recovered = reconstruct_shards(&mut shards, 2, 2).expect(
            "Reed-Solomon should reconstruct a single missing shard when parity is available.",
        );

        assert_eq!(
            recovered[0], data_shards[0],
            "The first data shard should remain intact."
        );
        assert_eq!(
            recovered[1], data_shards[1],
            "The missing data shard should be reconstructed exactly."
        );
    }

    #[test]
    fn reassembly_handles_empty_inputs_without_panicking() {
        let payload = reassemble_payload(&[], 0);

        assert!(
            payload.is_empty(),
            "An empty shard list should reassemble to an empty payload."
        );
    }
}
