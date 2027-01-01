#![allow(nonstandard_style)]

//! Raw FFI bindings to mimalloc v3.5.0.
//!
//! This module mirrors the public API of `include/mimalloc.h` (and the JSON
//! statistics entry points that live in `include/mimalloc-stats.h`).
//!
//! Naming follows the C API exactly (`mi_malloc`, `mi_heap_new`, ...) so it can
//! be cross-referenced with the upstream documentation at
//! <https://microsoft.github.io/mimalloc/>.

use core::ffi::c_void;

// Re-export the C ABI scalar types used throughout the bindings so downstream
// code (and our own high-level wrappers) can name callback signatures without
// depending on `cty` themselves.
use cty::c_double;
pub use cty::{c_char, c_int, c_long, c_ulonglong};

/// Wide character type used by the `mi_wcsdup`/`mi_wdupenv_s` family.
#[cfg(windows)]
pub type c_wchar_t = u16;
/// Wide character type used by the `mi_wcsdup`/`mi_wdupenv_s` family.
#[cfg(not(windows))]
pub type c_wchar_t = u32;

/// The maximum number of bytes which may be used as an argument to a function
/// in the `_small` family ([`mi_malloc_small`], [`mi_zalloc_small`], etc).
pub const MI_SMALL_SIZE_MAX: usize = 128 * core::mem::size_of::<*mut c_void>();

// -------------------------------------------------------------------------------------
// Extended allocation
// -------------------------------------------------------------------------------------

