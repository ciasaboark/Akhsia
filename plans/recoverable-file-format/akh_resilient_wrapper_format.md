# Akhsia Resilient Wrapper File Format Plan

## Purpose

Akhsia currently stores report definitions as plain text JSON files. This is simple and human-readable, but it has a major weakness: a small amount of file corruption can prevent the JSON from parsing at all.

This document proposes a new outer file format for Akhsia report files. The goal is not to redesign the JSON report schema. Instead, the goal is to wrap the existing JSON text in a resilient binary container that can detect and repair limited file corruption.

The wrapper format should be payload-agnostic. It should be able to store and recover a block of bytes or text. The current payload happens to be JSON, but the wrapper must not depend on the JSON structure.

The loader should treat the plain-text JSON report file as an unwrapped legacy input and convert it into the versioned wrapper model before saving. The wrapper itself should still remain byte-oriented and not interpret the JSON contents.

## Core Design Principle

The Akhsia file should have two separate version layers:

```text
Wrapper format version:
  Defines how bytes are stored, checksummed, and recovered.

Payload format version:
  Defined inside the JSON payload and interpreted by Akhsia itself.
```

The wrapper should only promise this:

```text
Given a block of bytes, write a resilient file.
Later, recover and return the same block of bytes if possible.
```

The wrapper should not promise this:

```text
Understand, validate, migrate, repair, or interpret the JSON report structure.
```

This keeps the storage layer stable even if the report JSON schema changes over time.

## Reader Chain

Akhsia should read `.akh` files through a versioned chain, just like the JSON report format.

Recommended shape:

```rust
fn read_unversioned_akh(path: &Path) -> Result<AkhFileV1, ReadError>;
fn read_v1_akh(path: &Path) -> Result<AkhFileV1, ReadError>;
```

The unversioned reader is the compatibility entrypoint for the old plain-text JSON files. It should parse the legacy JSON payload and normalize it into the v1 wrapper model in memory.

The v1 reader should parse the binary v1 wrapper format and also return the v1 wrapper model in memory for now.

The compatibility reader for legacy unwrapped files should use a conservative sniffing rule:

- first try to recognize the binary wrapper header
- if that fails, attempt to decode the entire file as UTF-8 JSON
- only treat it as legacy input if the JSON parses cleanly and matches the expected unwrapped report shape
- tolerate leading UTF-8 BOM or whitespace if needed, but reject trailing non-whitespace garbage

If a future v2 wrapper format is added, the chain should look like this:

```rust
fn read_v1_akh(path: &Path) -> Result<AkhFileV2, ReadError>;
fn read_v2_akh(path: &Path) -> Result<AkhFileV2, ReadError>;
```

This keeps each reader responsible for one on-disk format version, while still allowing the application to return the newest in-memory model.

## High-Level File Layout

The proposed `.akh` file is an uncompressed binary wrapper around an opaque payload.

```text
AKH wrapped file
├── Header
├── Header recovery block
├── Primary payload shards
├── Primary checksum table
├── Reed-Solomon parity shards
├── Backup checksum table
└── Footer
```

The payload itself is stored as raw bytes. For current Akhsia reports, those bytes are expected to be UTF-8 JSON text, but that is an application-level concern rather than a wrapper-level concern.

## Why Not Compression?

Compression is useful for reducing file size, but it can make recovery harder. A small amount of corruption in compressed data can prevent decompression from succeeding, which may make otherwise readable nearby data inaccessible.

The proposed wrapper intentionally avoids compression in version 1.

Benefits of an uncompressed payload:

- Damaged bytes remain localized.
- Recovery can happen at the shard level.
- The original text can still be inspected with low-level tools.
- Reed-Solomon parity can be applied directly to fixed-size data shards.
- The wrapper can return recovered bytes without needing to decompress anything.

Compression may be added later as an optional wrapper feature, but it should not be required for the initial resilient format.

## Payload-Agnostic API

The wrapper layer should expose a simple API similar to this:

