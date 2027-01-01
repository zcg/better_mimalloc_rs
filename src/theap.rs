//! Safe wrapper around mimalloc v3 thread-local heaps ("theaps").
//!
//! A *theap* is a thread-local view onto a heap. Allocation through a theap can
//! be slightly faster than plain `malloc` because the thread id lookup is
//! skipped. **A theap may only allocate from the thread that (last) installed
//! it**, which is why [`Theap`] is `!Send`/`!Sync`.
//!
//! Typical usage inside runtimes with their own thread-local context:
//!
//! ```
//! use better_mimalloc_rs::Theap;
//!
//! let theap = Theap::current();
//! let p = unsafe { theap.alloc(64) };
//! assert!(p.is_some());
//! unsafe { theap.dealloc(p.unwrap().as_ptr()) };
//! ```

use core::ffi::c_void;
use core::fmt;
use core::ptr::NonNull;

use crate::ffi;

/// A thread-local mimalloc heap.
///
/// Deliberately `!Send`: all allocation methods must be called from the owning
/// thread only. Freed blocks can still be released from any thread via
/// [`crate::MiMalloc`] / `mi_free`.
pub struct Theap {
    raw: NonNull<ffi::mi_theap_t>,
}

impl fmt::Debug for Theap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Theap")
    }
}

impl Theap {
    /// Wrap the current thread's default theap.
    ///
    /// This is the theap backing plain `malloc`-style allocations of this
    /// thread and is always valid.
    pub fn current() -> Theap {
        // SAFETY: the default theap always exists after thread init.
        let raw = unsafe { ffi::mi_theap_get_default() };
        Theap {
            raw: NonNull::new(raw).expect("the default theap is never null"),
        }
    }

    /// Wrap the theap belonging to `heap`.
    ///
    /// # Safety
    /// The resulting theap may only be used from the calling thread, and `heap`
    /// must stay alive (not deleted) while this wrapper is in use.
    pub unsafe fn of_heap(heap: &crate::Heap) -> Theap {
        // SAFETY: caller guarantees heap validity; non-null by construction.
        let raw = ffi::mi_heap_theap(heap.as_raw());
        Theap {
            raw: NonNull::new(raw).expect("a live heap always owns a theap"),
        }
    }

    /// Wrap a raw theap pointer.
    ///
    /// # Safety
    /// `raw` must point to a live theap usable from the current thread.
    pub unsafe fn from_raw(raw: *mut ffi::mi_theap_t) -> Option<Theap> {
        NonNull::new(raw).map(|raw| Theap { raw })
    }

    /// Return the raw theap pointer.
    #[inline]
    pub fn as_raw(&self) -> *mut ffi::mi_theap_t {
        self.raw.as_ptr()
    }

    /// Make this theap the default for the current thread, returning the
    /// previously installed one.
    ///
    /// After this call, plain `malloc`-style allocations on this thread are
    /// served by this theap.
    pub fn set_as_default(self) -> Option<Theap> {
        // SAFETY: pointer is a live theap handed to us by mimalloc.
        let prev = unsafe { ffi::mi_theap_set_default(self.raw.as_ptr()) };
        // SAFETY: the previous default is a valid theap for this thread.
        unsafe { Theap::from_raw(prev) }
    }

    /// Release outstanding resources of this theap (`force` returns memory to
    /// the OS aggressively).
    pub fn collect(&self, force: bool) {
        // SAFETY: live theap used from its owning thread.
        unsafe { ffi::mi_theap_collect(self.as_raw(), force) }
    }

    /// Allocate uninitialized `size` bytes. Returns null on OOM.
    ///
    /// # Safety
    /// Must be called from the thread that owns this theap.
    #[inline]
    pub unsafe fn alloc(&self, size: usize) -> Option<NonNull<u8>> {
        if size == 0 {
            return Some(dangling(1));
        }
        NonNull::new(ffi::mi_theap_malloc(self.as_raw(), size).cast::<u8>())
    }

    /// Allocate zero-initialized `size` bytes. Returns null on OOM.
    ///
    /// # Safety
    /// Must be called from the thread that owns this theap.
    #[inline]
    pub unsafe fn alloc_zeroed(&self, size: usize) -> Option<NonNull<u8>> {
        if size == 0 {
            return Some(dangling(1));
        }
        NonNull::new(ffi::mi_theap_zalloc(self.as_raw(), size).cast::<u8>())
    }