extern "C" {
    /// Allocate `count` items of `size` length each.
    ///
    /// Returns `null` if `count * size` overflows or on out-of-memory.
    ///
    /// All items are initialized to zero.
    pub fn mi_calloc(count: usize, size: usize) -> *mut c_void;

    /// Allocate `count` items of `size` length each.
    ///
    /// Returns `null` if `count * size` overflows or on out-of-memory,
    /// otherwise returns the same as [`mi_malloc`](crate::mi_malloc).
    ///
    /// Equivalent to [`mi_calloc`], but returns uninitialized (and not zeroed)
    /// bytes.
    pub fn mi_mallocn(count: usize, size: usize) -> *mut c_void;

    /// Re-allocate memory to `count` elements of `size` bytes.
    ///
    /// The realloc equivalent of the [`mi_mallocn`] interface. Returns `null`
    /// if `count * size` overflows or on out-of-memory, otherwise returns the
    /// same as [`mi_realloc`](crate::mi_realloc).
    pub fn mi_reallocn(p: *mut c_void, count: usize, size: usize) -> *mut c_void;

    /// Try to re-allocate memory to `newsize` bytes _in place_.
    ///
    /// Returns null on out-of-memory or if the memory could not be expanded in
    /// place. On success, returns the same pointer as `p`.
    ///
    /// If `newsize` is larger than the original `size` allocated for `p`, the
    /// bytes after `size` are uninitialized.
    ///
    /// If null is returned, the original pointer is not freed.
    ///
    /// Note: Conceptually, this is a realloc-like which returns null if it
    /// would be forced to reallocate memory and copy. In practice it's
    /// equivalent to testing against [`mi_usable_size`].
    pub fn mi_expand(p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Re-allocate memory to `newsize` bytes.
    ///
    /// This differs from [`mi_realloc`](crate::mi_realloc) in that on failure,
    /// `p` is freed.
    pub fn mi_reallocf(p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Allocate and duplicate a nul-terminated C string.
    ///
    /// This can be useful for Rust code when interacting with the FFI.
    pub fn mi_strdup(s: *const c_char) -> *mut c_char;

    /// Allocate and duplicate a nul-terminated C string, up to `n` bytes.
    ///
    /// This can be useful for Rust code when interacting with the FFI.
    pub fn mi_strndup(s: *const c_char, n: usize) -> *mut c_char;

    /// Resolve a file path name, producing a `C` string which can be passed to
    /// [`mi_free`](crate::mi_free).
    ///
    /// `resolved_name` should be null, but can also point to a buffer of at
    /// least `PATH_MAX` bytes.
    ///
    /// If successful, returns a pointer to the resolved absolute file name, or
    /// `null` on failure (with `errno` set to the error code).
    ///
    /// If `resolved_name` was `null`, the returned result should be freed with
    /// [`mi_free`](crate::mi_free).
    pub fn mi_realpath(fname: *const c_char, resolved_name: *mut c_char) -> *mut c_char;

    /// Allocate `size * count` bytes aligned by `alignment`.
    ///
    /// Return pointer to the allocated memory or null if out of memory or if
    /// `size * count` overflows.
    ///
    /// Returns a unique pointer if called with `size * count` 0.
    pub fn mi_calloc_aligned(count: usize, size: usize, alignment: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned by `alignment` at a specified `offset`.
    ///
    /// Note that the resulting pointer itself is not aligned by the alignment,
    /// but after `offset` bytes it will be. This can be useful for allocating
    /// data with an inline header, where the data has a specific alignment
    /// requirement.
    ///
    /// Specifically, if `p` is the returned pointer then `p.add(offset)` is
    /// aligned to `alignment`.
    pub fn mi_malloc_aligned_at(size: usize, alignment: usize, offset: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned by `alignment` at a specified `offset`,
    /// zero-initialized.
    ///
    /// This is a [`mi_zalloc`](crate::mi_zalloc) equivalent of [`mi_malloc_aligned_at`].
    pub fn mi_zalloc_aligned_at(size: usize, alignment: usize, offset: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned by `alignment`, storing the address of the
    /// allocated memory in `*ptr`.
    ///
    /// Returns zero on success, invalid argument for invalid alignment, or out-of-memory.
    pub fn mi_posix_memalign(ptr: *mut *mut c_void, alignment: usize, size: usize) -> c_int;

    /// Allocate `size` bytes aligned by `alignment` with alignment as the first
    /// parameter.
    ///
    /// Return pointer to the allocated memory or null if out of memory.
    pub fn mi_aligned_alloc(alignment: usize, size: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned by `alignment` (C11 `aligned_alloc` shape).
    pub fn mi_memalign(alignment: usize, size: usize) -> *mut c_void;

    /// Allocate `size` bytes, page aligned.
    pub fn mi_valloc(size: usize) -> *mut c_void;

    /// Allocate `size` bytes rounded up to a page boundary, page aligned.
    pub fn mi_pvalloc(size: usize) -> *mut c_void;

    /// Allocate `size * count` bytes aligned by `alignment` at a specified
    /// `offset`, zero-initialized.
    ///
    /// This is a [`mi_calloc`] equivalent of [`mi_malloc_aligned_at`].
    pub fn mi_calloc_aligned_at(
        count: usize,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Re-allocate memory to `newsize` bytes aligned by `alignment` at a
    /// specified `offset`.
    ///
    /// This is a [`mi_realloc`](crate::mi_realloc) equivalent of [`mi_malloc_aligned_at`].
    pub fn mi_realloc_aligned_at(
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Re-allocate to `count * size` bytes. Returns null on overflow/OOM and
    /// leaves the original block untouched.
    pub fn mi_reallocarray(p: *mut c_void, count: usize, size: usize) -> *mut c_void;

    /// Re-allocate to `count * size` bytes, storing the (possibly updated)
    /// pointer through `ptrp`. Returns 0 on success, `ENOMEM` otherwise.
    pub fn mi_reallocarr(ptrp: *mut *mut c_void, count: usize, size: usize) -> c_int;

    /// Re-allocate to `newcount * size` bytes aligned by `alignment`,
    /// zero-initializing the newly added bytes.
    pub fn mi_aligned_recalloc(
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Re-allocate to `newcount * size` bytes aligned by `alignment` at
    /// `offset`, zero-initializing the newly added bytes.
    pub fn mi_aligned_offset_recalloc(
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Zero initialized [re-allocation](crate::mi_realloc).
    ///
    /// In general, only valid on memory originally allocated on zero
    /// initialization: [`mi_calloc`], [`mi_zalloc`](crate::mi_zalloc),
    /// [`mi_zalloc_aligned`](crate::mi_zalloc_aligned), ...
    pub fn mi_rezalloc(p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Zero initialized [re-allocation](crate::mi_realloc), following `calloc`
    /// parameter conventions.
    pub fn mi_recalloc(p: *mut c_void, newcount: usize, size: usize) -> *mut c_void;

    /// Aligned version of [`mi_rezalloc`].
    pub fn mi_rezalloc_aligned(p: *mut c_void, newsize: usize, alignment: usize) -> *mut c_void;

    /// Offset-aligned version of [`mi_rezalloc`].
    pub fn mi_rezalloc_aligned_at(
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Aligned version of [`mi_recalloc`].
    pub fn mi_recalloc_aligned(
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Offset-aligned version of [`mi_recalloc`].
    pub fn mi_recalloc_aligned_at(
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Allocate an object of no more than [`MI_SMALL_SIZE_MAX`] bytes.
    ///
    /// Does not check that `size` is indeed small.
    ///
    /// Note: Currently [`mi_malloc`](crate::mi_malloc) checks if `size` is
    /// small and calls this if so at runtime, so it's only worth using if you
    /// know for certain.
    pub fn mi_malloc_small(size: usize) -> *mut c_void;

    /// Allocate a zero-initialized object of no more than
    /// [`MI_SMALL_SIZE_MAX`] bytes.
    ///
    /// Does not check that `size` is indeed small.
    pub fn mi_zalloc_small(size: usize) -> *mut c_void;

    /// Return the available bytes in a memory block.
    ///
    /// The returned size can be used to call `mi_expand` successfully.
    pub fn mi_usable_size(p: *const c_void) -> usize;

    /// Return the used allocation size.
    ///
    /// Returns the size `n` that will be allocated, where `n >= size`.
    ///
    /// Generally, `mi_usable_size(mi_malloc(size)) == mi_good_size(size)`. This
    /// can be used to reduce internal wasted space when allocating buffers for
    /// example.
    pub fn mi_good_size(size: usize) -> usize;

    /// Free a block, passing its (requested) size.
    ///
    /// Like [`mi_free`](crate::mi_free) but potentially faster for small sizes
    /// since mimalloc can dispatch straight to the small free path.
    ///
    /// # Safety
    /// `p` must be null or point to a live block allocated by mimalloc, and
    /// `size` must match the originally requested size.
    pub fn mi_free_size(p: *mut c_void, size: usize);

    /// Free a small block (must satisfy `size <= MI_SMALL_SIZE_MAX`).
    ///
    /// Intended for special applications like language runtimes; only valid on
    /// blocks allocated from `mi_(heap_)(m|z)alloc_small`.
    ///
    /// # Safety
    /// `p` must be null or point to a live *small* block allocated by mimalloc.
    pub fn mi_free_small(p: *mut c_void);

    /// Checked free: If `p` came from mimalloc's heap this frees it and
    /// returns `true`; otherwise it is a no-op returning `false`.
    pub fn mi_cfree(p: *mut c_void) -> bool;

    /// Like [`mi_expand`], but does not shrink the request.
    pub fn mi__expand(p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Return the block size of an allocated block (>= requested size).
    ///
    /// Only available when the `override` feature is enabled (upstream compiles
    /// this in `alloc-override.c`, guarded by `MI_MALLOC_OVERRIDE`).
    #[cfg(feature = "override")]
    pub fn mi_malloc_size(p: *const c_void) -> usize;

    /// Return the available bytes in a memory block (POSIX-compatible name of
    /// [`mi_usable_size`]).
    ///
    /// Only available when the `override` feature is enabled (upstream compiles
    /// this in `alloc-override.c`, guarded by `MI_MALLOC_OVERRIDE`).
    #[cfg(feature = "override")]
    pub fn mi_malloc_usable_size(p: *const c_void) -> usize;

    /// Size-aware deallocation: like [`mi_free`](crate::mi_free), but accepts
    /// the size as well.
    ///
    /// # Safety
    /// `p` must be null or point to a live block allocated by mimalloc whose
    /// requested size equals `size`.
    pub fn mi_free_size_aligned(p: *mut c_void, size: usize, alignment: usize);

    /// Alignment-aware deallocation: like [`mi_free`](crate::mi_free), but
    /// accepts the alignment as well.
    ///
    /// # Safety
    /// `p` must be null or point to a live block allocated by mimalloc with the
    /// given alignment.
    pub fn mi_free_aligned(p: *mut c_void, alignment: usize);
}

// NOTE: `malloc_good_size_compat` above is a placeholder guard so the doc link
// resolves; the real binding lives in the block below (Rust does not allow
// duplicate symbol names across blocks, and `mi_malloc_good_size` needs its own
// declaration).
extern "C" {
    /// macOS compatible: return the good size for a request of `size` bytes.
    pub fn mi_malloc_good_size(size: usize) -> usize;

    /// Duplicate an environment value into allocated storage (C11 Annex K
    /// style). Returns 0 on success.
    pub fn mi_dupenv_s(buf: *mut *mut c_char, size: *mut usize, name: *const c_char) -> c_int;

    /// Duplicate a wide environment value into allocated storage.
    pub fn mi_wdupenv_s(
        buf: *mut *mut c_wchar_t,
        size: *mut usize,
        name: *const c_wchar_t,
    ) -> c_int;

    /// Duplicate a nul-terminated wide string.
    pub fn mi_wcsdup(s: *const c_wchar_t) -> *mut c_wchar_t;

    /// Duplicate a nul-terminated multibyte string as unsigned chars.
    pub fn mi_mbsdup(s: *const core::ffi::c_uchar) -> *mut core::ffi::c_uchar;

    // -------------------------------------------------------------------------------------
    // Allocation with the block size returned ("u"nknown size interface)
    // -------------------------------------------------------------------------------------

    /// Allocate `size` bytes, output the full block size through `block_size`.
    pub fn mi_umalloc(size: usize, block_size: *mut usize) -> *mut c_void;

    /// Allocate `count * size` zero-initialized bytes, outputting the block size.
    pub fn mi_ucalloc(count: usize, size: usize, block_size: *mut usize) -> *mut c_void;

    /// Re-allocate to `newsize` bytes, outputting the block size before
    /// (`block_size_pre`) and after (`block_size_post`) the reallocation.
    pub fn mi_urealloc(
        p: *mut c_void,
        newsize: usize,
        block_size_pre: *mut usize,
        block_size_post: *mut usize,
    ) -> *mut c_void;

    /// Free a block, outputting its block size first.
    pub fn mi_ufree(p: *mut c_void, block_size: *mut usize);

    /// Aligned version of [`mi_umalloc`].
    pub fn mi_umalloc_aligned(size: usize, alignment: usize, block_size: *mut usize)
        -> *mut c_void;

    /// Zero-initialized aligned version of [`mi_umalloc`].
    pub fn mi_uzalloc_aligned(size: usize, alignment: usize, block_size: *mut usize)
        -> *mut c_void;

    /// Small version of [`mi_umalloc`] (`size <= MI_SMALL_SIZE_MAX`).
    pub fn mi_umalloc_small(size: usize, block_size: *mut usize) -> *mut c_void;

    /// Small zero-initialized version of [`mi_umalloc`].
    pub fn mi_uzalloc_small(size: usize, block_size: *mut usize) -> *mut c_void;

    // -------------------------------------------------------------------------------------
    // C++ semantics allocation (these call the C++ new handler / abort on OOM
    // instead of returning null)
    // -------------------------------------------------------------------------------------

    /// Allocate `size` bytes with C++ `new` failure semantics.
    pub fn mi_new(size: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned to `alignment` with C++ `new` semantics.
    pub fn mi_new_aligned(size: usize, alignment: usize) -> *mut c_void;

    /// Allocate `size` bytes, returns null on OOM (noexcept variant).
    pub fn mi_new_nothrow(size: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned, returns null on OOM (noexcept variant).
    pub fn mi_new_aligned_nothrow(size: usize, alignment: usize) -> *mut c_void;

    /// Allocate `count * size` bytes with C++ `new[]` semantics.
    pub fn mi_new_n(count: usize, size: usize) -> *mut c_void;

    /// Re-allocate with C++ semantics (aborts on OOM).
    pub fn mi_new_realloc(p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Re-allocate `count*size` bytes with C++ semantics (aborts on OOM).
    pub fn mi_new_reallocn(p: *mut c_void, newcount: usize, size: usize) -> *mut c_void;
}

// -------------------------------------------------------------------------------------
// Process, threads, callbacks
// -------------------------------------------------------------------------------------

extern "C" {
    /// Eagerly free memory.
    ///
    /// If `force` is true, aggressively return memory to the OS (can be
    /// expensive!)
    pub fn mi_collect(force: bool);

    // NOTE: v3.5.0 still *declares* `mi_collect_reduce` and `mi_stats_merge`
    // in `mimalloc.h`, but no longer provides implementations; they are
    // intentionally not bound here.

    /// Return the mimalloc version number.
    ///
    /// For example version 3.5.0 returns the number `30500`.
    pub fn mi_version() -> c_int;

    /// Print the current option values.
    pub fn mi_options_print();

    /// Print process information (time and memory usage).
    pub fn mi_process_info_print();

    /// Print the current option values through an output function.
    pub fn mi_options_print_out(out: mi_output_fun, arg: *mut c_void);

    /// Print process information through an output function.
    pub fn mi_process_info_print_out(out: mi_output_fun, arg: *mut c_void);

    /// Return process information (time and memory usage). All parameters are
    /// optional (nullable) out-params.
    pub fn mi_process_info(
        elapsed_msecs: *mut usize,
        user_msecs: *mut usize,
        system_msecs: *mut usize,
        current_rss: *mut usize,
        peak_rss: *mut usize,
        current_commit: *mut usize,
        peak_commit: *mut usize,
        page_faults: *mut usize,
    );

    /// Initialize mimalloc on a thread.
    ///
    /// Should not be used as on most systems (pthreads, windows) this is done
    /// automatically.
    pub fn mi_thread_init();

    /// Uninitialize mimalloc on a thread.
    ///
    /// Ensures that any memory that is not freed yet (but will be freed by
    /// other threads in the future) is properly handled.
    ///
    /// Note: This function is thread safe.
    pub fn mi_thread_done();

    /// Communicate that this thread is part of a thread pool so reset/decommit
    /// happens more eagerly.
    pub fn mi_thread_set_in_threadpool();

    /// Initialize the process.
    ///
    /// Should not be used on most systems, as it's called by thread_init or the
    /// process loader.
    pub fn mi_process_init();

    /// Uninitialize the process, releasing all memory that is still allocated.
    pub fn mi_process_done();

    /// Register an output function.
    ///
    /// - `out` The output function, use `None` to output to stderr.
    /// - `arg` Argument that will be passed on to the output function.
    ///
    /// The `out` function is called to output any information from mimalloc,
    /// like verbose or warning messages.
    ///
    /// Note: This function is thread safe.
    pub fn mi_register_output(out: mi_output_fun, arg: *mut c_void);

    /// Register a deferred free function.
    ///
    /// See the mimalloc documentation for the detailed contract. At most one
    /// `deferred_free` function can be active.
    ///
    /// Note: This function is thread safe.
    pub fn mi_register_deferred_free(deferred_free: mi_deferred_free_fun, arg: *mut c_void);

    /// Register an error callback function.
    ///
    /// The `fun` function is called on an error in mimalloc after emitting
    /// an error message (through the output function).
    ///
    /// Note: This function is thread safe.
    pub fn mi_register_error(fun: mi_error_fun, arg: *mut c_void);
}

/// An output callback. Must be thread-safe.
///
/// See [`mi_stats_print_out`], [`mi_thread_stats_print_out`], [`mi_register_output`]
pub type mi_output_fun = Option<unsafe extern "C" fn(msg: *const c_char, arg: *mut c_void)>;

/// Type of deferred free functions. Must be thread-safe.
///
/// - `force`: If true, all outstanding items should be freed.
/// - `heartbeat` A monotonically increasing count.
/// - `arg` Argument that was passed at registration to hold extra state.
///
/// See [`mi_register_deferred_free`]
pub type mi_deferred_free_fun =
    Option<unsafe extern "C" fn(force: bool, heartbeat: c_ulonglong, arg: *mut c_void)>;

/// Type of error callback functions. Must be thread-safe.
///
/// - `err`: Error code (`EAGAIN`, `EFAULT`, `ENOMEM`, `EOVERFLOW`, `EINVAL`).
/// - `arg` Argument that was passed at registration to hold extra state.
///
/// See [`mi_register_error`]
pub type mi_error_fun = Option<unsafe extern "C" fn(code: c_int, arg: *mut c_void)>;

// -------------------------------------------------------------------------------------
// Statistics
// -------------------------------------------------------------------------------------

extern "C" {
    /// Print the main statistics.
    ///
    /// Ignores the passed in argument (should be null), and outputs to the
    /// registered output function or stderr by default. Kept for backwards
    /// compatibility.
    ///
    /// Most detailed when using a debug build.
    pub fn mi_stats_print(out: *mut c_void);

    /// Print the main statistics.
    ///
    /// Pass `None` for `out` to use the default. If `out` is provided, `arg` is
    /// passed as its second parameter.
    pub fn mi_stats_print_out(out: mi_output_fun, arg: *mut c_void);

    /// Reset statistics.
    ///
    /// Note: This function is thread safe.
    pub fn mi_stats_reset();

    // NOTE: `mi_stats_merge` is declared upstream in v3.5.0 but has no
    // implementation anymore; per-heap stats merge into their sub-process
    // automatically. Use [`mi_stats_get_json`] for aggregated numbers.

    /// Get the statistics for the current subprocess aggregated over all its
    /// heaps as JSON.
    ///
    /// Returns a pointer to a freshly allocated buffer (to be freed with
    /// [`mi_free`](crate::mi_free)) if `buf` is null, or writes into `buf` when
    /// it points to a caller-provided buffer of `buf_size` bytes. Returns null
    /// on failure.
    pub fn mi_stats_get_json(buf_size: usize, buf: *mut c_char) -> *mut c_char;

    /// Get the aggregated JSON statistics for a specific heap.
    ///
    /// Same buffer conventions as [`mi_stats_get_json`].
    pub fn mi_heap_stats_get_json(
        heap: *mut mi_heap_t,
        buf_size: usize,
        buf: *mut c_char,
    ) -> *mut c_char;

    /// Get the aggregated JSON statistics for a specific subprocess.
    ///
    /// Same buffer conventions as [`mi_stats_get_json`].
    pub fn mi_subproc_stats_get_json(
        subproc: mi_subproc_id_t,
        buf_size: usize,
        buf: *mut c_char,
    ) -> *mut c_char;

    /// Print statistics for a specific heap.
    pub fn mi_heap_stats_print_out(heap: *mut mi_heap_t, out: mi_output_fun, arg: *mut c_void);

    /// Print statistics for a specific subprocess.
    pub fn mi_subproc_stats_print_out(
        subproc: mi_subproc_id_t,
        out: mi_output_fun,
        arg: *mut c_void,
    );

    /// Print per-heap segregated statistics for a subprocess.
    pub fn mi_subproc_heap_stats_print_out(
        subproc: mi_subproc_id_t,
        out: mi_output_fun,
        arg: *mut c_void,
    );

    /// Print out heap statistics for this thread.
    ///
    /// Deprecated upstream; prefer [`mi_heap_stats_print_out`].
    pub fn mi_thread_stats_print_out(out: mi_output_fun, arg: *mut c_void);
}

// -------------------------------------------------------------------------------------
// Runtime options
// -------------------------------------------------------------------------------------

/// Runtime options. All options are numeric; boolean options take 0/1 values.
///
/// The constants below mirror the `mi_option_e` enum in `mimalloc.h` **in
/// declaration order**; do not reorder them.
pub type mi_option_t = c_int;

// stable options
/// Print error messages to `stderr`.
pub const mi_option_show_errors: mi_option_t = 0;

/// Print statistics to `stderr` when the program is done.
pub const mi_option_show_stats: mi_option_t = 1;

/// Print verbose messages to `stderr`.
pub const mi_option_verbose: mi_option_t = 2;

// advanced options
/// Deprecated in v3: eager commit of entire segments (kept for compatibility).
pub const mi_option_deprecated_eager_commit: mi_option_t = 3;

/// Eager commit arenas? Use 2 to enable just on overcommit systems (=2).
pub const mi_option_arena_eager_commit: mi_option_t = 4;

/// Should a memory purge decommit? (=1). Set to 0 to use memory reset on a
/// purge (instead of decommit).
pub const mi_option_purge_decommits: mi_option_t = 5;

/// Allow use of large (2 or 4 MiB) OS pages, implies eager commit.
pub const mi_option_allow_large_os_pages: mi_option_t = 6;

/// Reserve N huge OS pages (1GiB pages) at startup.
pub const mi_option_reserve_huge_os_pages: mi_option_t = 7;

/// Reserve huge OS pages at a specific NUMA node.
pub const mi_option_reserve_huge_os_pages_at: mi_option_t = 8;

/// Reserve specified amount of OS memory in an arena at startup (value in KiB,
/// see `mi_option_get_size`).
pub const mi_option_reserve_os_memory: mi_option_t = 9;

/// Deprecated in v3.
pub const mi_option_deprecated_segment_cache: mi_option_t = 10;

/// Deprecated in v3.
pub const mi_option_deprecated_page_reset: mi_option_t = 11;

/// Deprecated in v3.
pub const mi_option_deprecated_abandoned_page_purge: mi_option_t = 12;

/// Deprecated in v3.
pub const mi_option_deprecated_segment_reset: mi_option_t = 13;

/// Deprecated in v3.
pub const mi_option_deprecated_eager_commit_delay: mi_option_t = 14;

/// Memory purging is delayed by N milliseconds (=10).
pub const mi_option_purge_delay: mi_option_t = 15;

/// Pretend there are at most N NUMA nodes (=0: use all detected nodes).
pub const mi_option_use_numa_nodes: mi_option_t = 16;

/// Do not use OS memory for allocation (but only programmatically reserved
/// arenas).
pub const mi_option_disallow_os_alloc: mi_option_t = 17;

/// Tag used for OS logging (macOS only for now) (=100).
pub const mi_option_os_tag: mi_option_t = 18;

/// Issue at most N error messages.
pub const mi_option_max_errors: mi_option_t = 19;

/// Issue at most N warning messages.
pub const mi_option_max_warnings: mi_option_t = 20;

/// Deprecated in v3.
pub const mi_option_deprecated_max_segment_reclaim: mi_option_t = 21;

/// Release all memory on exit (sometimes used for dynamic unloading but can be
/// unsafe).
pub const mi_option_destroy_on_exit: mi_option_t = 22;

/// Initial memory size for arena reservation (= 1 GiB on 64-bit; value in KiB).
pub const mi_option_arena_reserve: mi_option_t = 23;

/// Multiplier for `purge_delay` for the purging delay for arenas (=10).
pub const mi_option_arena_purge_mult: mi_option_t = 24;

/// Deprecated in v3.
pub const mi_option_deprecated_purge_extend_delay: mi_option_t = 25;

/// Do not use arena's for allocation (except with specific arena ids).
pub const mi_option_disallow_arena_alloc: mi_option_t = 26;

/// Retry on out-of-memory for N milliseconds (=400, Windows only).
pub const mi_option_retry_on_oom: mi_option_t = 27;

/// Deprecated in v3.
pub const mi_option_deprecated_visit_abandoned: mi_option_t = 28;

/// Only used when building with `MI_GUARDED`: minimal rounded object size for
/// guarded objects (=0).
pub const mi_option_guarded_min: mi_option_t = 29;

/// Only used when building with `MI_GUARDED`: maximal rounded object size for
/// guarded objects (=0).
pub const mi_option_guarded_max: mi_option_t = 30;

/// Disregard minimal alignment requirement to always place guarded blocks
/// exactly in front of a guard page (=0).
pub const mi_option_guarded_precise: mi_option_t = 31;

/// 1 out of N allocations in the min/max range will be guarded (=1000).
pub const mi_option_guarded_sample_rate: mi_option_t = 32;

/// Sample seed to allow (more) deterministic re-execution when a guard page is
/// triggered (=0).
pub const mi_option_guarded_sample_seed: mi_option_t = 33;

/// Collect heaps every N generic allocation calls (=10000).
pub const mi_option_generic_collect: mi_option_t = 34;

/// Reclaim abandoned pages on a free (-1 disallows always, 0 allows if the
/// page originated from the current heap, 1 allows always).
pub const mi_option_page_reclaim_on_free: mi_option_t = 35;

/// Retain N full (small) pages per size class (=2).
pub const mi_option_page_full_retain: mi_option_t = 36;

/// Max candidate pages to consider for allocation (=4).
pub const mi_option_page_max_candidates: mi_option_t = 37;

/// Max user space virtual address bits to consider (=48).
pub const mi_option_max_vabits: mi_option_t = 38;

/// Commit the full pagemap (to always catch invalid pointer uses) (=0).
pub const mi_option_pagemap_commit: mi_option_t = 39;

/// Commit page memory on demand.
pub const mi_option_page_commit_on_demand: mi_option_t = 40;

/// Don't reclaim pages of the same originating heap if we already own N pages
/// (in that size class) (=-1 unlimited).
pub const mi_option_page_max_reclaim: mi_option_t = 41;

/// Don't reclaim pages across threads if we already own N pages (in that size
/// class) (=16).
pub const mi_option_page_cross_thread_max_reclaim: mi_option_t = 42;

/// Allow transparent huge pages? (=1, on Android =0). Set to 0 to disable THP
/// for the process.
pub const mi_option_allow_thp: mi_option_t = 43;

/// Set minimal purge size in KiB (=0, defaults to 64 or 2048 if THP enabled).
pub const mi_option_minimal_purge_size: mi_option_t = 44;

/// Maximal object size that can be allocated in an arena in KiB (=2 GiB on
/// 64-bit).
pub const mi_option_arena_max_object_size: mi_option_t = 45;

/// Prefer NUMA-local arena allocation (experimental).
pub const mi_option_arena_is_numa_local: mi_option_t = 46;

/// One past the last option.
pub const _mi_option_last: mi_option_t = 47;

// legacy option names (kept so existing code keeps compiling against v3)
/// Legacy alias for [`mi_option_deprecated_eager_commit`] (no-op in v3).
pub const mi_option_eager_commit: mi_option_t = mi_option_deprecated_eager_commit;

/// Legacy alias for [`mi_option_allow_large_os_pages`].
pub const mi_option_large_os_pages: mi_option_t = mi_option_allow_large_os_pages;

/// Legacy alias for [`mi_option_arena_eager_commit`].
pub const mi_option_eager_region_commit: mi_option_t = mi_option_arena_eager_commit;

/// Legacy alias for [`mi_option_purge_decommits`].
pub const mi_option_reset_decommits: mi_option_t = mi_option_purge_decommits;

/// Legacy alias for [`mi_option_purge_delay`].
pub const mi_option_reset_delay: mi_option_t = mi_option_purge_delay;

/// Legacy alias for [`mi_option_disallow_os_alloc`].
pub const mi_option_limit_os_alloc: mi_option_t = mi_option_disallow_os_alloc;

/// Legacy alias for [`mi_option_deprecated_eager_commit_delay`] (no-op in v3).
pub const mi_option_eager_commit_delay: mi_option_t = mi_option_deprecated_eager_commit_delay;

/// Legacy alias for [`mi_option_deprecated_purge_extend_delay`] (no-op in v3).
pub const mi_option_purge_extend_delay: mi_option_t = mi_option_deprecated_purge_extend_delay;

extern "C" {
    /// Returns true if the provided option is enabled.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_is_enabled(option: mi_option_t) -> bool;

    /// Enable the given (boolean) option.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_enable(option: mi_option_t);

    /// Disable the given (boolean) option.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_disable(option: mi_option_t);

    /// Enable or disable the given option.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_set_enabled(option: mi_option_t, enable: bool);

    /// If the given option has not yet been initialized with [`mi_option_set`]
    /// or [`mi_option_set_enabled`], enables or disables the option. If it has,
    /// this function does nothing.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_set_enabled_default(option: mi_option_t, enable: bool);

    /// Returns the value of the provided option.
    ///
    /// The value of boolean options is 1 or 0, however experimental options
    /// exist which take a numeric value, which is the intended use of this
    /// function.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_get(option: mi_option_t) -> c_long;

    /// Returns the option value clamped between `min` and `max` (inclusive).
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_get_clamp(option: mi_option_t, min: c_long, max: c_long) -> c_long;

    /// Returns the value of size-valued options converted to bytes (options
    /// like [`mi_option_arena_reserve`] are stored internally in KiB).
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_get_size(option: mi_option_t) -> usize;

    /// Set the option to the given value.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_set(option: mi_option_t, value: c_long);

    /// If the given option has not yet been set explicitly, sets the option to
    /// the given value. Otherwise does nothing.
    ///
    /// Note: this function is not thread safe.
    pub fn mi_option_set_default(option: mi_option_t, value: c_long);
}

// -------------------------------------------------------------------------------------
// First-class heaps
// -------------------------------------------------------------------------------------

/// First-class heaps that can be destroyed in one go.
///
/// In v3 heaps are *not* thread-local anymore: they can allocate from any
/// thread (and blocks can be freed from any thread). Heaps keep allocations in
/// separate pages from each other (but share the arenas and freed pages).
///
/// # Example
///
/// ```
/// use better_mimalloc_sys as mi;
/// unsafe {
///     let h = mi::mi_heap_new();
///     assert!(!h.is_null());
///     let p = mi::mi_heap_malloc(h, 50);
///     assert!(!p.is_null());
///
///     // use p...
///     mi::mi_free(p);
///
///     // Clean up the heap. Note that pointers allocated from `h`
///     // are *not* invalidated by `mi_heap_delete`. You would have
///     // to use (the very dangerous) `mi_heap_destroy` for that
///     // behavior.
///     mi::mi_heap_delete(h);
/// }
/// ```
pub enum mi_heap_t {}

/// An area of heap space containing blocks of a single size.
///
/// The bytes in freed blocks are `committed - used`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct mi_heap_area_t {
    /// Start of the area containing heap blocks.
    pub blocks: *mut c_void,
    /// Bytes reserved for this area (virtual).
    pub reserved: usize,
    /// Current committed bytes for this area.
    pub committed: usize,
    /// Number of allocated blocks in use.
    pub used: usize,
    /// Size in bytes of one block.
    pub block_size: usize,
    /// Size in bytes of a full block including padding and metadata.
    pub full_block_size: usize,
    /// Reserved for internal use (was `heap_tag` in v2).
    pub reserved1: *mut c_void,
}

/// Visitor function passed to [`mi_heap_visit_blocks`]
///
/// Should return `true` to continue, and `false` to stop visiting (i.e. break)
///
/// This function is always first called for every `area` with `block` as a null
/// pointer. If `visit_all_blocks` was `true`, the function is then called for
/// every allocated block in that area.
pub type mi_block_visit_fun = Option<
    unsafe extern "C" fn(
        heap: *const mi_heap_t,
        area: *const mi_heap_area_t,
        block: *mut c_void,
        block_size: usize,
        arg: *mut c_void,
    ) -> bool,
>;

/// Visitor function passed to [`mi_subproc_visit_heaps`].
pub type mi_heap_visit_fun =
    Option<unsafe extern "C" fn(heap: *mut mi_heap_t, arg: *mut c_void) -> bool>;

extern "C" {
    /// Create a new heap that can be used for allocation.
    pub fn mi_heap_new() -> *mut mi_heap_t;

    /// Create a new heap that only allocates in the specified arena.
    pub fn mi_heap_new_in_arena(arena_id: mi_arena_id_t) -> *mut mi_heap_t;

    /// Delete a previously allocated heap.
    ///
    /// This will release resources and migrate any still allocated blocks in
    /// this heap (efficiently) back to the main heap.
    pub fn mi_heap_delete(heap: *mut mi_heap_t);

    /// Destroy a heap, freeing all its still allocated blocks.
    ///
    /// Use with care as this will free all blocks still allocated in the heap.
    /// However, this can be a very efficient way to free all heap memory in one
    /// go.
    pub fn mi_heap_destroy(heap: *mut mi_heap_t);

    /// Pin allocations of a heap to a specific NUMA node.
    pub fn mi_heap_set_numa_affinity(heap: *mut mi_heap_t, numa_node: c_int);

    /// Release outstanding resources in a specific heap.
    ///
    /// See also [`mi_collect`].
    pub fn mi_heap_collect(heap: *mut mi_heap_t, force: bool);

    /// Return the main heap (that backs `mi_malloc` et al).
    pub fn mi_heap_main() -> *mut mi_heap_t;

    /// Return the heap that contains `p` (must be a heap block).
    pub fn mi_heap_of(p: *const c_void) -> *mut mi_heap_t;

    /// Does this heap contain a pointer to a previously allocated block?
    ///
    /// `p` must be a pointer to a previously allocated block (in any heap) --
    /// it cannot be some random pointer!
    pub fn mi_heap_contains(heap: *const mi_heap_t, p: *const c_void) -> bool;

    /// Does *any* heap contain a pointer to a previously allocated block?
    ///
    /// `p` must be a pointer to a previously allocated block (or null).
    pub fn mi_any_heap_contains(p: *const c_void) -> bool;

    /// Equivalent to [`mi_malloc`](crate::mi_malloc), but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_malloc(heap: *mut mi_heap_t, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_zalloc`](crate::mi_zalloc), but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_zalloc(heap: *mut mi_heap_t, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_calloc`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_calloc(heap: *mut mi_heap_t, count: usize, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_mallocn`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_mallocn(heap: *mut mi_heap_t, count: usize, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_malloc_small`], but allocates out of the specific
    /// heap instead of the main one.
    ///
    /// `size` must be smaller or equal to [`MI_SMALL_SIZE_MAX`].
    pub fn mi_heap_malloc_small(heap: *mut mi_heap_t, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_zalloc_small`], but allocates out of the specific
    /// heap instead of the main one.
    pub fn mi_heap_zalloc_small(heap: *mut mi_heap_t, size: usize) -> *mut c_void;

    /// Equivalent to [`mi_realloc`](crate::mi_realloc), but allocates out of
    /// the specific heap instead of the main one.
    pub fn mi_heap_realloc(heap: *mut mi_heap_t, p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Equivalent to [`mi_reallocn`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_reallocn(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        count: usize,
        size: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_reallocf`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_reallocf(heap: *mut mi_heap_t, p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Equivalent to [`mi_strdup`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_strdup(heap: *mut mi_heap_t, s: *const c_char) -> *mut c_char;

    /// Equivalent to [`mi_strndup`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_strndup(heap: *mut mi_heap_t, s: *const c_char, n: usize) -> *mut c_char;

    /// Equivalent to [`mi_realpath`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_realpath(
        heap: *mut mi_heap_t,
        fname: *const c_char,
        resolved_name: *mut c_char,
    ) -> *mut c_char;

    /// Equivalent to [`mi_malloc_aligned`](crate::mi_malloc_aligned), but
    /// allocates out of the specific heap instead of the main one.
    pub fn mi_heap_malloc_aligned(
        heap: *mut mi_heap_t,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_malloc_aligned_at`], but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_malloc_aligned_at(
        heap: *mut mi_heap_t,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_zalloc_aligned`](crate::mi_zalloc_aligned), but
    /// allocates out of the specific heap instead of the main one.
    pub fn mi_heap_zalloc_aligned(
        heap: *mut mi_heap_t,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_zalloc_aligned_at`], but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_zalloc_aligned_at(
        heap: *mut mi_heap_t,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_calloc_aligned`], but allocates out of the specific
    /// heap instead of the main one.
    pub fn mi_heap_calloc_aligned(
        heap: *mut mi_heap_t,
        count: usize,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_calloc_aligned_at`], but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_calloc_aligned_at(
        heap: *mut mi_heap_t,
        count: usize,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_realloc_aligned`](crate::mi_realloc_aligned), but
    /// allocates out of the specific heap instead of the main one.
    pub fn mi_heap_realloc_aligned(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_realloc_aligned_at`], but allocates out of the
    /// specific heap instead of the main one.
    pub fn mi_heap_realloc_aligned_at(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Equivalent to [`mi_rezalloc`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_rezalloc(heap: *mut mi_heap_t, p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Equivalent to [`mi_recalloc`], but allocates out of the specific heap
    /// instead of the main one.
    pub fn mi_heap_recalloc(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newcount: usize,
        size: usize,
    ) -> *mut c_void;

    /// Aligned version of [`mi_heap_rezalloc`].
    pub fn mi_heap_rezalloc_aligned(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Offset-aligned version of [`mi_heap_rezalloc`].
    pub fn mi_heap_rezalloc_aligned_at(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newsize: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Aligned version of [`mi_heap_recalloc`].
    pub fn mi_heap_recalloc_aligned(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Offset-aligned version of [`mi_heap_recalloc`].
    pub fn mi_heap_recalloc_aligned_at(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        newcount: usize,
        size: usize,
        alignment: usize,
        offset: usize,
    ) -> *mut c_void;

    /// Visit all areas and blocks in `heap`.
    ///
    /// If `visit_blocks` is false, the `visitor` is only called once for
    /// every heap area. If it's true, the `visitor` is also called for every
    /// allocated block inside every area (with `!block.is_null()`). Return
    /// `false` from the `visitor` to return early.
    ///
    /// `arg` is an extra argument passed into the `visitor`.
    ///
    /// Returns `true` if all areas and blocks were visited.
    ///
    /// Passing a `None` visitor is allowed, and is a no-op.
    pub fn mi_heap_visit_blocks(
        heap: *mut mi_heap_t,
        visit_blocks: bool,
        visitor: mi_block_visit_fun,
        arg: *mut c_void,
    ) -> bool;

    /// Visit abandoned areas and blocks in `heap` (from threads that died
    /// while their pages were still in use by this heap).
    pub fn mi_heap_visit_abandoned_blocks(
        heap: *mut mi_heap_t,
        visit_blocks: bool,
        visitor: mi_block_visit_fun,
        arg: *mut c_void,
    ) -> bool;

    /// Check whether the page containing `p` is under-utilized.
    ///
    /// # Safety
    /// Assumes the page belonging to `p` is only accessed by the calling thread.
    pub fn mi_unsafe_heap_page_is_under_utilized(
        heap: *mut mi_heap_t,
        p: *mut c_void,
        perc_threshold: usize,
    ) -> bool;

    /// Deprecated: use [`mi_any_heap_contains`] instead.
    pub fn mi_check_owned(p: *const c_void) -> bool;
}

// -------------------------------------------------------------------------------------
// Thread-local heaps ("theaps")
//
// A "theap" is a thread-local heap. This API is only provided for special
// circumstances like runtimes that already have a thread-local context and can
// store the theap there for (slightly) faster allocations. Theaps are
// first-class, but can only allocate from the same thread that created it (or
// the thread that installed it as the default).
// -------------------------------------------------------------------------------------

/// Thread-local heap. See the module docs on `mi_theap_*` functions.
pub enum mi_theap_t {}

extern "C" {
    /// Return the thread-local heap belonging to `heap`.
    pub fn mi_heap_theap(heap: *mut mi_heap_t) -> *mut mi_theap_t;

    /// Make `theap` the default for the current thread; returns the previous
    /// default. After this call `malloc` etc. allocate from `theap`.
    pub fn mi_theap_set_default(theap: *mut mi_theap_t) -> *mut mi_theap_t;

    /// Return the current default theap for this thread.
    pub fn mi_theap_get_default() -> *mut mi_theap_t;

    /// Release outstanding resources in a specific theap.
    pub fn mi_theap_collect(theap: *mut mi_theap_t, force: bool);

    /// Allocate `size` bytes out of `theap` (same-thread only).
    pub fn mi_theap_malloc(theap: *mut mi_theap_t, size: usize) -> *mut c_void;

    /// Allocate zero-initialized `size` bytes out of `theap` (same-thread only).
    pub fn mi_theap_zalloc(theap: *mut mi_theap_t, size: usize) -> *mut c_void;

    /// Allocate `count * size` zero-initialized bytes out of `theap`.
    pub fn mi_theap_calloc(theap: *mut mi_theap_t, count: usize, size: usize) -> *mut c_void;

    /// Allocate a small object out of `theap` (`size <= MI_SMALL_SIZE_MAX`).
    pub fn mi_theap_malloc_small(theap: *mut mi_theap_t, size: usize) -> *mut c_void;

    /// Allocate a small zero-initialized object out of `theap`.
    pub fn mi_theap_zalloc_small(theap: *mut mi_theap_t, size: usize) -> *mut c_void;

    /// Allocate `size` bytes aligned by `alignment` out of `theap`.
    pub fn mi_theap_malloc_aligned(
        theap: *mut mi_theap_t,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Allocate zero-initialized `size` bytes aligned by `alignment` out of `theap`.
    pub fn mi_theap_zalloc_aligned(
        theap: *mut mi_theap_t,
        size: usize,
        alignment: usize,
    ) -> *mut c_void;

    /// Re-allocate to `newsize` bytes out of `theap`.
    ///
    /// Note: `p` must have been allocated from the same theap.
    pub fn mi_theap_realloc(theap: *mut mi_theap_t, p: *mut c_void, newsize: usize) -> *mut c_void;

    /// Zero-initialized re-allocation out of `theap`.
    pub fn mi_theap_rezalloc(theap: *mut mi_theap_t, p: *mut c_void, newsize: usize)
        -> *mut c_void;

    /// Set the guarded-object sample rate on a theap (requires a build with
    /// `MI_GUARDED`). A rate of 0 disables guard pages, 1 guards every object.
    /// A seed of 0 uses a random start point.
    pub fn mi_theap_guarded_set_sample_rate(
        theap: *mut mi_theap_t,
        sample_rate: usize,
        seed: usize,
    );

    /// Restrict guarded objects to objects with (rounded) sizes within
    /// `[min, max]`.
    pub fn mi_theap_guarded_set_size_bound(theap: *mut mi_theap_t, min: usize, max: usize);

    /// Deprecated: visit areas/blocks of a theap; prefer [`mi_heap_visit_blocks`].
    pub fn mi_theap_visit_blocks(
        theap: *const mi_theap_t,
        visit_blocks: bool,
        visitor: mi_block_visit_fun,
        arg: *mut c_void,
    ) -> bool;
}

// -------------------------------------------------------------------------------------
// Arenas
// -------------------------------------------------------------------------------------

/// Arena identifier. Opaque handle to a reserved memory arena.
pub type mi_arena_id_t = *mut c_void;

extern "C" {
    /// Was mimalloc redirected by overriding malloc?
    pub fn mi_is_redirected() -> bool;

    /// Reserve `pages` huge OS pages (1 GiB each), evenly interleaved over
    /// `numa_nodes` nodes, waiting at most `timeout_msecs`.
    pub fn mi_reserve_huge_os_pages_interleave(
        pages: usize,
        numa_nodes: usize,
        timeout_msecs: usize,
    ) -> c_int;

    /// Reserve `pages` huge OS pages at NUMA node `numa_node`.
    pub fn mi_reserve_huge_os_pages_at(
        pages: usize,
        numa_node: c_int,
        timeout_msecs: usize,
    ) -> c_int;

    /// Deprecated: use [`mi_reserve_huge_os_pages_at_ex`].
    pub fn mi_reserve_huge_os_pages(
        pages: usize,
        max_secs: c_double,
        pages_reserved: *mut usize,
    ) -> c_int;

    /// Reserve OS memory for use by mimalloc.
    ///
    /// Reserved areas are used before allocating from the OS again.
    pub fn mi_reserve_os_memory(size: usize, commit: bool, allow_large: bool) -> c_int;

    /// Manage a particular memory area for use by mimalloc.
    ///
    /// The area should already be allocated/available and its start & size
    /// should be aligned to at least [`mi_arena_min_alignment`].
    ///
    /// # Safety
    /// mimalloc will likely segfault when allocating from the arena if the
    /// memory range is not valid or misaligned.
    pub fn mi_manage_os_memory(
        start: *mut c_void,
        size: usize,
        is_committed: bool,
        is_pinned: bool,
        is_zero: bool,
        numa_node: c_int,
    ) -> bool;

    /// Reserve huge OS pages at a numa node, optionally as an exclusive arena,
    /// returning the arena id.
    pub fn mi_reserve_huge_os_pages_at_ex(
        pages: usize,
        numa_node: c_int,
        timeout_msecs: usize,
        exclusive: bool,
        arena_id: *mut mi_arena_id_t,
    ) -> c_int;

    /// Reserve OS memory for use by mimalloc, optionally as an exclusive arena,
    /// returning the arena id. Returns 0 on success.
    pub fn mi_reserve_os_memory_ex(
        size: usize,
        commit: bool,
        allow_large: bool,
        exclusive: bool,
        arena_id: *mut mi_arena_id_t,
    ) -> c_int;

    /// Manage a particular memory area for use by mimalloc as an exclusive
    /// arena, returning the arena id.
    ///
    /// # Safety
    /// mimalloc will likely segfault when allocating from the arena if the
    /// memory range is not valid or is not aligned with
    /// [`mi_arena_min_alignment`].
    pub fn mi_manage_os_memory_ex(
        start: *mut c_void,
        size: usize,
        is_committed: bool,
        is_pinned: bool,
        is_zero: bool,
        numa_node: c_int,
        exclusive: bool,
        arena_id: *mut mi_arena_id_t,
    ) -> bool;

    /// Manage a particular memory area with a commit callback (very
    /// experimental).
    ///
    /// # Safety
    /// See `mi_manage_memory` in the mimalloc documentation; the commit
    /// callback is invoked with raw page ranges of the managed area.
    pub fn mi_manage_memory(
        start: *mut c_void,
        size: usize,
        is_committed: bool,
        is_pinned: bool,
        is_zero: bool,
        numa_node: c_int,
        exclusive: bool,
        commit_fun: mi_commit_fun,
        commit_fun_arg: *mut c_void,
        arena_id: *mut mi_arena_id_t,
    ) -> bool;

    /// Debug output of all arenas to stderr.
    pub fn mi_debug_show_arenas();

    /// Output of all arenas through an output function.
    pub fn mi_arenas_print();

    /// Minimum required alignment for user-managed arena memory.
    pub fn mi_arena_min_alignment() -> usize;

    /// Minimum size for a (user-managed) arena.
    pub fn mi_arena_min_size() -> usize;

    /// Maximum object size that can be allocated in an arena.
    pub fn mi_arena_max_object_size() -> usize;

    /// Return the memory area of `arena_id` and its size.
    ///
    /// # Safety
    /// `arena_id` must refer to an existing arena.
    pub fn mi_arena_area(arena_id: mi_arena_id_t, size: *mut usize) -> *mut c_void;

    /// Does this arena contain a pointer to a previously allocated block?
    pub fn mi_arena_contains(arena_id: mi_arena_id_t, p: *const c_void) -> bool;
}

/// Commit callback for [`mi_manage_memory`] (very experimental).
pub type mi_commit_fun = Option<
    unsafe extern "C" fn(
        commit: bool,
        start: *mut c_void,
        size: usize,
        is_zero: *mut bool,
        user_arg: *mut c_void,
    ) -> bool,
>;

// -------------------------------------------------------------------------------------
// Subprocesses
// -------------------------------------------------------------------------------------

/// Identifier of a mimalloc sub-process whose memory arenas stay fully
/// separated from the rest of the process (and get no inter-process
/// reclamation).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct mi_subproc_id_t {
    /// Internal opaque payload.
    _mi_subproc_id: *mut c_void,
}

extern "C" {
    /// Return the main sub-process identifier (of the whole program).
    pub fn mi_subproc_main() -> mi_subproc_id_t;

    /// Return the current sub-process identifier.
    pub fn mi_subproc_current() -> mi_subproc_id_t;

    /// Create a new sub-process.
    pub fn mi_subproc_new() -> mi_subproc_id_t;

    /// Destroy a previously created sub-process (not the main one).
    pub fn mi_subproc_destroy(subproc: mi_subproc_id_t);

    /// Add the current thread to a sub-process; call right after creating the
    /// thread and before any allocation happened on it.
    pub fn mi_subproc_add_current_thread(subproc: mi_subproc_id_t);

    /// Visit all heaps of a sub-process.
    ///
    /// Returns `false` if visiting stopped early (via the visitor returning
    /// `false`) or failed.
    pub fn mi_subproc_visit_heaps(
        subproc: mi_subproc_id_t,
        visitor: mi_heap_visit_fun,
        arg: *mut c_void,
    ) -> bool;

    /// Deprecated: use [`mi_is_in_heap_region`] replacement
    /// [`mi_any_heap_contains`] where possible.
    pub fn mi_is_in_heap_region(p: *const c_void) -> bool;
}

#[cfg(test)]
mod tests {
    // NOTE: avoid `crate::` paths here; ctest2 re-parses this file in a
    // synthesized module tree where `crate::` cannot resolve. The core
    // allocation functions live one module up (crate root).
    use super::super::mi_malloc;
    use super::*;

    #[test]
    fn it_calculates_usable_size() {
        let ptr = unsafe { mi_malloc(32) } as *mut u8;
        let usable_size = unsafe { mi_usable_size(ptr as *mut c_void) };
        assert!(
            usable_size >= 32,
            "usable_size should at least equal to the allocated size"
        );
        unsafe { super::super::mi_free(ptr as *mut c_void) };
    }

    #[test]
    fn runtime_stable_option() {
        fn assert_runtime_roundtrip(option: mi_option_t) {
            let original = unsafe { mi_option_get(option) };
            let updated = if original == 0 { 1 } else { 0 };

            unsafe { mi_option_set(option, updated) };
            assert_eq!(unsafe { mi_option_get(option) }, updated);

            unsafe { mi_option_set(option, original) };
            assert_eq!(unsafe { mi_option_get(option) }, original);
        }

        assert_runtime_roundtrip(mi_option_show_errors);
        assert_runtime_roundtrip(mi_option_show_stats);
        assert_runtime_roundtrip(mi_option_verbose);
    }

    #[test]
    fn option_indices_match_upstream_enum_order() {
        assert_eq!(mi_option_generic_collect, 34);
        assert_eq!(mi_option_allow_thp, 43);
        assert_eq!(mi_option_page_full_retain, 36);
        assert_eq!(_mi_option_last, 47);
    }

    #[test]
    fn it_gets_version_string_shape() {
        // v3.5.0 == 30500
        assert_eq!(unsafe { mi_version() } as u32, 30_500);
    }

    #[test]
    fn it_frees_with_size() {
        let ptr = unsafe { mi_malloc(64) } as *mut u8;
        assert!(!ptr.is_null());
        unsafe {
            mi_free_size(ptr as *mut c_void, 64);
        }
    }

    #[test]
    fn heap_lifecycle_works() {
        unsafe {
            let heap = mi_heap_new();
            assert!(!heap.is_null());
            let p = mi_heap_malloc(heap, 128);
            assert!(!p.is_null());
            assert!(mi_heap_contains(heap, p));
            assert!(mi_any_heap_contains(p));
            super::super::mi_free(p);
            mi_heap_delete(heap);
        }
    }

    #[test]
    fn umalloc_returns_block_size() {
        unsafe {
            let mut block_size: usize = 0;
            let p = mi_umalloc(100, &mut block_size);
            assert!(!p.is_null());
            assert!(block_size >= 100);
            mi_ufree(p, core::ptr::null_mut());
        }
    }

    #[test]
    fn arena_helpers_report_sane_values() {
        assert!(unsafe { mi_arena_min_alignment() } > 0);
        assert!(unsafe { mi_arena_min_size() } > 0);
        assert!(unsafe { mi_arena_max_object_size() } > 0);
    }

    #[test]
    fn theap_default_roundtrip() {
        unsafe {
            let before = mi_theap_get_default();
            assert!(!before.is_null());
            // Setting the same default back keeps allocations working.
            let prev = mi_theap_set_default(before);
            assert!(!prev.is_null());
            assert_eq!(mi_theap_get_default(), before);
        }
    }
}
