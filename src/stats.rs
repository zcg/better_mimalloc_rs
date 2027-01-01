//! Statistics helpers: JSON stats and process information.

use core::fmt;
use core::ptr::NonNull;

use crate::ffi;

/// JSON-formatted mimalloc statistics.
///
/// Dereferences to [`core::ffi::CStr`]; the backing buffer is allocated by
/// mimalloc itself and released with `mi_free` on drop.
#[derive(Debug)]
pub struct StatsJson {
    inner: NonNull<ffi::c_char>,
}

impl StatsJson {
    /// Capture aggregated statistics for the current sub-process as JSON.
    pub fn capture() -> Result<StatsJson, StatsError> {
        // SAFETY: passing a null buffer makes mimalloc allocate one for us.
        let buf = unsafe { ffi::mi_stats_get_json(0, core::ptr::null_mut()) };
        match NonNull::new(buf) {
            Some(inner) => Ok(StatsJson { inner }),
            None => Err(StatsError),
        }
    }

    /// Capture aggregated statistics for one heap as JSON.
    ///
    /// # Safety
    /// `heap` must be a live heap pointer.
    pub unsafe fn capture_heap(heap: *mut ffi::mi_heap_t) -> Result<StatsJson, StatsError> {
        let buf = ffi::mi_heap_stats_get_json(heap, 0, core::ptr::null_mut());
        match NonNull::new(buf) {
            Some(inner) => Ok(StatsJson { inner }),
            None => Err(StatsError),
        }
    }
}

impl fmt::Display for StatsJson {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_cstr().to_string_lossy().as_ref())
    }
}

impl StatsJson {
    fn to_cstr(&self) -> &core::ffi::CStr {
        // SAFETY: mimalloc returns a nul-terminated buffer.
        unsafe { core::ffi::CStr::from_ptr(self.inner.as_ptr()) }
    }

    /// The JSON document as bytes (without the trailing nul).
    pub fn as_bytes(&self) -> &[u8] {
        self.to_cstr().to_bytes()
    }
}

impl core::ops::Deref for StatsJson {
    type Target = core::ffi::CStr;

    fn deref(&self) -> &Self::Target {
        self.to_cstr()
    }
}

impl Drop for StatsJson {
    fn drop(&mut self) {
        // SAFETY: the buffer was allocated by mimalloc.
        unsafe { ffi::mi_free(self.inner.as_ptr() as *mut core::ffi::c_void) };
    }
}

/// Error returned when statistics could not be rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatsError;

impl fmt::Display for StatsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("failed to render mimalloc statistics")
    }
}

/// Process information snapshot ([`ffi::mi_process_info`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessInfo {
    /// Elapsed wall-clock time of the process in milliseconds.
    pub elapsed_msecs: usize,
    /// Sum of user time over all threads, in milliseconds.
    pub user_msecs: usize,
    /// System time in milliseconds.
    pub system_msecs: usize,
    /// Current working set size (touched pages). Precise on Windows/macOS.
    pub current_rss: usize,
    /// Peak working set size (touched pages).
    pub peak_rss: usize,
    /// Current committed memory (backed by the page file).
    pub current_commit: usize,
    /// Peak committed memory.
    pub peak_commit: usize,
    /// Number of hard page faults.
    pub page_faults: usize,
}

impl ProcessInfo {
    /// Query the current process information.
    pub fn get() -> ProcessInfo {
        let mut info = ProcessInfo::default();
        // SAFETY: all out-parameters point into our local struct.
        unsafe {
            ffi::mi_process_info(
                &mut info.elapsed_msecs,
                &mut info.user_msecs,
                &mut info.system_msecs,
                &mut info.current_rss,
                &mut info.peak_rss,
                &mut info.current_commit,
                &mut info.peak_commit,
                &mut info.page_faults,
            );
        }
        info
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn it_captures_stats_json() {
        let stats = StatsJson::capture().expect("stats should render");
        assert_eq!(stats.as_bytes()[0], b'{');
        assert!(stats.as_bytes().len() > 2);
    }

    #[test]
    fn it_reads_process_info() {
        let info = ProcessInfo::get();
        // A live process must have some committed memory attributed to it.
        assert!(info.current_commit > 0 || info.current_rss > 0);
    }
}
