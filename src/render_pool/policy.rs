//! How many render workers the pool should have running.

/// The most workers the pool runs at once, so that rendering leaves the rest of the machine to the user.
pub(crate) const MAX_WORKERS: usize = 8;

/// The memory a worker is expected to need while it renders a page. A large page can need more, which the
/// pool does not limit; this is the estimate used to decide how many workers the free memory allows.
pub(crate) const WORKER_BYTES: u64 = 512 * 1024 * 1024;

/// The number of workers to assume when the free memory cannot be read.
const WORKERS_WITHOUT_MEMORY_INFO: usize = 2;

/// How many workers should be running for `pending` tasks, given the free memory, the logical processors and the
/// workers the pool is allowed to use at its least.
///
/// There is never more worker than task, never more than the processors leave free for the interface (one is
/// always kept), and never more than half of the free memory can hold. When tasks are pending there is at least
/// one worker, so that work is never waiting for nothing to run it.
pub(crate) fn worker_count(pending: usize, free_bytes: Option<u64>, processors: usize) -> usize {
    if pending == 0 {
        return 0;
    }
    let processor_limit = processors.saturating_sub(1).max(1);
    let memory_limit = match free_bytes {
        Some(free) => usize::try_from((free / 2) / WORKER_BYTES).unwrap_or(usize::MAX).max(1),
        None => WORKERS_WITHOUT_MEMORY_INFO,
    };
    pending.min(processor_limit).min(memory_limit).min(MAX_WORKERS).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn nothing_pending_needs_no_workers() {
        assert_eq!(worker_count(0, Some(16 * GIB), 8), 0);
    }

    #[test]
    fn one_page_is_rendered_by_one_worker() {
        assert_eq!(worker_count(1, Some(16 * GIB), 8), 1);
    }

    #[test]
    fn workers_follow_the_pending_pages_up_to_the_limits() {
        assert_eq!(worker_count(3, Some(16 * GIB), 8), 3);
        assert_eq!(worker_count(100, Some(16 * GIB), 16), MAX_WORKERS);
    }

    #[test]
    fn one_processor_is_left_for_the_interface() {
        assert_eq!(worker_count(100, Some(16 * GIB), 4), 3);
        assert_eq!(worker_count(100, Some(16 * GIB), 1), 1);
    }

    #[test]
    fn low_free_memory_limits_the_workers_but_never_below_one() {
        // Half of 2 GiB is 1 GiB, enough for two workers of 512 MiB each.
        assert_eq!(worker_count(100, Some(2 * GIB), 16), 2);
        assert_eq!(worker_count(100, Some(100 * 1024 * 1024), 16), 1);
    }

    #[test]
    fn without_memory_information_two_workers_are_assumed() {
        assert_eq!(worker_count(100, None, 16), WORKERS_WITHOUT_MEMORY_INFO);
        assert_eq!(worker_count(1, None, 16), 1);
    }
}
