//! The memory the host has free, which limits how many render workers the pool may run.

use std::time::{Duration, Instant};

/// How long a reading is kept before the host's memory is read again.
const READING_LIFETIME: Duration = Duration::from_secs(1);

/// Returns the memory available for new work, in bytes, when the host can tell.
///
/// On Linux this is `MemAvailable` from `/proc/meminfo`. Other systems report nothing, and the pool then assumes
/// a modest number of workers.
pub(crate) fn available_memory_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| parse_mem_available(&text))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Reads `MemAvailable` out of the text of `/proc/meminfo`, which reports it in kibibytes.
fn parse_mem_available(text: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.starts_with("MemAvailable:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// Keeps the last reading of the host's memory, so that the pool does not read it for every task.
#[derive(Default)]
pub(crate) struct MemoryReading {
    last: Option<(Instant, Option<u64>)>,
}

impl MemoryReading {
    /// The free memory now, read again when the last reading is older than a second.
    pub(crate) fn free_bytes(&mut self) -> Option<u64> {
        self.free_bytes_at(Instant::now(), available_memory_bytes)
    }

    fn free_bytes_at(&mut self, now: Instant, read: impl FnOnce() -> Option<u64>) -> Option<u64> {
        match self.last {
            Some((at, bytes)) if now.duration_since(at) < READING_LIFETIME => bytes,
            _ => {
                let bytes = read();
                self.last = Some((now, bytes));
                bytes
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mem_available_is_read_in_bytes() {
        let text = "MemTotal:       16000000 kB\nMemFree:         1000000 kB\nMemAvailable:    8000000 kB\n";
        assert_eq!(parse_mem_available(text), Some(8_000_000 * 1024));
    }

    #[test]
    fn a_missing_or_bad_line_reads_as_unknown() {
        assert_eq!(parse_mem_available("MemTotal: 1 kB\n"), None);
        assert_eq!(parse_mem_available("MemAvailable: lots kB\n"), None);
    }

    #[test]
    fn a_reading_is_kept_for_a_second() {
        let start = Instant::now();
        let mut reading = MemoryReading::default();
        let mut reads = 0;
        let mut read = || {
            reads += 1;
            Some(1)
        };
        assert_eq!(reading.free_bytes_at(start, &mut read), Some(1));
        assert_eq!(reading.free_bytes_at(start + Duration::from_millis(500), &mut read), Some(1));
        assert_eq!(reading.free_bytes_at(start + Duration::from_secs(2), &mut read), Some(1));
        assert_eq!(reads, 2);
    }
}
