use std::fmt;

#[derive(Debug, Clone)]
pub struct TelemetryReport {
    pub peak_rss_mb: f64,
    pub cold_start_ms: f64,
    pub guard_ms: f64,
    pub memory_ms: f64,
    pub inference_ms: f64,
    pub total_ms: f64,
}

impl fmt::Display for TelemetryReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "┌────────────────────────────────────────────────────┐")?;
        writeln!(f, "│      FerroMote Resource & Latency Telemetry        │")?;
        writeln!(f, "├────────────────────────────────┬───────────────────┤")?;
        writeln!(f, "│ Peak RSS Memory                │ {:>14.2} MB │", self.peak_rss_mb)?;
        writeln!(f, "│ Cold-Start Overhead            │ {:>14.3} ms │", self.cold_start_ms)?;
        writeln!(f, "│ System-1 Guardrails (<1ms)     │ {:>14.3} ms │", self.guard_ms)?;
        writeln!(f, "│ SQLite FTS5 Memory Lookup      │ {:>14.3} ms │", self.memory_ms)?;
        writeln!(f, "│ Local Inference + Schema Check │ {:>14.3} ms │", self.inference_ms)?;
        writeln!(f, "├────────────────────────────────┼───────────────────┤")?;
        writeln!(f, "│ End-to-End Execution Time      │ {:>14.3} ms │", self.total_ms)?;
        write!(f, "└────────────────────────────────┴───────────────────┘")
    }
}

/// Reads process Peak Resident Set Size (RSS) in MiB using POSIX `getrusage(RUSAGE_SELF)`.
#[cfg(unix)]
pub fn peak_rss_mb() -> f64 {
    use std::os::raw::{c_int, c_long};

    #[repr(C)]
    #[derive(Default)]
    struct Timeval {
        tv_sec: c_long,
        tv_usec: c_long,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Rusage {
        ru_utime: Timeval,
        ru_stime: Timeval,
        ru_maxrss: c_long,
        ru_ixrss: c_long,
        ru_idrss: c_long,
        ru_isrss: c_long,
        ru_minflt: c_long,
        ru_majflt: c_long,
        ru_nswap: c_long,
        ru_inblock: c_long,
        ru_oublock: c_long,
        ru_msgsnd: c_long,
        ru_msgrcv: c_long,
        ru_nsignals: c_long,
        ru_nvcsw: c_long,
        ru_nivcsw: c_long,
    }

    extern "C" {
        fn getrusage(who: c_int, usage: *mut Rusage) -> c_int;
    }

    const RUSAGE_SELF: c_int = 0;
    let mut usage = Rusage::default();
    let rc = unsafe { getrusage(RUSAGE_SELF, &mut usage) };
    if rc != 0 {
        return 0.0;
    }

    // macOS reports ru_maxrss in bytes; Linux reports kilobytes.
    #[cfg(target_os = "macos")]
    {
        (usage.ru_maxrss as f64) / (1024.0 * 1024.0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        (usage.ru_maxrss as f64) / 1024.0
    }
}

#[cfg(not(unix))]
pub fn peak_rss_mb() -> f64 {
    0.0
}
