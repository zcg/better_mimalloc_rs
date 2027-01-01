//! Safe wrapper around mimalloc's first-class heaps ([`ffi::mi_heap_t`]).
//!
//! Since mimalloc v3, heaps are *not* thread-local anymore: a [`Heap`] can
//! allocate from any thread, and blocks allocated from it can be freed from any
//! thread (or with plain [`crate::MiMalloc`]/`mi_free`). Heaps keep their live
//! allocations in separate pages, which makes them a good fit for arena-style
//! ownership (e.g. per-request or per-scoped memory that is released in bulk
//! with [`Heap::delete`] or [`Heap::destroy`]).

use core::ffi::c_void;
use core::fmt;
use core::mem::ManuallyDrop;
use core::ptr::NonNull;

use crate::ffi;

/// A first-class mimalloc heap.
///
/// # Example
///
/// ```
/// use better_mimalloc_rs::Heap;
///
/// let heap = Heap::new();
/// let buf = heap.alloc(128).expect("out of memory");
/// assert_eq!(buf.len(), 128);
/// drop(buf);
/// heap.delete();
/// ```
pub struct Heap {
    raw: NonNull<ffi::mi_heap_t>,
    /// False for non-owning handles (e.g. the main heap) whose `delete` is a
    /// no-op upstream; skipping it avoids spurious warning messages.
    owned: bool,
}

// v3 heaps are documented as usable from any thread ("Can allocate from any
// thread (and be free'd from any thread)"), so sharing one across threads is
// sound.
unsafe impl Send for Heap {}
unsafe impl Sync for Heap {}

impl fmt::Debug for Heap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Heap")
    }
}

impl Heap {
    /// Create a new heap.
    pub fn new() -> Heap {
        // SAFETY: `mi_heap_new` either returns a valid heap or aborts upstream.
        let raw = unsafe { ffi::mi_heap_new() };
        Heap {
            raw: NonNull::new(raw).expect("mi_heap_new returned null"),
            owned: true,
        }
    }

    /// Create a new heap that only allocates inside `arena`.
    pub fn new_in_arena(arena: crate::arena::ArenaId) -> Heap {
        // SAFETY: `arena` refers to an existing arena reserved/managed by us.
        let raw = unsafe { ffi::mi_heap_new_in_arena(arena.raw()) };
        Heap {
            raw: NonNull::new(raw).expect("mi_heap_new_in_arena returned null"),
            owned: true,
        }
    }

    /// Wrap a raw heap pointer obtained from the FFI layer.
    ///
    /// The returned wrapper takes ownership: dropping it calls
    /// `mi_heap_delete`.
    ///
    /// # Safety
    /// `raw` must be a valid live heap pointer (e.g. from [`Self::as_raw`] or
    /// [`Self::main_raw`]); it must not be deleted elsewhere while this
    /// wrapper is alive.
    pub unsafe fn from_raw(raw: *mut ffi::mi_heap_t) -> Option<Heap> {
        NonNull::new(raw).map(|raw| Heap { raw, owned: true })
    }

    /// Wrap a raw heap pointer without taking ownership of deleting it.
    ///
    /// Dropping the returned handle will not touch the heap; this is the right
    /// choice for borrowed handles such as `mi_heap_main()`.
    ///
    /// # Safety
    /// `raw` must be a valid live heap pointer that outlives the wrapper.
    pub unsafe fn from_raw_borrowed(raw: *mut ffi::mi_heap_t) -> Option<Heap> {
        NonNull::new(raw).map(|raw| Heap { raw, owned: false })
    }

    /// Return the raw heap pointer.
    #[inline]
    pub fn as_raw(&self) -> *mut ffi::mi_heap_t {
        self.raw.as_ptr()
    }

    /// Return the main (backing) heap of the process as a borrowed handle.
    ///
    /// Dropping this handle does not modify the heap (upstream ignores
    /// deleting the main heap with a warning; we skip the call entirely).
    pub fn main() -> Heap {
        // SAFETY: `mi_heap_main` always returns the live main heap.
        unsafe { Heap::from_raw_borrowed(ffi::mi_heap_main()).expect("main heap is never null") }
    }

