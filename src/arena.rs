//! Arena management: reserve or hand memory to mimalloc explicitly.
//!
//! Arenas are larger memory areas provided by the OS (or the application) that
//! mimalloc allocates from. They are the building block for scenarios such as
//! WASM hosts without `mmap`, NUMA pinning, or fully isolated heaps via
//! [`Heap::new_in_arena`](crate::Heap::new_in_arena).

use core::ffi::c_void;
use core::fmt;

use crate::ffi;

/// Handle to a reserved/managed arena.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ArenaId(ffi::mi_arena_id_t);

impl fmt::Debug for ArenaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ArenaId").field(&self.0).finish()
    }
}

impl ArenaId {
    /// Wrap a raw arena id.
    pub const fn from_raw(raw: ffi::mi_arena_id_t) -> ArenaId {
        ArenaId(raw)
    }

    /// Raw id for FFI interop.
    #[inline]
    pub const fn raw(self) -> ffi::mi_arena_id_t {
        self.0
    }

    /// Does this arena contain `p`?
    ///
    /// # Safety
    /// `p` must be null or point into a block previously allocated by mimalloc.
    pub unsafe fn contains(self, p: *const u8) -> bool {
        ffi::mi_arena_contains(self.0, p as *const c_void)
    }
}

/// An arena successfully reserved from the OS.
///
/// The reservation lives for the rest of the process; dropping this wrapper
/// does not release memory (mimalloc has no unreserve API in v3.5.0).
#[derive(Debug, Clone, Copy)]
pub struct Arena {
    id: ArenaId,
}

impl Arena {
    /// Reserve `size` bytes of OS memory for exclusive use by `heap`s created
    /// with [`crate::Heap::new_in_arena`].
    ///
    /// With `exclusive = false` general allocations may also use the area.
    pub fn reserve(
        size: usize,
        commit: bool,
        allow_large: bool,
        exclusive: bool,
    ) -> Result<Arena, ReserveError> {
        let mut id: ffi::mi_arena_id_t = core::ptr::null_mut();
        // SAFETY: `id` is a valid out-parameter.
        let err =
            unsafe { ffi::mi_reserve_os_memory_ex(size, commit, allow_large, exclusive, &mut id) };
        if err == 0 && !id.is_null() {
            Ok(Arena { id: ArenaId(id) })
        } else {
            Err(ReserveError(err))
        }
    }

    /// Reserve huge (1 GiB) OS pages at NUMA node `numa_node`, optionally as an
    /// exclusive arena.
    pub fn reserve_huge_pages_at(
        pages: usize,
        numa_node: i32,
        timeout_msecs: usize,
        exclusive: bool,
    ) -> Result<Arena, ReserveError> {
        let mut id: ffi::mi_arena_id_t = core::ptr::null_mut();
        // SAFETY: `id` is a valid out-parameter.
        let err = unsafe {
            ffi::mi_reserve_huge_os_pages_at_ex(pages, numa_node, timeout_msecs, exclusive, &mut id)
        };
        if err == 0 && !id.is_null() {
            Ok(Arena { id: ArenaId(id) })
        } else {
            Err(ReserveError(err))
        }
    }

    /// Manage an existing memory range (`start..start+size`) as an arena.
    ///
    /// # Safety
    /// The range must be valid for mimalloc's use and aligned to at least
    /// [`min_alignment`] bytes with a size of at least [`min_size`] bytes.
    pub unsafe fn manage(
        start: *mut c_void,
        size: usize,
        is_committed: bool,
        is_pinned: bool,
        is_zero: bool,
        numa_node: i32,
        exclusive: bool,
    ) -> Option<Arena> {
        let mut id: ffi::mi_arena_id_t = core::ptr::null_mut();
        let ok = ffi::mi_manage_os_memory_ex(
            start,
            size,
            is_committed,
            is_pinned,
            is_zero,
            numa_node,
            exclusive,
            &mut id,
        );
        if ok && !id.is_null() {
            Some(Arena { id: ArenaId(id) })
        } else {
            None
        }
    }

    /// The arena identifier.
    #[inline]
    pub const fn id(&self) -> ArenaId {
        self.id
    }

    /// Base address and size of the managed area.
    pub fn area(&self) -> (*mut c_void, usize) {
        let mut size: usize = 0;
        // SAFETY: we own a live arena id.
        let base = unsafe { ffi::mi_arena_area(self.id.0, &mut size) };
        (base, size)
    }

    /// Does this arena contain `p`?
    ///
    /// # Safety
    /// See [`ArenaId::contains`].
    pub unsafe fn contains(&self, p: *const u8) -> bool {
        self.id.contains(p)
    }

    /// Create a heap that can only allocate inside this arena.
    pub fn new_heap(&self) -> crate::Heap {
        crate::Heap::new_in_arena(self.id)
    }
}

/// Error returned when a reservation fails (carries the raw mimalloc error
/// code, e.g. `ENOMEM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReserveError(pub i32);

impl fmt::Display for ReserveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mimalloc arena reservation failed (code {})", self.0)
    }
}

/// Minimum required alignment for user-managed arena memory.
pub fn min_alignment() -> usize {
    // SAFETY: plain query function.
    unsafe { ffi::mi_arena_min_alignment() }
}

/// Minimum size for a user-managed arena.
pub fn min_size() -> usize {
    // SAFETY: plain query function.
    unsafe { ffi::mi_arena_min_size() }
}

/// Maximum object size that can be allocated inside an arena.
pub fn max_object_size() -> usize {
    // SAFETY: plain query function.
    unsafe { ffi::mi_arena_max_object_size() }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn queries_report_sane_values() {
        assert!(min_alignment().is_power_of_two());
        assert!(min_size() > 0);
        assert!(max_object_size() >= min_size());
    }

    #[test]
    fn it_reserves_and_allocates_in_arena() {
        let size = min_size();
        let arena = match Arena::reserve(size, true, false, true) {
            Ok(arena) => arena,
            // CI machines without enough commit charge may refuse; skip then.
            Err(_) => return,
        };
        assert_eq!(arena.area().1, size);

        let heap = arena.new_heap();
        let buf = heap.alloc(1024).expect("allocation inside arena");
        unsafe {
            assert!(arena.contains(buf.as_ptr()));
        }
        drop(buf);
        drop(heap);
    }
}
