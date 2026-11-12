# Akhsia `.akh` Wrapper File Format

## Overview

This document describes the on-disk binary wrapper used for modern `.akh`
files. The wrapper stores the JSON report payload as an opaque byte blob and
adds redundancy metadata for recovery from localized corruption.

The wrapper format version is independent from the inner report JSON version.
The current wrapper version is `v1`.

## Compatibility Rules

- New saves use the wrapper format.
- Legacy unwrapped JSON `.akh` files remain readable on import.
- The inner payload is still the logical report JSON schema documented in
  [report-file-format.md](report-file-format.md).
- The wrapper layer must not interpret the report JSON structure beyond
  validating and forwarding the payload bytes.

## File Layout

The v1 wrapper stores regions in this order:

1. Header
2. Header recovery block
3. Padded payload data shards
4. Primary checksum table
5. Reed-Solomon parity region
6. Backup checksum table
7. Footer

All multibyte integers are little-endian.

## Fixed Sizes

- Header: 256 bytes
- Header recovery block: 256 bytes
- Footer: 192 bytes
- Checksum entry: 64 bytes
- Hashes: 32-byte BLAKE3-256 digests

## Header

The header is exactly 256 bytes and begins at file offset `0x0000`.

| Offset | Field | Size | Encoding | Meaning |
|---|---|---:|---|---|
| `0x00` | `magic` | 8 | ASCII bytes | Must equal `AKHWRAP1` |
| `0x08` | `wrapper_version` | 2 | LE `u16` | Must equal `1` |
| `0x0A` | `header_size` | 2 | LE `u16` | Must equal `256` |
| `0x0C` | `flags` | 4 | LE `u32` | Bit flags; see "Header flags" below |
| `0x10` | `payload_offset` | 8 | LE `u64` | Absolute payload start offset |
| `0x18` | `payload_length` | 8 | LE `u64` | Exact payload length in bytes |
| `0x20` | `header_recovery_offset` | 8 | LE `u64` | Absolute header recovery block offset |
| `0x28` | `header_recovery_length` | 8 | LE `u64` | Must equal `256` |
| `0x30` | `checksum_table_primary_offset` | 8 | LE `u64` | Primary checksum table offset |
| `0x38` | `checksum_table_primary_length` | 8 | LE `u64` | Primary checksum table length |
| `0x40` | `checksum_table_backup_offset` | 8 | LE `u64` | Backup checksum table offset |
| `0x48` | `checksum_table_backup_length` | 8 | LE `u64` | Backup checksum table length |
| `0x50` | `recovery_offset` | 8 | LE `u64` | Reed-Solomon parity region offset |
| `0x58` | `recovery_length` | 8 | LE `u64` | Parity region length |
| `0x60` | `footer_offset` | 8 | LE `u64` | Absolute footer offset |
| `0x68` | `checksum_type` | 2 | LE `u16` | Must equal `1` for BLAKE3-256 |
| `0x6A` | `recovery_type` | 2 | LE `u16` | Must equal `2` for Reed-Solomon |
| `0x6C` | `data_shards` | 2 | LE `u16` | Data shards per recovery group |
| `0x6E` | `parity_shards` | 2 | LE `u16` | Parity shards per recovery group |
| `0x70` | `shard_size` | 4 | LE `u32` | Size of each shard in bytes |
| `0x74` | `recovery_group_count` | 8 | LE `u64` | Number of recovery groups |
| `0x7C` | `payload_hash` | 32 | Raw bytes | BLAKE3-256 of the exact payload bytes |
| `0x9C` | `checksum_table_hash` | 32 | Raw bytes | BLAKE3-256 of the canonical checksum table |
| `0xBC` | `header_recovery_hash` | 32 | Raw bytes | BLAKE3-256 of the header recovery block |
| `0xDC` | `header_hash` | 32 | Raw bytes | BLAKE3-256 of the header with this field zeroed |
| `0xFC` | `reserved` | 4 | Zero bytes | Must be zero in v1 |

### Header flags

Version 1 files may set bits in `flags`. The header hash and the header recovery
block cover them like every other header field.