    /// Allocate `size` bytes with alignment 1. Bytes are uninitialized.
    ///
    /// Returns `None` when out of memory.
    pub fn alloc(&self, size: usize) -> Option<HeapAlloc<'_>> {
        self.alloc_aligned(size, 1)
    }

    /// Allocate zero-initialized `size` bytes.
    pub fn alloc_zeroed(&self, size: usize) -> Option<HeapAlloc<'_>> {
        self.alloc_aligned_zeroed(size, 1)
    }

    /// Allocate `size` bytes aligned to `alignment` (a power of two).
    pub fn alloc_aligned(&self, size: usize, alignment: usize) -> Option<HeapAlloc<'_>> {
        if size == 0 {
            return Some(HeapAlloc::empty(self, alignment));
        }
        // SAFETY: `self.raw` is a live heap; size > 0.
        let ptr = unsafe { ffi::mi_heap_malloc_aligned(self.as_raw(), size, alignment) };
        NonNull::new(ptr.cast::<u8>()).map(|ptr| HeapAlloc {
            ptr,
            size,
            align: alignment,
            _heap: self,
        })
    }

    /// Allocate zero-initialized `size` bytes aligned to `alignment`.
    pub fn alloc_aligned_zeroed(&self, size: usize, alignment: usize) -> Option<HeapAlloc<'_>> {
        if size == 0 {
            return Some(HeapAlloc::empty(self, alignment));
        }
        // SAFETY: `self.raw` is a live heap; size > 0.
        let ptr = unsafe { ffi::mi_heap_zalloc_aligned(self.as_raw(), size, alignment) };
        NonNull::new(ptr.cast::<u8>()).map(|ptr| HeapAlloc {
            ptr,
            size,
            align: alignment,
            _heap: self,
        })
    }

    /// Re-allocate `buf` to `new_size` bytes.
    ///
    /// On failure returns `None` and leaves `buf` untouched (and still owned).
    pub fn realloc(&self, buf: HeapAlloc<'_>, new_size: usize) -> Option<HeapAlloc<'_>> {
        if new_size == 0 {
            let align = buf.align;
            drop(buf);
            return Some(HeapAlloc::empty(self, align));
        }
        if buf.size == 0 {
            // Growing an empty buffer is a fresh allocation; keep its alignment.
            let grown = self.alloc_aligned(new_size, buf.align)?;
            core::mem::forget(buf);
            return Some(grown);
        }
        // SAFETY: `buf` was allocated by mimalloc and is still owned by us;
        // reallocating through this live heap is valid for any mimalloc
        // block (heaps share pages/arenas).
        let ptr = unsafe { ffi::mi_heap_realloc(self.as_raw(), buf.ptr.as_ptr().cast(), new_size) };
        let align = buf.align;
        core::mem::forget(buf);
        NonNull::new(ptr.cast::<u8>()).map(|ptr| HeapAlloc {
            ptr,
            size: new_size,
            align,
            _heap: self,
        })
    }

    /// Release outstanding resources of this heap.
    ///
    /// With `force = true` memory is aggressively returned to the OS.
    pub fn collect(&self, force: bool) {
        // SAFETY: heap pointer is live.
        unsafe { ffi::mi_heap_collect(self.as_raw(), force) }
    }

    /// Pin this heap's allocations to NUMA node `numa_node`.
    pub fn set_numa_affinity(&self, numa_node: i32) {
        // SAFETY: heap pointer is live.
        unsafe { ffi::mi_heap_set_numa_affinity(self.as_raw(), numa_node) }
    }

    /// Does this heap contain `p`?
    ///
    /// # Safety
    /// `p` must be null or point to a block previously allocated by *some*
    /// mimalloc heap — not an arbitrary address.
    pub unsafe fn contains(&self, p: *const u8) -> bool {
        ffi::mi_heap_contains(self.as_raw(), p as *const c_void)
    }

    /// Delete the heap, migrating all still-live blocks back to the main heap.
    ///
    /// Pointers allocated from this heap remain valid afterwards. For
    /// non-owning handles (see [`Self::from_raw_borrowed`]) this is a no-op,
    /// matching [`Drop`].
    pub fn delete(self) {
        if !self.owned {
            return;
        }
        let this = ManuallyDrop::new(self);
        // SAFETY: heap is live; ownership was transferred into `delete`.
        unsafe { ffi::mi_heap_delete(this.as_raw()) }
    }

    /// Destroy the heap, freeing **all** still-live blocks at once.
    ///
    /// This is a very efficient way to release everything owned by a heap in
    /// one go.
    ///
    /// # Safety
    /// Every pointer allocated from this heap becomes invalid; the caller must
    /// guarantee none are used (or freed) afterwards.
    pub unsafe fn destroy(self) {
        let this = ManuallyDrop::new(self);
        // SAFETY: caller guarantees no outstanding uses of the heap's blocks.
        unsafe { ffi::mi_heap_destroy(this.as_raw()) }
    }
}

impl Default for Heap {
    fn default() -> Self {
        Heap::new()
    }
}

impl Drop for Heap {
    fn drop(&mut self) {
        if !self.owned {
            return;
        }
        // Migrate any remaining live blocks back to the main heap so dropping
        // the wrapper never invalidates outstanding allocations.
        // SAFETY: heap pointer is live, owned, and not yet deleted.
        unsafe { ffi::mi_heap_delete(self.as_raw()) }
    }
}

/// Memory allocated from a [`Heap`].
///
/// Freed through plain `mi_free` on drop (valid from any thread).
pub struct HeapAlloc<'heap> {
    ptr: NonNull<u8>,
    size: usize,
    align: usize,
    _heap: &'heap Heap,
}