```rust
fn write_wrapped_file(path: &Path, payload: &[u8], config: RecoveryConfig) -> Result<()>;

fn read_wrapped_file(path: &Path) -> Result<WrappedReadResult>;
```

The report layer would remain separate:

```rust
let payload = read_wrapped_file(path)?.payload;
let report: Report = serde_json::from_slice(&payload)?;
```

Saving would work in the opposite direction:

```rust
let payload = serde_json::to_vec_pretty(&report)?;
write_wrapped_file(path, &payload, recovery_config)?;
```

The wrapper code should not import report schema types.

## Reed-Solomon Recovery Model

The wrapper should use Reed-Solomon erasure coding to generate parity data.

The payload is split into fixed-size data shards. For each recovery group, the wrapper stores a configurable number of parity shards.

Example configuration:

```text
data_shards = 20
parity_shards = 2
shard_size = 4096
```

This means each recovery group protects:

```text
20 × 4096 bytes = 81,920 bytes of payload data
```

For each group, the wrapper writes:

```text
20 data shards
2 parity shards
```

If up to 2 shards in that group are corrupted or missing, Reed-Solomon recovery can reconstruct them, assuming the reader can identify which shards are bad.

## Important Terminology

### Data Shard

A fixed-size piece of the original payload.

### Parity Shard

A generated recovery shard created from the data shards using Reed-Solomon encoding.

### Recovery Group

A group of `data_shards + parity_shards` shards that are encoded and decoded together.

### Shard Size

The number of bytes in each shard. Recommended initial values are `4096` or `16384` bytes.

### Payload Length

The exact original payload length in bytes. This is required because the final data shard may be padded before Reed-Solomon encoding.

## Configurable Recovery Strength

The amount of parity should be configurable. However, the file should store exact Reed-Solomon parameters, not just a named preset.

Recommended user-facing presets:

| Preset | Data Shards | Parity Shards | Approx. Overhead | Recovery Capability |
|---|---:|---:|---:|---|
| None | 0 | 0 | 0% | No parity recovery |
| Light | 20 | 1 | 5% | Repairs up to 1 bad shard per group |
| Standard | 20 | 2 | 10% | Repairs up to 2 bad shards per group |
| Strong | 20 | 4 | 20% | Repairs up to 4 bad shards per group |
| Archive | 20 | 6 | 30% | Repairs up to 6 bad shards per group |

The UI may present these presets, but the file must store the resolved values:

```text
data_shards = 20
parity_shards = 2
shard_size = 4096
```

This avoids ambiguity if a future version changes what “Standard” means.

## Do Not Describe Recovery as “Can Recover 10% Bad Data”

Reed-Solomon recovery is shard-based, not byte-percentage-based.

Avoid wording like:

```text
Can recover from 10% bad data.
```

Better wording:

```text
Adds about 10% recovery data and can repair up to 2 corrupted shards per recovery group.
```

This is more accurate because the recoverable damage depends on how corruption is distributed across shards and recovery groups.

## Header Requirements

The header should be fixed-size, binary, canonical, and explicitly versioned. It should describe only the wrapper format and recovery configuration.

The header should include:

- Magic bytes identifying the file as an Akhsia wrapped file.
- Wrapper format version.
- Header size.
- Payload offset and length.
- Header recovery block offset and length.
- Primary checksum table offset and length.
- Backup checksum table offset and length.
- Recovery/parity offset and length.
- Footer offset.
- Checksum algorithm.
- Recovery algorithm.
- Reed-Solomon data shard count.
- Reed-Solomon parity shard count.
- Shard size.
- Recovery group count.
- Whole-payload hash.
- Checksum table hash.
- Header integrity hash or checksum.
- Reserved bytes for future expansion.

Example conceptual Rust type:

