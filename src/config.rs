//! Runtime/compile-time configuration for mimalloc options.
//!
//! mimalloc exposes its tuning knobs through [`mi_option_set`] style calls on
//! an integer-indexed option enum. The indices differ between mimalloc major
//! versions, so **always use the constants re-exported here** (they mirror the
//! upstream v3.5.0 `mi_option_e` enum) instead of hard-coding numbers.
//!
//! Two configuration paths are supported:
//!
//! * compile-time — set `MIMALLOC_CFG_<OPTION>` environment variables (e.g.
//!   `MIMALLOC_CFG_PAGE_FULL_RETAIN=8`) or one of the curated knobs such as
//!   `MIMALLOC_CFG_PURGE_DELAY`, then call [`MiMalloc::init`].
//! * runtime — build a [`MiMallocConfig`] and pass it to
//!   [`MiMalloc::init_with`] before the first allocation.

use crate::ffi;
use alloc::vec::Vec;

pub use ffi::mi_option_t;

// Re-export every option constant so callers never need to hard-code indices.
#[allow(deprecated)]
pub use ffi::{
    _mi_option_last, mi_option_allow_large_os_pages, mi_option_allow_thp,
    mi_option_arena_eager_commit, mi_option_arena_is_numa_local, mi_option_arena_max_object_size,
    mi_option_arena_purge_mult, mi_option_arena_reserve, mi_option_deprecated_abandoned_page_purge,
    mi_option_deprecated_eager_commit, mi_option_deprecated_eager_commit_delay,
    mi_option_deprecated_max_segment_reclaim, mi_option_deprecated_page_reset,
    mi_option_deprecated_purge_extend_delay, mi_option_deprecated_segment_cache,
    mi_option_deprecated_segment_reset, mi_option_destroy_on_exit, mi_option_disallow_arena_alloc,
    mi_option_disallow_os_alloc, mi_option_generic_collect, mi_option_guarded_max,
    mi_option_guarded_min, mi_option_guarded_precise, mi_option_guarded_sample_rate,
    mi_option_guarded_sample_seed, mi_option_max_errors, mi_option_max_vabits,
    mi_option_max_warnings, mi_option_minimal_purge_size, mi_option_os_tag,
    mi_option_page_commit_on_demand, mi_option_page_cross_thread_max_reclaim,
    mi_option_page_full_retain, mi_option_page_max_candidates, mi_option_page_max_reclaim,
    mi_option_page_reclaim_on_free, mi_option_pagemap_commit, mi_option_purge_decommits,
    mi_option_purge_delay, mi_option_reserve_huge_os_pages, mi_option_reserve_huge_os_pages_at,
    mi_option_reserve_os_memory, mi_option_retry_on_oom, mi_option_show_errors,
    mi_option_show_stats, mi_option_use_numa_nodes, mi_option_verbose,
};

include!(concat!(env!("OUT_DIR"), "/mimalloc_config.rs"));