impl<'heap> HeapAlloc<'heap> {
    fn empty(heap: &'heap Heap, align: usize) -> HeapAlloc<'heap> {
        HeapAlloc {
            ptr: dangling(align),
            size: 0,
            align,
            _heap: heap,
        }
    }

    /// Number of bytes requested for this allocation.
    #[inline]
    pub fn len(&self) -> usize {
        self.size
    }

    /// True when this allocation holds zero bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Underlying pointer.
    #[inline]
    pub fn as_ptr(&self) -> *mut u8 {
        self.ptr.as_ptr()
    }

    /// View the allocation as a byte slice.
    ///
    /// # Safety
    /// The caller must ensure the contents are initialized before reading them
    /// and that no aliasing mutable access exists.
    pub unsafe fn as_bytes(&self) -> &[u8] {
        core::slice::from_raw_parts(self.ptr.as_ptr(), self.size)
    }

    /// View the allocation as a mutable byte slice.
    ///
    /// # Safety
    /// See [`Self::as_bytes`].
    pub unsafe fn as_bytes_mut(&mut self) -> &mut [u8] {
        core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.size)
    }

    /// Leak this allocation (skip freeing it on drop), returning its base
    /// pointer and requested length. The memory can be freed later with
    /// `better_mimalloc_sys::mi_free`.
    #[inline]
    pub fn leak(self) -> (*mut u8, usize) {
        let this = ManuallyDrop::new(self);
        (this.ptr.as_ptr(), this.size)
    }
}

impl Drop for HeapAlloc<'_> {
    fn drop(&mut self) {
        if self.size == 0 {
            return; // empty: nothing was allocated
        }
        // SAFETY: pointer came from mimalloc and is still owned by us.
        unsafe { ffi::mi_free(self.ptr.as_ptr() as *mut c_void) }
    }
}

#[inline]
fn dangling(align: usize) -> NonNull<u8> {
    debug_assert!(align.is_power_of_two(), "alignment must be a power of two");
    // Well-aligned non-null dangling pointer for zero-sized allocations: the
    // address equals the alignment, so it is trivially aligned to itself.
    // SAFETY: `align >= 1`, hence the address is non-null and only ever used
    // for zero-sized buffers.
    unsafe { NonNull::new_unchecked(core::ptr::null_mut::<u8>().wrapping_add(align.max(1))) }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn it_allocates_and_frees() {
        let heap = Heap::new();
        let mut buf = heap.alloc(1024).expect("allocation should succeed");
        assert_eq!(buf.len(), 1024);
        unsafe {
            buf.as_bytes_mut()[0] = 42;
            assert_eq!(buf.as_bytes()[0], 42);
        }
        drop(buf);

        let zeroed = heap.alloc_zeroed(64).expect("zeroed allocation");
        unsafe {
            assert!(zeroed.as_bytes().iter().all(|&b| b == 0));
        }
        drop(zeroed);
        drop(heap); // migrates nothing since everything was freed
    }

    #[test]
    fn it_allocates_zero_sized() {
        let heap = Heap::new();
        let buf = heap.alloc(0).unwrap();
        assert!(buf.is_empty());
        let buf2 = heap.realloc(buf, 0).unwrap();
        assert!(buf2.is_empty());
    }

    #[test]
    fn it_reallocs() {
        let heap = Heap::new();
        let buf = heap.alloc(16).unwrap();
        let buf = heap.realloc(buf, 4096).unwrap();
        assert_eq!(buf.len(), 4096);
        drop(buf);

        let empty = heap.alloc(0).unwrap();
        let grown = heap.realloc(empty, 32).unwrap();
        assert_eq!(grown.len(), 32);
    }

    #[test]
    fn it_visits_blocks() {
        let heap = Heap::new();
        let keep = heap.alloc(256).unwrap();
        let mut visited = 0usize;
        extern "C" fn visitor(
            _heap: *const ffi::mi_heap_t,
            _area: *const ffi::mi_heap_area_t,
            block: *mut c_void,
            _block_size: usize,
            arg: *mut c_void,
        ) -> bool {
            if !block.is_null() {
                let count = arg as *mut usize;
                unsafe {
                    *count += 1;
                }
            }
            true
        }
        let ok = unsafe {
            ffi::mi_heap_visit_blocks(
                heap.as_raw(),
                true,
                Some(visitor),
                &mut visited as *mut usize as *mut c_void,
            )
        };
        assert!(ok);
        assert!(visited >= 1);
        drop(keep);
    }

    #[test]
    fn it_leaks_and_frees_manually() {
        let heap = Heap::new();
        let (ptr, len) = heap.alloc(77).unwrap().leak();
        assert_eq!(len, 77);
        unsafe { ffi::mi_free(ptr as *mut c_void) };
    }
}