```rust
struct AkhHeaderV1 {
    magic: [u8; 8],              // Exactly b"AKHWRAP1"
    wrapper_version: u16,        // 1
    header_size: u16,

    flags: u32,

    payload_offset: u64,
    payload_length: u64,

    header_recovery_offset: u64,
    header_recovery_length: u64,

    checksum_table_primary_offset: u64,
    checksum_table_primary_length: u64,

    checksum_table_backup_offset: u64,
    checksum_table_backup_length: u64,

    recovery_offset: u64,
    recovery_length: u64,

    footer_offset: u64,

    checksum_type: u16,          // Example: 1 = BLAKE3
    recovery_type: u16,          // Example: 2 = Reed-Solomon

    data_shards: u16,            // Example: 20
    parity_shards: u16,          // Example: 2
    shard_size: u32,             // Example: 4096

    recovery_group_count: u64,

    payload_hash: [u8; 32],      // Whole original payload hash
    checksum_table_hash: [u8; 32],
    header_recovery_hash: [u8; 32],
    header_hash: [u8; 32],       // Hash of header with this field zeroed

    reserved: [u8; 4],
}
```

Important implementation requirement: do not serialize this by transmuting the Rust struct directly. Each field should be written explicitly using a defined byte order, preferably little-endian.

The header recovery block should be a fixed-size repair block derived from the serialized header bytes. Its purpose is to let the reader reconstruct the canonical header if the front of the file is damaged, without storing a second full header copy.

## Footer Requirements

The footer should be fixed-size, binary, and independently validated. It should act as a compact trailer and end-of-file sentinel, not as a full duplicate of the header.

The footer should include:

- Footer magic bytes.
- Wrapper format version.
- Footer size.
- Total file length.
- Whole-payload hash.
- Checksum table hash.
- Header hash.
- Header recovery block hash.
- Footer integrity hash or checksum.
- Reserved bytes for future expansion.

Example conceptual Rust type:

```rust
struct AkhFooterV1 {
    magic: [u8; 8],              // Exactly b"AKHENDV1"
    wrapper_version: u16,
    footer_size: u16,

    file_length: u64,

    payload_hash: [u8; 32],
    checksum_table_hash: [u8; 32],
    header_hash: [u8; 32],
    header_recovery_hash: [u8; 32],
    footer_hash: [u8; 32],       // Hash of footer with this field zeroed

    reserved: [u8; 12],
}
```

## V1 Wire Format

All multi-byte integers in v1 are written and read as little-endian.

All byte offsets are absolute file offsets from the start of the `.akh` file.

All hashes are 32-byte BLAKE3-256 digests.

### Header Byte Layout

The v1 header is exactly 256 bytes.

| Offset | Field | Type | Bytes | Encoding | Meaning |
|---|---|---:|---:|---|---|
| `0x00` | `magic` | `[u8; 8]` | 8 | ASCII bytes | Must equal `AKHWRAP1` |
| `0x08` | `wrapper_version` | `u16` | 2 | LE | Must equal `1` |
| `0x0A` | `header_size` | `u16` | 2 | LE | Must equal `256` |
| `0x0C` | `flags` | `u32` | 4 | LE | Reserved for future use; must be `0` in v1 |
| `0x10` | `payload_offset` | `u64` | 8 | LE | Absolute offset of the payload data region |
| `0x18` | `payload_length` | `u64` | 8 | LE | Exact payload length in bytes after recovery/truncation |
| `0x20` | `header_recovery_offset` | `u64` | 8 | LE | Absolute offset of the 256-byte header recovery block |
| `0x28` | `header_recovery_length` | `u64` | 8 | LE | Must equal `256` |
| `0x30` | `checksum_table_primary_offset` | `u64` | 8 | LE | Absolute offset of the primary checksum table copy |
| `0x38` | `checksum_table_primary_length` | `u64` | 8 | LE | Length in bytes of the primary checksum table copy |
| `0x40` | `checksum_table_backup_offset` | `u64` | 8 | LE | Absolute offset of the backup checksum table copy |
| `0x48` | `checksum_table_backup_length` | `u64` | 8 | LE | Length in bytes of the backup checksum table copy |
| `0x50` | `recovery_offset` | `u64` | 8 | LE | Absolute offset of the Reed-Solomon parity region |
| `0x58` | `recovery_length` | `u64` | 8 | LE | Length in bytes of the parity region |
| `0x60` | `footer_offset` | `u64` | 8 | LE | Absolute offset of the footer |
| `0x68` | `checksum_type` | `u16` | 2 | LE | Must equal `1` for BLAKE3-256 in v1 |
| `0x6A` | `recovery_type` | `u16` | 2 | LE | Must equal `2` for Reed-Solomon in v1 |
| `0x6C` | `data_shards` | `u16` | 2 | LE | Number of data shards per recovery group |
| `0x6E` | `parity_shards` | `u16` | 2 | LE | Number of parity shards per recovery group |
| `0x70` | `shard_size` | `u32` | 4 | LE | Size of each shard in bytes |
| `0x74` | `recovery_group_count` | `u64` | 8 | LE | Number of recovery groups in the file |
| `0x7C` | `payload_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the exact payload bytes |
| `0x9C` | `checksum_table_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the canonical checksum-table payload |
| `0xBC` | `header_recovery_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the header recovery block |
| `0xDC` | `header_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the serialized header with this field zeroed |
| `0xFC` | `reserved` | `[u8; 4]` | 4 | Zero bytes | Must be zero in v1 |