/// Resolve an option name to its mimalloc option id.
///
/// Accepts both upper-case (`"PAGE_FULL_RETAIN"`) and lower-case
/// (`"page_full_retain"`) spellings; matching is done on the upper-case form,
/// so this also normalizes names coming from build-script environment
/// variables.
pub fn option_from_name(name: &str) -> Option<mi_option_t> {
    let upper = alloc::string::String::from(name).to_ascii_uppercase();
    match upper.as_str() {
        "SHOW_ERRORS" => Some(mi_option_show_errors),
        "SHOW_STATS" => Some(mi_option_show_stats),
        "VERBOSE" => Some(mi_option_verbose),
        "ARENA_EAGER_COMMIT" | "EAGER_REGION_COMMIT" => Some(mi_option_arena_eager_commit),
        "PURGE_DECOMMITS" | "RESET_DECOMMITS" => Some(mi_option_purge_decommits),
        "ALLOW_LARGE_OS_PAGES" | "LARGE_OS_PAGES" => Some(mi_option_allow_large_os_pages),
        "RESERVE_HUGE_OS_PAGES" => Some(mi_option_reserve_huge_os_pages),
        "RESERVE_HUGE_OS_PAGES_AT" => Some(mi_option_reserve_huge_os_pages_at),
        "RESERVE_OS_MEMORY" => Some(mi_option_reserve_os_memory),
        "PURGE_DELAY" | "RESET_DELAY" => Some(mi_option_purge_delay),
        "USE_NUMA_NODES" => Some(mi_option_use_numa_nodes),
        "DISALLOW_OS_ALLOC" | "LIMIT_OS_ALLOC" => Some(mi_option_disallow_os_alloc),
        "OS_TAG" => Some(mi_option_os_tag),
        "MAX_ERRORS" => Some(mi_option_max_errors),
        "MAX_WARNINGS" => Some(mi_option_max_warnings),
        "DESTROY_ON_EXIT" => Some(mi_option_destroy_on_exit),
        "ARENA_RESERVE" => Some(mi_option_arena_reserve),
        "ARENA_PURGE_MULT" => Some(mi_option_arena_purge_mult),
        "DISALLOW_ARENA_ALLOC" => Some(mi_option_disallow_arena_alloc),
        "RETRY_ON_OOM" => Some(mi_option_retry_on_oom),
        "GUARDED_MIN" => Some(mi_option_guarded_min),
        "GUARDED_MAX" => Some(mi_option_guarded_max),
        "GUARDED_PRECISE" => Some(mi_option_guarded_precise),
        "GUARDED_SAMPLE_RATE" => Some(mi_option_guarded_sample_rate),
        "GUARDED_SAMPLE_SEED" => Some(mi_option_guarded_sample_seed),
        "GENERIC_COLLECT" => Some(mi_option_generic_collect),
        "PAGE_RECLAIM_ON_FREE" => Some(mi_option_page_reclaim_on_free),
        "PAGE_FULL_RETAIN" => Some(mi_option_page_full_retain),
        "PAGE_MAX_CANDIDATES" => Some(mi_option_page_max_candidates),
        "MAX_VABITS" => Some(mi_option_max_vabits),
        "PAGEMAP_COMMIT" => Some(mi_option_pagemap_commit),
        "PAGE_COMMIT_ON_DEMAND" => Some(mi_option_page_commit_on_demand),
        "PAGE_MAX_RECLAIM" => Some(mi_option_page_max_reclaim),
        "PAGE_CROSS_THREAD_MAX_RECLAIM" => Some(mi_option_page_cross_thread_max_reclaim),
        "ALLOW_THP" => Some(mi_option_allow_thp),
        "MINIMAL_PURGE_SIZE" => Some(ffi::mi_option_minimal_purge_size),
        "ARENA_MAX_OBJECT_SIZE" => Some(ffi::mi_option_arena_max_object_size),
        "ARENA_IS_NUMA_LOCAL" => Some(ffi::mi_option_arena_is_numa_local),
        // deprecated (no-op) options are still accepted so old build scripts
        // keep working; they simply do nothing upstream.
        "EAGER_COMMIT" => Some(mi_option_deprecated_eager_commit),
        "EAGER_COMMIT_DELAY" => Some(mi_option_deprecated_eager_commit_delay),
        "PURGE_EXTEND_DELAY" => Some(mi_option_deprecated_purge_extend_delay),
        _ => None,
    }
}

/// Configuration for mimalloc runtime options.
///
/// Apply it before the first allocation (e.g. via [`crate::MiMalloc::init_with`])
/// for deterministic behavior.
///
/// # Example
///
/// ```
/// use better_mimalloc_rs::{MiMallocConfig, config};
///
/// let mut config = MiMallocConfig::default();
/// config.purge_delay = Some(0); // purge immediately
/// config.set(config::mi_option_page_full_retain, 4);
/// // MiMalloc::init_with(&config);
/// ```
#[derive(Clone, Debug, Default)]
pub struct MiMallocConfig {
    /// Eager commit arenas? (`0`, `1`, or `2` = only on overcommit systems.)
    pub arena_eager_commit: Option<i64>,
    /// Should a memory purge decommit instead of reset?
    pub purge_decommits: Option<bool>,
    /// Memory purging delayed by N milliseconds (`0` = immediate, `-1` = never).
    pub purge_delay: Option<i64>,
    /// Multiplier applied to `purge_delay` for arenas.
    pub arena_purge_mult: Option<i64>,
    /// Collect heaps every N generic allocation calls.
    pub generic_collect: Option<i64>,
    /// Allow transparent huge pages for the process.
    pub allow_thp: Option<bool>,
    /// Additional raw `(option, value)` pairs applied after the curated fields.
    pub extra: Vec<(mi_option_t, i64)>,
}

impl MiMallocConfig {
    /// Set an additional raw option (applied last by [`Self::apply`]).
    pub fn set(&mut self, option: mi_option_t, value: i64) -> &mut Self {
        self.extra.push((option, value));
        self
    }

