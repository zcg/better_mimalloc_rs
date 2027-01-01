//! Sub-process memory isolation ([`ffi::mi_subproc_id_t`]).
//!
//! mimalloc v3 can host several *sub-processes* inside one OS process whose
//! memory arenas stay fully separated (no cross reclamation between them).
//! This is useful to embed isolated interpreters/VMs in one binary.
//!
//! Threads join a sub-process via [`Subproc::add_current_thread`], which must
//! be called right after the thread is created and before it performs any
//! allocation.

use core::fmt;

use crate::ffi;

/// A mimalloc sub-process handle.
///
/// # Example
/// ```
/// use better_mimalloc_rs::Subproc;
///
/// let subproc = Subproc::new();
/// // ... spawn threads that call `subproc.add_current_thread()` first ...
/// unsafe { subproc.destroy() };
/// ```
#[derive(Clone, Copy)]
pub struct Subproc {
    id: ffi::mi_subproc_id_t,
}

impl fmt::Debug for Subproc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Subproc")
    }
}

impl Subproc {
    /// Wrap the main (whole program) sub-process.
    pub fn main() -> Subproc {
        // SAFETY: always valid; no resource is owned.
        unsafe { Self::from_raw(ffi::mi_subproc_main()) }
    }

    /// Wrap the current sub-process.
    pub fn current() -> Subproc {
        // SAFETY: always valid; no resource is owned.
        unsafe { Self::from_raw(ffi::mi_subproc_current()) }
    }

    /// Create a new, fully separated sub-process.
    ///
    /// The returned handle owns the sub-process and should eventually be
    /// released with [`Self::destroy`] (never call `destroy` on [`Self::main`]
    /// or [`Self::current`]).
    pub fn new() -> Subproc {
        // SAFETY: returns a fresh owned sub-process id.
        unsafe { Self::from_raw(ffi::mi_subproc_new()) }
    }

    /// Wrap a raw identifier without taking ownership semantics into account.
    ///
    /// # Safety
    /// `raw` must be a live sub-process id obtained from mimalloc or
    /// [`Self::into_raw`].
    pub const unsafe fn from_raw(raw: ffi::mi_subproc_id_t) -> Subproc {
        Subproc { id: raw }
    }

    /// Return the underlying identifier for FFI interop.
    #[inline]
    pub const fn into_raw(self) -> ffi::mi_subproc_id_t {
        self.id
    }

    /// Add the calling thread to this sub-process.
    ///
    /// # Safety
    /// Must be called right after the thread was created and *before* any
    /// allocation happened on it.
    pub unsafe fn add_current_thread(&self) {
        ffi::mi_subproc_add_current_thread(self.id);
    }

    /// Visit all heaps belonging to this sub-process.
    ///
    /// Return `false` from `visitor` to stop early. Returns `false` when
    /// visiting stopped early or failed.
    ///
    /// # Safety
    /// `arg`/visitor follow the raw FFI contract; heap pointers handed to the
    /// visitor are only valid for the duration of the visit.
    pub unsafe fn visit_heaps(
        &self,
        visitor: ffi::mi_heap_visit_fun,
        arg: *mut core::ffi::c_void,
    ) -> bool {
        ffi::mi_subproc_visit_heaps(self.id, visitor, arg)
    }

    /// Destroy a sub-process created with [`Subproc::new`].
    ///
    /// All threads must have left / terminated and all its heaps deleted.
    ///
    /// # Safety
    /// Caller must guarantee no thread still allocates within this sub-process.
    pub unsafe fn destroy(self) {
        ffi::mi_subproc_destroy(self.id);
    }
}

impl Default for Subproc {
    fn default() -> Self {
        Subproc::new()
    }
}