### Header Recovery Block

The header recovery block is exactly 256 bytes.

- It is the Reed-Solomon parity block for the serialized 256-byte header.
- It is treated as raw bytes, not as a nested struct.
- It is produced by encoding the serialized header as one fixed-size data shard and computing one fixed-size parity shard of the same size.
- The reader may use it to reconstruct the header if the header bytes are damaged but the recovery block is intact.
- The reader must validate `header_recovery_hash` before trusting the recovery block.

### Primary and Backup Checksum Tables

The checksum tables are raw arrays of `ShardChecksumEntryV1`.

- Each table copy stores the same entries in the same order.
- Each entry is exactly 64 bytes.
- The table length must be a multiple of 64.
- The expected number of entries is `recovery_group_count * (data_shards + parity_shards)`.
- The primary and backup copies must have identical logical content.

### Shard Checksum Entry Layout

Each checksum entry is exactly 64 bytes.

| Offset | Field | Type | Bytes | Encoding | Meaning |
|---|---|---:|---:|---|---|
| `0x00` | `group_index` | `u64` | 8 | LE | Recovery group number starting at `0` |
| `0x08` | `shard_index` | `u16` | 2 | LE | Shard number within the group |
| `0x0A` | `shard_role` | `u8` | 1 | Raw value | `0 = data`, `1 = parity` |
| `0x0B` | `reserved0` | `u8` | 1 | Zero bytes | Must be zero in v1 |
| `0x0C` | `shard_offset` | `u64` | 8 | LE | Absolute file offset of the shard bytes |
| `0x14` | `shard_length` | `u32` | 4 | LE | Stored shard length in bytes |
| `0x18` | `checksum` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the shard bytes |
| `0x38` | `reserved1` | `[u8; 8]` | 8 | Zero bytes | Must be zero in v1 |

### Footer Byte Layout

The v1 footer is exactly 192 bytes.

| Offset | Field | Type | Bytes | Encoding | Meaning |
|---|---|---:|---:|---|---|
| `0x00` | `magic` | `[u8; 8]` | 8 | ASCII bytes | Must equal `AKHENDV1` |
| `0x08` | `wrapper_version` | `u16` | 2 | LE | Must equal `1` |
| `0x0A` | `footer_size` | `u16` | 2 | LE | Must equal `192` |
| `0x0C` | `file_length` | `u64` | 8 | LE | Total file length in bytes |
| `0x14` | `payload_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the exact payload bytes |
| `0x34` | `checksum_table_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the canonical checksum-table payload |
| `0x54` | `header_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the serialized header with its hash field zeroed |
| `0x74` | `header_recovery_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the 256-byte header recovery block |
| `0x94` | `footer_hash` | `[u8; 32]` | 32 | Raw bytes | BLAKE3-256 of the serialized footer with this field zeroed |
| `0xB4` | `reserved` | `[u8; 12]` | 12 | Zero bytes | Must be zero in v1 |