    /// Build a config populated from compile-time environment variables.
    ///
    /// Reads the curated `MIMALLOC_CFG_*` knobs plus every other
    /// `MIMALLOC_CFG_<OPTION>` variable collected by the build script.
    pub fn from_build() -> Self {
        let mut config = Self {
            arena_eager_commit: BUILD_ARENA_EAGER_COMMIT,
            purge_decommits: BUILD_PURGE_DECOMMITS,
            purge_delay: BUILD_PURGE_DELAY,
            arena_purge_mult: BUILD_ARENA_PURGE_MULT,
            generic_collect: BUILD_GENERIC_COLLECT,
            allow_thp: BUILD_ALLOW_THP,
            extra: Vec::new(),
        };
        for (name, value) in BUILD_EXTRA_OPTIONS {
            if let Some(option) = option_from_name(name) {
                config.extra.push((option, *value));
            }
        }
        config
    }

    /// Apply the configuration to mimalloc options.
    ///
    /// Note: option functions are not thread safe; call before spawning threads.
    pub fn apply(&self) {
        unsafe {
            if let Some(value) = self.arena_eager_commit {
                ffi::mi_option_set(ffi::mi_option_arena_eager_commit, value as _);
            }
            if let Some(value) = self.purge_decommits {
                ffi::mi_option_set_enabled(ffi::mi_option_purge_decommits, value);
            }
            if let Some(value) = self.purge_delay {
                ffi::mi_option_set(ffi::mi_option_purge_delay, value as _);
            }
            if let Some(value) = self.arena_purge_mult {
                ffi::mi_option_set(ffi::mi_option_arena_purge_mult, value as _);
            }
            if let Some(value) = self.generic_collect {
                ffi::mi_option_set(ffi::mi_option_generic_collect, value as _);
            }
            if let Some(value) = self.allow_thp {
                ffi::mi_option_set_enabled(ffi::mi_option_allow_thp, value);
            }
            for &(option, value) in &self.extra {
                ffi::mi_option_set(option, value as _);
            }
        }
    }
}

/// Apply the compile-time configuration defaults.
#[inline]
pub fn apply_build() {
    MiMallocConfig::from_build().apply();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read an option value, run `f`, then restore the original value.
    fn with_option(option: mi_option_t, f: impl FnOnce()) {
        let original = unsafe { ffi::mi_option_get(option) };
        f();
        unsafe { ffi::mi_option_set(option, original) };
    }

    #[test]
    fn apply_reaches_mimalloc_options() {
        // Boolean-style option through a curated field.
        let mut config = MiMallocConfig {
            purge_delay: Some(7),
            allow_thp: Some(false),
            ..MiMallocConfig::default()
        };
        // Raw option through the escape hatch.
        config.set(mi_option_page_full_retain, 9);
        // Name-based option (as the build script would emit it).
        config
            .extra
            .push((option_from_name("generic_collect").unwrap(), 1234));

        with_option(mi_option_purge_delay, || {
            with_option(ffi::mi_option_allow_thp, || {
                with_option(mi_option_page_full_retain, || {
                    with_option(mi_option_generic_collect, || {
                        config.apply();
                        assert_eq!(unsafe { ffi::mi_option_get(mi_option_purge_delay) }, 7);
                        assert_eq!(
                            unsafe { ffi::mi_option_get(ffi::mi_option_allow_thp) },
                            0,
                            "allow_thp = false must map to option value 0"
                        );
                        assert_eq!(unsafe { ffi::mi_option_get(mi_option_page_full_retain) }, 9);
                        assert_eq!(
                            unsafe { ffi::mi_option_get(mi_option_generic_collect) },
                            1234
                        );
                    });
                });
            });
        });
    }

    #[test]
    fn option_names_resolve_case_insensitively() {
        // The build script lower-cases environment variable names; both forms
        // must resolve to the same option.
        for name in ["PAGE_FULL_RETAIN", "page_full_retain", "Page_Full_Retain"] {
            assert_eq!(option_from_name(name), Some(mi_option_page_full_retain));
        }
        assert_eq!(
            option_from_name("minimal_purge_size"),
            Some(mi_option_minimal_purge_size)
        );
        assert_eq!(
            option_from_name("arena_max_object_size"),
            Some(ffi::mi_option_arena_max_object_size)
        );
        assert_eq!(
            option_from_name("arena_is_numa_local"),
            Some(ffi::mi_option_arena_is_numa_local)
        );
        // Unknown names are rejected instead of silently misconfigured.
        assert_eq!(option_from_name("NOT_A_REAL_OPTION"), None);
        assert_eq!(option_from_name(""), None);
    }

    #[test]
    fn from_build_is_safe_to_call() {
        // Mirrors what `MiMalloc::init()` does; must not panic regardless of
        // which MIMALLOC_CFG_* variables were set at build time.
        MiMallocConfig::from_build().apply();
    }
}