    /// Allocate `count * size` zero-initialized bytes. Returns null on
    /// overflow or OOM.
    ///
    /// # Safety
    /// Must be called from the thread that owns this theap.
    #[inline]
    pub unsafe fn calloc(&self, count: usize, size: usize) -> Option<NonNull<u8>> {
        if count == 0 || size == 0 {
            return Some(dangling(size.max(count).max(1)));
        }
        NonNull::new(ffi::mi_theap_calloc(self.as_raw(), count, size).cast::<u8>())
    }

    /// Allocate `size` bytes aligned to `alignment`. Returns null on OOM.
    ///
    /// # Safety
    /// Must be called from the thread that owns this theap.
    #[inline]
    pub unsafe fn alloc_aligned(&self, size: usize, alignment: usize) -> Option<NonNull<u8>> {
        if size == 0 {
            return Some(dangling(alignment));
        }
        NonNull::new(ffi::mi_theap_malloc_aligned(self.as_raw(), size, alignment).cast::<u8>())
    }

    /// Reallocate a block previously allocated from this theap.
    ///
    /// Returns null on OOM (the original block stays valid).
    ///
    /// # Safety
    /// `ptr` must be null or allocated from this theap on this thread.
    #[inline]
    pub unsafe fn realloc(&self, ptr: *mut u8, new_size: usize) -> Option<NonNull<u8>> {
        if ptr.is_null() {
            return self.alloc(new_size);
        }
        if new_size == 0 {
            self.dealloc(ptr);
            return Some(dangling(1));
        }
        NonNull::new(
            ffi::mi_theap_realloc(self.as_raw(), ptr as *mut c_void, new_size).cast::<u8>(),
        )
    }

    /// Free a block (any thread; same contract as `mi_free`).
    ///
    /// # Safety
    /// `ptr` must be null or a live mimalloc block.
    #[inline]
    pub unsafe fn dealloc(&self, ptr: *mut u8) {
        ffi::mi_free(ptr as *const c_void as *mut c_void);
    }

    /// Configure guard pages for allocations from this theap (requires a
    /// mimalloc build with `MI_GUARDED`; otherwise a no-op).
    ///
    /// - `sample_rate`: `0` disables guarding, `1` guards every eligible
    ///   object, `N` guards 1-in-N.
    /// - `seed`: `0` picks a random start point.
    pub fn set_guarded_sample_rate(&self, sample_rate: usize, seed: usize) {
        // SAFETY: live theap; upstream tolerates non-guarded builds.
        unsafe { ffi::mi_theap_guarded_set_sample_rate(self.as_raw(), sample_rate, seed) }
    }

    /// Restrict guarded objects to rounded sizes within `[min, max]`.
    pub fn set_guarded_size_bound(&self, min: usize, max: usize) {
        // SAFETY: live theap; upstream tolerates non-guarded builds.
        unsafe { ffi::mi_theap_guarded_set_size_bound(self.as_raw(), min, max) }
    }
}

#[inline]
fn dangling(align: usize) -> NonNull<u8> {
    debug_assert!(align.is_power_of_two(), "alignment must be a power of two");
    // Well-aligned non-null dangling pointer for zero-sized allocations.
    // SAFETY: `align >= 1`, hence the address is non-null and only ever used
    // for zero-sized buffers.
    unsafe { NonNull::new_unchecked(core::ptr::null_mut::<u8>().wrapping_add(align.max(1))) }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn it_allocates_from_current_theap() {
        let theap = Theap::current();
        unsafe {
            let p = theap.alloc(128).expect("allocation should succeed");
            *p.as_ptr() = 7;
            assert_eq!(*p.as_ptr(), 7);

            let z = theap.alloc_zeroed(256).unwrap();
            assert_eq!(*z.as_ptr(), 0);

            let grown = theap.realloc(p.as_ptr(), 512).expect("realloc");
            theap.dealloc(grown.as_ptr());
            theap.dealloc(z.as_ptr());
        }
    }

    #[test]
    fn default_roundtrip_keeps_allocations_working() {
        let before = Theap::current();
        let prev = before.set_as_default();
        assert!(prev.is_some());

        let theap = Theap::current();
        unsafe {
            let p = theap.alloc(32).unwrap();
            theap.dealloc(p.as_ptr());
        }

        // Restore the original default.
        let restored = prev.unwrap().set_as_default();
        assert!(restored.is_some());
    }

    #[test]
    fn guarded_configuration_is_harmless() {
        let theap = Theap::current();
        theap.set_guarded_sample_rate(0, 0);
        theap.set_guarded_size_bound(0, 4096);
    }
}
