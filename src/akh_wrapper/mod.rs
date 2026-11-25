pub mod checksum;
pub mod errors;
pub mod footer;
pub mod hash;
pub mod header;
pub mod read;
pub mod reed_solomon;
pub mod types;
pub mod write;

pub use checksum::{
    build_checksum_entries_for_group, calculate_v1_file_layout, decode_checksum_table,
    encode_checksum_table,
};
pub use errors::WrapperError;
pub use footer::{decode_footer_v1, encode_footer_v1};
pub use hash::blake3_hash;
pub use header::hash_footer_v1;
pub use header::{build_header_recovery_block, decode_header_v1, encode_header_v1, hash_header_v1};
pub use read::{read_unversioned_akh, read_unversioned_akh_bytes};
pub use reed_solomon::{
    generate_parity_shards, reassemble_payload, reconstruct_shards, split_into_data_shards,
};
pub use types::{
    AKH_FLAG_TEMPLATE, AKH_KNOWN_FLAGS, AKH_V1_CHECKSUM_ENTRY_SIZE, AKH_V1_FOOTER_MAGIC, AKH_V1_FOOTER_SIZE, AKH_V1_HEADER_MAGIC,
    AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, AKH_V1_HEADER_SIZE, AKH_V1_WRAPPER_VERSION,
};
pub use types::{
    AkhFooterV1, AkhHeaderV1, ReadStatus, RecoveryConfigV1, ShardChecksumEntryV1, WrappedReadResult,
};
pub use write::{write_v1_akh, write_v1_akh_with_flags};