### File Placement Rules

The file layout for v1 should be deterministic:

- The header starts at offset `0`.
- The header recovery block starts immediately after the 256-byte header, at offset `0x100`.
- The payload region starts at the next 4 KiB boundary after the header recovery block. In v1 that means offset `0x1000`.
- The primary checksum table follows the payload region.
- The Reed-Solomon parity region follows the primary checksum table.
- The backup checksum table follows the parity region.
- The footer occupies the last 192 bytes of the file.
- Any unused gaps between regions must be filled with zero bytes.

### Rust Types and Function Signatures

The wrapper code should define these exact public types for v1:

```rust
pub struct RecoveryConfigV1 {
    pub data_shards: u16,
    pub parity_shards: u16,
    pub shard_size: u32,
}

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

pub enum ReadStatus {
    Clean,
    Recovered,
    PartiallyRecovered,
    Failed,
}

pub struct WrappedReadResult {
    pub payload: Vec<u8>,
    pub status: ReadStatus,
    pub repaired_groups: Vec<u64>,
    pub repaired_shards: Vec<(u64, u16)>,
    pub warnings: Vec<String>,
}

pub type AkhHeaderRecoveryBlockV1 = [u8; 256];

pub enum WrapperError {
    NotWrapped,
    UnsupportedVersion(u16),
    InvalidHeader,
    InvalidHeaderRecoveryBlock,
    InvalidFooter,
    InvalidChecksumTable,
    CorruptButRecoverable,
    CorruptBeyondRecovery,
    PayloadTooLarge,
    PayloadHashMismatch,
    PayloadDecodeFailed,
    Io,
}

pub fn read_unversioned_akh(path: &Path) -> Result<WrappedReadResult, WrapperError>;
pub fn read_v1_akh(path: &Path) -> Result<WrappedReadResult, WrapperError>;
pub fn write_v1_akh(
    path: &Path,
    payload: &[u8],
    config: RecoveryConfigV1,
) -> Result<(), WrapperError>;
```

The wrapper module should also expose internal helpers for explicit serialization:

```rust
fn encode_header_v1(header: &AkhHeaderV1) -> [u8; 256];
fn decode_header_v1(bytes: &[u8; 256]) -> Result<AkhHeaderV1, WrapperError>;
fn encode_footer_v1(footer: &AkhFooterV1) -> [u8; 192];
fn decode_footer_v1(bytes: &[u8; 192]) -> Result<AkhFooterV1, WrapperError>;
fn build_header_recovery_block(header_bytes: &[u8; 256]) -> [u8; 256];
fn encode_checksum_table(entries: &[ShardChecksumEntryV1]) -> Vec<u8>;
fn decode_checksum_table(
    bytes: &[u8],
    expected_entry_count: usize,
) -> Result<Vec<ShardChecksumEntryV1>, WrapperError>;
```

The wrapper module should remain independent from the report JSON schema code.

## Header Recovery and Footer Validation

When reading a file, the wrapper should validate the header, the header recovery block, and the footer.

Recommended behavior:

```text
If the header is valid:
  Use the header values.

If the header is damaged but the header recovery block is valid:
  Reconstruct the header and use the repaired values.

If the footer is valid:
  Use it as a trailing validation anchor.

If the footer is damaged or missing but the header is valid or repairable:
  Continue with a warning and rely on the header path.

If the footer's stored header hash does not match the header's computed hash:
  Treat the file as corrupted or tampered and fail closed.
```

The footer should not compete with the header for authority. Its job is to confirm the file tail, confirm the stored hashes, and detect truncation or replacement errors.

## Checksum Table

Reed-Solomon recovery requires the reader to know which shards are bad or missing. Therefore, each shard should have its own checksum.

