//! What a worker may use (RFC 046, job S1). The numbers live here and nowhere else.

use std::time::Duration;

/// How long one request may run: **30 s**. RFC 046 P0 (Q5, decision 1): 15 times the slowest of
/// the 1,800 real files measured (2 s), room for a slower machine, and Cancel is there for the
/// impatient. Past it the parent kills the worker.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);

/// How much memory one worker may hold, as the kernel reports it (`VmRSS`): **1 GiB**. RFC 046 P0
/// (Q5, decision 2): 12 times the most any of those files used, and 5 times the largest picture an
/// SVG may carry (RFC 045). Linux only: `std` cannot read another process's memory elsewhere, so on
/// Windows there is the time limit and Cancel but no memory limit (RFC 046, "P0 result", item 6).
#[cfg(target_os = "linux")]
pub const MEMORY_LIMIT_KIB: u64 = 1024 * 1024;

/// How often the parent looks at the clock, the stop flag and the worker's memory. At 5 ms the
/// fastest growth seen (6 GB/s, a filter) overshot the limit by at most 100 MB (P0, Q2).
pub const POLL: Duration = Duration::from_millis(5);

/// The limits one request runs under.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    /// Resident memory at which the worker is stopped, in KiB. Not on Windows, see above.
    #[cfg(target_os = "linux")]
    pub memory_kib: u64,
    pub poll: Duration,
}

impl Limits {
    /// The limits of the program.
    pub const fn standard() -> Self {
        Self {
            time: TIME_LIMIT,
            #[cfg(target_os = "linux")]
            memory_kib: MEMORY_LIMIT_KIB,
            poll: POLL,
        }
    }
}
