// Copyright 2019 Octavian Oncescu

#![no_std]
#![cfg_attr(
    feature = "nightly_allocator_api",
    feature(allocator_api),
    feature(ptr_metadata)
)]

//! A drop-in global allocator wrapper around the [mimalloc](https://github.com/microsoft/mimalloc) allocator (v3.5.0).
//! This crate exposes mimalloc's tuning knobs, tracks upstream releases, and
//! wraps the full v3 API surface: first-class heaps, thread-local theaps,
//! arenas, sub-processes, JSON statistics and guarded allocations.
//!
//! ## Usage
//! ```rust,ignore
//! use better_mimalloc_rs::MiMalloc;
//!
//! #[global_allocator]
//! static GLOBAL: MiMalloc = MiMalloc;
//! ```
//!
//! ## Usage with secure mode
//! Using secure mode adds guard pages,
//! randomized allocation, encrypted free lists, etc. The performance penalty is usually
//! around 10% according to [mimalloc's](https://github.com/microsoft/mimalloc)
//! own benchmarks.
//!
//! To enable secure mode, put in `Cargo.toml`:
//! ```rust,ignore
//! [dependencies]
//! better_mimalloc_rs = { version = "*", features = ["secure"] }
//! ```
//!
//! ## Feature flags
//!
//! | Feature | Description |
//! | :- | :- |
//! | `extended` | Full v3.5.0 API: [`Heap`], [`Theap`], [`Subproc`], [`arena`], stats, options |
//! | `config` | [`MiMallocConfig`] + compile-time `MIMALLOC_CFG_*` env knobs (implies `extended`) |
//! | `arena` | Deprecated alias of `extended` (the v3 arena API is always included there) |
//! | `nightly_allocator_api` | `core::alloc::Allocator` impl for `MiMalloc` (nightly only, implies `extended`) |
//! | `secure`, `override`, `debug`, `debug_in_debug`, `local_dynamic_tls`, `no_thp`, `win_direct_tls` | Build-time mimalloc configuration |

extern crate alloc;
extern crate better_mimalloc_sys as ffi;

#[cfg(feature = "extended")]
pub mod arena;
#[cfg(feature = "config")]
pub mod config;
#[cfg(feature = "extended")]
mod extended;
#[cfg(feature = "extended")]
pub mod heap;
#[cfg(feature = "extended")]
pub mod stats;
#[cfg(feature = "extended")]
pub mod subproc;
#[cfg(feature = "extended")]
pub mod theap;

#[cfg(feature = "nightly_allocator_api")]
mod allocator_api;

#[cfg(feature = "config")]
pub use config::MiMallocConfig;

// Option constants are re-exported at the crate root when `config` is enabled;
// with plain `extended` they are available through `ffi::*`.
#[cfg(feature = "config")]
pub use config::option_from_name;
#[cfg(feature = "config")]
pub use ffi::mi_option_t as MiOption;

#[cfg(feature = "extended")]
pub use heap::Heap;
#[cfg(feature = "extended")]
pub use stats::{ProcessInfo, StatsError, StatsJson};
#[cfg(feature = "extended")]
pub use subproc::Subproc;
#[cfg(feature = "extended")]
pub use theap::Theap;

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;
use ffi::*;

/// Drop-in mimalloc global allocator.
///
/// ## Usage
/// ```rust,ignore
/// use better_mimalloc_rs::MiMalloc;
///
/// #[global_allocator]
/// static GLOBAL: MiMalloc = MiMalloc;
/// ```
pub struct MiMalloc;

impl MiMalloc {
    /// Apply the compile-time allocator configuration collected by the build
    /// script (all `MIMALLOC_CFG_*` environment variables).
    ///
    /// Requires the `config` feature; without it this is a no-op, so call sites
    /// do not need feature gates. Call before the first allocation for
    /// deterministic behavior — mimalloc reads most options lazily, so calling
    /// this at the top of `main` is sufficient in practice.
    #[inline]
    pub fn init() {
        #[cfg(feature = "config")]
        crate::config::apply_build();
    }

    /// Apply a custom runtime configuration.
    ///
    /// Only available with the `config` feature (the config type itself
    /// requires it).
    #[cfg(feature = "config")]
    #[inline]
    pub fn init_with(config: &MiMallocConfig) {
        config.apply();
    }
}

unsafe impl GlobalAlloc for MiMalloc {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        mi_malloc_aligned(layout.size(), layout.align()) as *mut u8
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        mi_zalloc_aligned(layout.size(), layout.align()) as *mut u8
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        mi_free(ptr as *mut c_void);
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        mi_realloc_aligned(ptr as *mut c_void, new_size, layout.align()) as *mut u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_frees_allocated_memory() {
        unsafe {
            let layout = Layout::from_size_align(8, 8).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc(layout);
            alloc.dealloc(ptr, layout);
        }
    }

    #[test]
    fn it_frees_allocated_big_memory() {
        unsafe {
            let layout = Layout::from_size_align(1 << 20, 32).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc(layout);
            alloc.dealloc(ptr, layout);
        }
    }

    #[test]
    fn it_frees_zero_allocated_memory() {
        unsafe {
            let layout = Layout::from_size_align(8, 8).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc_zeroed(layout);
            alloc.dealloc(ptr, layout);
        }
    }

    #[test]
    fn it_frees_zero_allocated_big_memory() {
        unsafe {
            let layout = Layout::from_size_align(1 << 20, 32).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc_zeroed(layout);
            alloc.dealloc(ptr, layout);
        }
    }

    #[test]
    fn it_frees_reallocated_memory() {
        unsafe {
            let layout = Layout::from_size_align(8, 8).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc(layout);
            let ptr = alloc.realloc(ptr, layout, 16);
            alloc.dealloc(ptr, layout);
        }
    }

    #[test]
    fn it_frees_reallocated_big_memory() {
        unsafe {
            let layout = Layout::from_size_align(1 << 20, 32).unwrap();
            let alloc = MiMalloc;

            let ptr = alloc.alloc(layout);
            let ptr = alloc.realloc(ptr, layout, 2 << 20);
            alloc.dealloc(ptr, layout);
        }
    }
}
