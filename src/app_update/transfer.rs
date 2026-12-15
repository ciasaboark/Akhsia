//! Talking to the release server: reading the manifest, downloading a release file, and checking its signature.
//!
//! Every package goes through these functions, so a release file is always checked the same way before anything is
//! written to disk or run: against the public key built into the program, with the signature from the manifest.

use std::io::Read;
use std::time::Duration;

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use super::manifest::Manifest;

/// The public key that release files are signed with, as base64 of the minisign public key file.
const PUBLIC_KEY: &str = include_str!("../../packaging/update/akhsia-update.pub");
/// How long reading the manifest may take.
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(60);
/// How long a download may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(900);
/// The largest manifest that is read.
const MAX_MANIFEST: u64 = 1024 * 1024;
/// A release file larger than this is refused rather than downloaded.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;

/// Reads the release manifest at `url`.
pub(crate) fn fetch_manifest(url: &str) -> Result<Manifest, String> {
    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(MANIFEST_TIMEOUT))
        .build()
        .call()
        .map_err(|error| format!("could not reach the release server: {error}"))?;
    let text = response
        .body_mut()
        .with_config()
        .limit(MAX_MANIFEST)
        .read_to_string()
        .map_err(|error| format!("the release manifest could not be downloaded: {error}"))?;
    Manifest::parse(&text)
}

/// Downloads a release file. `progress` is told each chunk as it arrives, with the total size when the server gives one.
pub(crate) fn download(url: &str, progress: impl Fn(usize, Option<u64>)) -> Result<Vec<u8>, String> {
    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .build()
        .call()
        .map_err(|error| format!("could not download the release: {error}"))?;
    let total = response.body().content_length();
    if total.is_some_and(|total| total > MAX_DOWNLOAD) {
        return Err(format!("the release is larger than {MAX_DOWNLOAD} bytes, so it was not downloaded"));
    }
    let mut reader = response.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut chunk).map_err(|error| format!("the release download failed: {error}"))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
        progress(read, total);
    }
    Ok(bytes)
}

/// Checks a release file against the key built into the program. A file that is unsigned, signed by another key, or
/// changed after signing is refused.
pub(crate) fn verify(bytes: &[u8], signature_base64: &str) -> Result<(), String> {
    verify_with_key(PUBLIC_KEY, bytes, signature_base64)
}

fn verify_with_key(public_key_base64: &str, bytes: &[u8], signature_base64: &str) -> Result<(), String> {
    let key_text = decode_base64(public_key_base64.trim())?;
    let key = PublicKey::decode(&key_text).map_err(|error| format!("the built-in public key cannot be read: {error}"))?;
    let signature_text = decode_base64(signature_base64.trim())?;
    let signature = Signature::decode(&signature_text)
        .map_err(|error| format!("the release signature cannot be read: {error}"))?;
    key.verify(bytes, &signature, true)
        .map_err(|error| format!("the release signature does not match, so the release was not installed: {error}"))
}

fn decode_base64(text: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|error| format!("base64 could not be decoded: {error}"))?;
    String::from_utf8(bytes).map_err(|error| format!("base64 is not text: {error}"))
}

/// The SHA-256 of a release file, as lowercase hex. The loop guard records attempts by it.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // A test key pair that exists only for these tests, and a file signed with it by `cargo packager signer sign`.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDA0QTZFOUFDNzc0NjZENEQKUldSTmJVWjNyT21tQk5rQy9ZQkE2WXczNFMyRFd4VENMSTJzdkZHRVFzQWpKMG50ZTBEVVYyZWEK";
    const SIGNED: &[u8] = b"Akhsia update signature test\n";
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIGNhcmdvLXBhY2thZ2VyIHNlY3JldCBrZXkKUlVSTmJVWjNyT21tQk0rdUU2R1dURyt5bWlHYmtIUk00VzQvMXNmL0lYSGxlYkthZnluZjA5WjJ5dExma0pMOVFBZko1anYzRDh0cUdUNGZ6N2lEVEs3SHY5SS9JODVpTHdRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3MzEzMDI4CWZpbGU6ZGF0YS50eHQKcXNkMXdtNU9taEFFNm5oRmlIZGdMTjVkaHBvVVFSTlJYdGh3QnlNY2dvc0J4R052cjdMMDdOL2dtQ3RINzdaSkRUbHZUSEF1ZXk0RnFjV01xaWQ0Q1E9PQo=";

    #[test]
    fn a_file_signed_with_the_key_is_accepted() {
        verify_with_key(TEST_KEY, SIGNED, SIGNATURE).unwrap();
    }

    #[test]
    fn a_changed_file_is_refused() {
        let mut changed = SIGNED.to_vec();
        changed[0] ^= 1;
        assert!(verify_with_key(TEST_KEY, &changed, SIGNATURE).is_err());
    }

    #[test]
    fn a_missing_or_garbled_signature_is_refused() {
        assert!(verify_with_key(TEST_KEY, SIGNED, "").is_err());
        assert!(verify_with_key(TEST_KEY, SIGNED, "bm90IGEgc2lnbmF0dXJl").is_err());
    }

    #[test]
    fn the_built_in_key_can_be_read() {
        let text = decode_base64(PUBLIC_KEY.trim()).unwrap();
        PublicKey::decode(&text).unwrap();
    }

    #[test]
    fn sha256_is_lowercase_hex() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