The checksum table should include entries for both data shards and parity shards.

The checksum table itself should be stored twice:

- a primary copy near the front of the file
- a backup copy near the end of the file

Both copies should contain the same entries in the same order and each copy should have its own hash in the wrapper metadata. If one copy is unreadable, the reader should fall back to the other copy. If both copies are available, the reader should prefer the copy whose hash matches and whose offsets are consistent with the header.

A conceptual checksum entry:

```rust
struct ShardChecksumEntryV1 {
    group_index: u64,
    shard_index: u16,
    shard_role: u8,             // 0 = data, 1 = parity
    reserved: u8,
    shard_offset: u64,
    shard_length: u32,
    checksum: [u8; 32],         // For BLAKE3 or SHA-256
}
```

The exact structure can be optimized, but the table must let the reader:

1. Locate each shard.
2. Verify each shard independently.
3. Mark corrupted shards as erasures.
4. Pass the erasure list to the Reed-Solomon decoder.

The table copy itself is not the source of truth for the file layout. The header and footer should be sufficient to recover the table locations even if one copy is damaged.

## Recommended Checksum Algorithm

BLAKE3 is a good default for this wrapper because it is fast and provides a strong content hash.

Recommended v1 setting:

```text
checksum_type = BLAKE3
checksum_length = 32 bytes
```

A CRC32C may be useful for quick internal checks, but the shard and whole-payload hashes should use a stronger hash.

## Recovery Type Values

The wrapper should reserve numeric recovery type values.

Suggested values:

```text
0 = none
1 = duplicate_shards
2 = reed_solomon
3 = external_parity
```

For this design, v1 should use:

```text
recovery_type = 2
```

## Checksum Type Values

Suggested checksum type values:

```text
0 = none
1 = blake3_256
2 = sha256
3 = crc32c
```

For this design, v1 should use:

```text
checksum_type = 1
```

## Payload and Padding Rules

The original payload length must be stored exactly.

The payload may not perfectly fill the final data shard. The final shard should be padded with zero bytes before Reed-Solomon parity is generated.

On read:

1. Reconstruct all data shards.
2. Concatenate data shards in order.
3. Truncate the result to `payload_length`.
4. Verify the whole-payload hash.
5. Return the exact payload bytes.

The padding bytes are not part of the returned payload.

## Suggested Data Layout

One practical physical layout is:

```text
0x00000000  Header
0x00001000  Data shards
...         Checksum table
...         Parity shards
EOF-...     Footer
```

Aligning major regions to predictable boundaries, such as 4096 bytes, can make inspection and recovery easier.

A more detailed layout:

```text
Header
Data Region
  Group 0
    Data shard 0
    Data shard 1
    ...
    Data shard 19
  Group 1
    Data shard 0
    Data shard 1
    ...
    Data shard 19

Checksum Table
  Primary copy
    Checksums for all data shards
    Checksums for all parity shards
  Backup copy
    Checksums for all data shards
    Checksums for all parity shards

Recovery Region
  Group 0
    Parity shard 0
    Parity shard 1
  Group 1
    Parity shard 0
    Parity shard 1

Footer
```

This keeps the primary payload area mostly contiguous while placing parity data near the end of the file.

## Read Flow

The wrapper read function should follow this general process:

```text
1. Read and validate the header.
2. Read and validate the footer.
3. Resolve the wrapper configuration from valid metadata.
4. Locate the header recovery block, data shards, primary checksum table, backup checksum table, parity shards, and footer.
5. Validate the header recovery block and repair the header if needed.
6. Validate the two checksum-table copies.
7. Choose the best checksum-table copy or merge the available entries if the plan defines a safe merge rule.
8. Verify every data shard checksum.
9. Verify every parity shard checksum.
10. Mark invalid shards as erasures.
11. For each recovery group, use Reed-Solomon to reconstruct missing or damaged shards if possible.
12. Reassemble data shards in order.
13. Truncate to the original payload length.
14. Verify the whole-payload hash.
15. Return the payload bytes and recovery status.
```

