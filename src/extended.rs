//! Extended API surface enabled by the `extended` feature.
//!
//! These are thin, ergonomic helpers over the raw FFI in
//! [`better_mimalloc_sys`]. For the complete v3 API (heaps, theaps, arenas,
//! subprocesses, ...) also see the dedicated modules: [`crate::heap`],
//! [`crate::theap`], [`crate::subproc`], [`crate::arena`] and [`crate::stats`].

use crate::MiMalloc;
use core::ffi::c_void;

impl MiMalloc {
    /// Get the mimalloc version as `major*10000 + minor*100 + patch`.
    ///
    /// For mimalloc v3.5.0 this returns `30500`.
    pub fn version(&self) -> u32 {
        // SAFETY: plain query function.
        unsafe { ffi::mi_version() as u32 }
    }

    /// Return the amount of available bytes in a memory block.
    ///
    /// # Safety
    /// `ptr` must point to a memory block allocated by mimalloc, or be null.
    #[inline]
    pub unsafe fn usable_size(&self, ptr: *const u8) -> usize {
        ffi::mi_usable_size(ptr as *const c_void)
    }

    /// Return the size that would be allocated for a request of `size` bytes
    /// (`n >= size`). Useful to reduce internal waste when pre-sizing buffers.
    #[inline]
    pub fn good_size(&self, size: usize) -> usize {
        // SAFETY: plain query function.
        unsafe { ffi::mi_good_size(size) }
    }

    /// Eagerly free memory. With `force = true` aggressively return memory to
    /// the OS (can be expensive).
    pub fn collect(&self, force: bool) {
        // SAFETY: always callable.
        unsafe { ffi::mi_collect(force) }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use core::alloc::GlobalAlloc;
    use core::alloc::Layout;

    #[test]
    fn it_gets_version() {
        let version = MiMalloc.version();
        assert_eq!(version, 30500);
    }
    #[test]
    fn it_checks_usable_size() {
        unsafe {
            let layout = Layout::from_size_align(8, 8).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc(layout);
            let usable_size = alloc.usable_size(ptr);
            alloc.dealloc(ptr, layout);
            assert!(usable_size >= 8);
        }
    }

    #[test]
    fn it_reports_good_size() {
        assert!(MiMalloc.good_size(1) >= 1);
    }
}