| Bit | Name | Meaning |
|---:|---|---|
| 0 | `template` | The payload is a page set template (`.akt`). When clear, the payload is a report (`.akh`). |

- Readers use only the bits they know. Any other bit is ignored, and a reader
  should report it once (Akhsia prints a message to stderr) rather than refuse the file.
- Writers of reports write `0`. Writers of templates write bit 0.
- The flag is the authority on what a file is. The extension is only a hint, and a
  reader must not open a template as a report or a report as a template.
- Bits 16 to 31 are reserved for flags a reader must understand. Ignoring such a
  bit would misread the payload, so none is defined yet; a future version that
  defines one will say so here.

## Header Recovery Block

The header recovery block is exactly 256 bytes and begins at the offset stored
in the header.

- It is treated as raw parity bytes, not as a nested struct.
- It is generated from the serialized header bytes.
- Readers may use it to reconstruct the canonical header when the header is
  corrupted but the recovery block remains intact.
- Readers must verify `header_recovery_hash` before trusting the block.

## Checksum Tables

The checksum tables are raw arrays of `ShardChecksumEntryV1`.

- The primary and backup tables store the same entries in the same order.
- Each entry is 64 bytes.
- Each entry records:
  - recovery-group index
  - shard index
  - shard role (`0 = data`, `1 = parity`)
  - shard offset
  - shard length
  - BLAKE3 checksum of the shard bytes

If one checksum-table copy is damaged, the reader should use the copy that still
matches the stored table hash.

## Payload and Parity Regions

- The payload region stores the padded data shards for each recovery group.
- The parity region stores the Reed-Solomon parity shards for each group.
- The payload bytes that the application sees are the exact payload bytes
  reconstructed from the data shards and truncated back to `payload_length`.

## Footer

The footer is exactly 192 bytes and lives at the end of the file.

| Offset | Field | Size | Encoding | Meaning |
|---|---|---:|---|---|
| `0x00` | `magic` | 8 | ASCII bytes | Must equal `AKHENDV1` |
| `0x08` | `wrapper_version` | 2 | LE `u16` | Must equal `1` |
| `0x0A` | `footer_size` | 2 | LE `u16` | Must equal `192` |
| `0x0C` | `file_length` | 8 | LE `u64` | Total file length in bytes |
| `0x14` | `payload_hash` | 32 | Raw bytes | Same BLAKE3-256 payload hash as the header |
| `0x34` | `checksum_table_hash` | 32 | Raw bytes | Same BLAKE3-256 checksum-table hash as the header |
| `0x54` | `header_hash` | 32 | Raw bytes | Same BLAKE3-256 header hash as the header |
| `0x74` | `header_recovery_hash` | 32 | Raw bytes | Same BLAKE3-256 header recovery hash as the header |
| `0x94` | `footer_hash` | 32 | Raw bytes | BLAKE3-256 of the footer with this field zeroed |
| `0xB4` | `reserved` | 12 | Zero bytes | Must be zero in v1 |

## Read Behavior

The reader should:

1. Check for the wrapper magic first.
2. Fall back to legacy JSON only when the file is not wrapped.
3. Validate header and footer magic, sizes, and hashes.
4. Validate the header recovery block hash.
5. Validate the checksum tables and choose the surviving copy if one is damaged.
6. Reconstruct corrupted shard groups using Reed-Solomon when needed.
7. Return the recovered payload bytes and the recovery status.

If the payload bytes recover but the inner JSON does not parse, opening the file
must fail.

## Write Behavior

The writer should:

1. Accept the JSON payload bytes.
2. Enforce the v1 payload size cap.
3. Split the payload into fixed-size data shards.
4. Generate parity shards for each recovery group.
5. Compute per-shard checksums.
6. Compute the payload, header, header-recovery, checksum-table, and footer
   hashes.
7. Write the wrapper to a temporary file.
8. Flush and atomically replace the target file.

## Notes

- The wrapper is a container format. The JSON report schema remains a separate
  concern.
- Human readability is intentionally reduced compared to the legacy raw JSON
  files, but the inner payload is still recoverable as JSON bytes.