## Read Result Status

The read API should return more than just the payload. It should also report whether recovery was needed.

Example:

```rust
enum ReadStatus {
    Clean,
    Recovered,
    PartiallyRecovered,
    Failed,
}

struct WrappedReadResult {
    payload: Vec<u8>,
    status: ReadStatus,
    repaired_groups: Vec<u64>,
    repaired_shards: Vec<(u64, u16)>,
    warnings: Vec<String>,
}
```

Recommended behavior:

```text
Clean:
  All data shards validated and no repair was needed.

Recovered:
  One or more shards were repaired and the final payload hash matched.

PartiallyRecovered:
  Some recovery was possible, but the final payload hash did not match.
  This may not be useful for JSON, but it may be useful for diagnostics.

Failed:
  Recovery was not possible.
```

For normal report loading, Akhsia should only parse the JSON automatically when the result is `Clean` or `Recovered`.

## Write Flow

The wrapper write function should follow this general process:

```text
1. Accept raw payload bytes.
2. Select or receive the recovery configuration.
3. Split the payload into data shards.
4. Pad the final shard if needed.
5. Group data shards into recovery groups.
6. Generate Reed-Solomon parity shards for each group.
7. Generate per-shard checksums.
8. Generate whole-payload hash.
9. Build the header.
10. Build the header recovery block.
11. Build the primary and backup checksum tables.
12. Build the footer.
13. Write the complete file to a temporary path.
14. Flush and fsync the file.
15. Atomically replace the destination file.
16. Fsync the containing directory where supported.
```

The application should not overwrite an existing valid `.akh` file in place.

## Atomic Save Requirement

Internal parity helps with bit rot and localized corruption, but it does not fully protect against interrupted writes. The save process should use atomic replacement.

Recommended save behavior:

```text
1. Write the new file to `report.akh.tmp`.
2. Flush buffered writes.
3. Fsync the temporary file.
4. Rename or replace the temporary file over `report.akh`.
5. Fsync the containing directory where the platform supports it.
```

On Windows, care is needed to use the correct replace behavior. The important rule is that Akhsia should avoid destroying the previous valid file until the replacement file has been fully written.

## Wrapper Versioning Policy

The wrapper version describes the binary container only.

Examples of wrapper-level changes:

- Header layout changes.
- Footer layout changes.
- New recovery algorithm.
- New checksum algorithm.
- Different checksum table format.
- Optional compression flag.
- Different alignment rules.

Examples of payload-level changes that should not require a wrapper version change:

- New report JSON fields.
- Removed report JSON fields.
- Renamed report JSON fields.
- New page layout model.
- New chart configuration.
- New export settings.

The JSON payload should carry its own report schema version internally. For Akhsia, that means the wrapper should continue to store the existing report JSON as opaque bytes, and the report layer should continue using its own `format_version` field inside that JSON payload.

## Forward Compatibility

The header and footer should include reserved bytes so future versions can add fields without immediately requiring a completely different layout.

Rules:

- Unknown wrapper versions should fail safely.
- Known wrapper versions with unknown flags should fail unless the flag is explicitly marked as safe to ignore.
- Reserved bytes should be written as zero.
- Readers should not depend on reserved bytes being meaningful.

## Recommended Version 1 Defaults

Recommended v1 defaults:

```text
wrapper_version = 1
compression = none
checksum_type = blake3_256
recovery_type = reed_solomon
data_shards = 20
parity_shards = 2
shard_size = 4096
```

This creates about 10% parity overhead and can repair up to 2 corrupted shards per recovery group.

Optional presets:

```text
None:
  recovery_type = none

Light:
  data_shards = 20
  parity_shards = 1
  shard_size = 4096

Standard:
  data_shards = 20
  parity_shards = 2
  shard_size = 4096

Strong:
  data_shards = 20
  parity_shards = 4
  shard_size = 4096

Archive:
  data_shards = 20
  parity_shards = 6
  shard_size = 4096
```

## Error Handling Requirements

The wrapper should produce clear errors for:

- Invalid magic bytes.
- Unsupported wrapper version.
- Unsupported recovery type.
- Unsupported checksum type.
- Invalid header checksum.
- Invalid header recovery block.
- Invalid footer checksum.
- Invalid offsets or lengths.
- Missing checksum table.
- Too many corrupted shards in a recovery group.
- Final payload hash mismatch after recovery.

The error should distinguish between:

```text
The file is not an Akhsia wrapped file.
The file is an Akhsia wrapped file but uses an unsupported wrapper version.
The file appears corrupted but may be recoverable.
The file is corrupted beyond the configured recovery capacity.
```

## Security and Robustness Notes

The reader must treat all offsets and lengths as untrusted.

Required validations:

- Offsets must be within file length.
- Length calculations must use checked arithmetic.
- Shard counts must be within supported limits.
- `data_shards` and `parity_shards` must be nonzero for Reed-Solomon recovery.
- `payload_length` must not exceed 100 MiB for v1.
- The checksum table length must match the expected number of entries.
- The recovery region length must match the expected parity shard layout.

Do not allocate memory directly from untrusted file values without enforcing limits.

## Implementation Notes for Rust

Recommended Rust implementation approach:

- Define explicit serialization and deserialization functions for header/footer fields.
- Use little-endian encoding for numeric fields.
- Use fixed-width integer types only (`u16`, `u32`, `u64`, etc.).
- Do not use `usize` or `isize` in the on-disk format.
- Use a crate such as `blake3` for hashing.
- Use a Reed-Solomon crate that supports erasure recovery.
- Avoid `unsafe` struct transmutation for on-disk types.
- Use checked integer arithmetic for offsets and lengths.
- Keep the wrapper module independent from report schema modules.

Suggested module split:

```text
akh_wrapper/
├── mod.rs
├── header.rs
├── footer.rs
├── checksum.rs
├── reed_solomon.rs
├── read.rs
├── write.rs
└── errors.rs
```

The report code should call the wrapper module but the wrapper module should not call the report code.

## Implementation Targets

The first implementation pass should touch these paths:

- `src/report_storage.rs`
  - replace direct JSON file I/O with wrapper-aware read/write calls
  - keep legacy JSON fallback logic here or in a thin helper that `report_storage` owns
- `src/akh_wrapper.rs` or `src/akh_wrapper/mod.rs`
  - new wrapper entrypoint module
- `src/akh_wrapper/header.rs`
  - `AkhHeaderV1`, header serialization, header recovery block generation
- `src/akh_wrapper/footer.rs`
  - `AkhFooterV1`, footer serialization
- `src/akh_wrapper/checksum.rs`
  - `ShardChecksumEntryV1` and checksum-table serialization
- `src/akh_wrapper/reed_solomon.rs`
  - shard splitting, parity generation, parity recovery
- `src/akh_wrapper/read.rs`
  - `read_unversioned_akh`, `read_v1_akh`
- `src/akh_wrapper/write.rs`
  - `write_v1_akh`
- `src/akh_wrapper/errors.rs`
  - `WrapperError`
- `tests/`
  - fixtures for legacy JSON, valid v1 wrapper files, and corrupted/recoverable v1 files

## Summary

The proposed `.akh` file format should be an uncompressed, payload-agnostic, Reed-Solomon-protected binary wrapper.

Key properties:

- Stores raw payload bytes, currently JSON text.
- Keeps wrapper versioning separate from JSON schema versioning.
- Stores exact recovery parameters in both header and footer.
- Uses configurable Reed-Solomon parity.
- Uses per-shard checksums to identify corrupted shards.
- Uses a whole-payload hash to verify final recovery.
- Avoids compression in version 1.
- Uses atomic save behavior to avoid damaging existing valid files.

The most important architectural rule is that the wrapper should not know what the JSON means. It should only recover and return bytes. Akhsia can then parse, validate, and migrate the JSON payload as a separate application-layer concern.
