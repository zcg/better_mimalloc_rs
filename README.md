# better_mimalloc_rs

A drop-in global allocator wrapper around the [mimalloc](https://github.com/microsoft/mimalloc) allocator, pinned to **v3.5.0**.

This crate exposes tuning knobs for RSS behavior and wraps the full mimalloc v3 API surface:
first-class heaps, thread-local theaps, arenas, sub-processes, JSON statistics and guarded
allocations.

## Why "better"

- **More tunable**: upstream Rust bindings expose very few knobs. This crate exposes compile-time
  and runtime options so you can tune purging/commit behavior — or any other mimalloc option —
  and make RSS fall back faster.
- **Tracks upstream releases**: the C sources are pinned to the official
  [mimalloc v3.5.0](https://github.com/microsoft/mimalloc/releases/tag/v3.5.0) tag.
- **Full v3 API**: safe wrappers for heaps ([`Heap`]), thread-local heaps ([`Theap`]),
  sub-process isolation (`Subproc`), arenas, JSON statistics and more.

## Usage

```rust
use better_mimalloc_rs::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;
```

## Features

| Feature | Description |
| :- | :- |
| `extended` | Full v3.5.0 API: `Heap`, `Theap`, `Subproc`, arenas, stats, options |
| `config` | `MiMallocConfig` + compile-time `MIMALLOC_CFG_*` env knobs (implies `extended`) |
| `arena` | Deprecated alias of `extended` (the arena API is always included there) |
| `nightly_allocator_api` | Implements `core::alloc::Allocator` for `MiMalloc` (nightly only) |
| `secure` | Guard pages, randomized allocation, encrypted free lists (~10% slower) |
| `override` | Override malloc/free on Unix/macOS |
| `debug` / `debug_in_debug` | Full mimalloc debug invariant checks |
| `local_dynamic_tls` | For dlopen'd plugin scenarios |
| `no_thp` | Disable transparent huge pages (Linux/Android) |
| `win_direct_tls` | Use direct TLS slots on Windows |

## First-class heaps (v3)

Since mimalloc v3, heaps are no longer thread-local: a heap can allocate from any thread and its
blocks can be freed from any thread. This makes them ideal for arena-style ownership:

```rust
use better_mimalloc_rs::Heap;

let heap = Heap::new();
let buf = heap.alloc(128).expect("out of memory");
assert_eq!(buf.len(), 128);
drop(buf);          // freed through mi_free (thread safe)
heap.delete();      // migrates remaining blocks back to the main heap
```

Use `unsafe { heap.destroy() }` instead to free *all* remaining blocks in one go — a very
efficient way to release per-request/per-scoped memory.

## Thread-local heaps (theap)

For runtimes with their own thread-local context, a `Theap` skips the thread-id lookup and can be
slightly faster than plain `malloc`. Theaps are `!Send`: they may only allocate on their owning
thread.

```rust
use better_mimalloc_rs::Theap;

let theap = Theap::current();
unsafe {
    let p = theap.alloc(64).expect("out of memory");
    theap.dealloc(p.as_ptr());
}
```

## Sub-processes

Embed isolated interpreters/VMs whose arenas stay fully separated:

```rust
use better_mimalloc_rs::Subproc;

let subproc = Subproc::new();
// spawn threads that call `subproc.add_current_thread()` before allocating,
// allocate/delete heaps inside them, then:
unsafe { subproc.destroy() };
```

## RSS tuning (config feature)

Enable the `config` feature to expose runtime/compile-time tuning:

```ini
[dependencies]
better_mimalloc_rs = { version = "*", features = ["config"] }
```

Apply compile-time defaults:

```rust
use better_mimalloc_rs::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    MiMalloc::init();
    // ...
}
```

Apply runtime overrides:

```rust
use better_mimalloc_rs::{MiMalloc, MiMallocConfig};

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let cfg = MiMallocConfig {
        purge_delay: Some(0),
        purge_decommits: Some(true),
        ..MiMallocConfig::default()
    };
    MiMalloc::init_with(&cfg);
}
```

Any raw option can also be set through `MiMallocConfig::set(option, value)`; all v3.5.0 option
constants are re-exported from this crate's `config` module (e.g.
`config::mi_option_page_full_retain`). Option indices differ between mimalloc major versions, so
always use these constants instead of hard-coding numbers.

Call `MiMalloc::init()`/`init_with()` before any allocations for deterministic behavior.

Compile-time environment variables (optional):

```
MIMALLOC_CFG_ARENA_EAGER_COMMIT=NUM     # 0, 1 or 2 (=2)
MIMALLOC_CFG_PURGE_DECOMMITS=0|1
MIMALLOC_CFG_PURGE_DELAY=NUM            # milliseconds, -1 disables purging
MIMALLOC_CFG_ARENA_PURGE_MULT=NUM
MIMALLOC_CFG_GENERIC_COLLECT=NUM
MIMALLOC_CFG_ALLOW_THP=0|1
# plus any other option by name:
MIMALLOC_CFG_PAGE_FULL_RETAIN=8
MIMALLOC_CFG_MINIMAL_PURGE_SIZE=2048
MIMALLOC_CFG_ARENA_MAX_OBJECT_SIZE=...
MIMALLOC_CFG_DESTROY_ON_EXIT=1
...
```

Every `MIMALLOC_CFG_<OPTION>` variable is forwarded as `(option, value)` pair; `<OPTION>` is
matched case-insensitively against the names understood by
`better_mimalloc_rs::config::option_from_name`.

Note for upgraders: `EAGER_COMMIT`, `EAGER_COMMIT_DELAY` and `PURGE_EXTEND_DELAY` knobs were
removed because those options became no-ops in mimalloc v3.

## Statistics

With the `extended` feature:

```rust
use better_mimalloc_rs::{StatsJson, ProcessInfo};

let stats = StatsJson::capture().expect("stats should render");   // JSON string, freed via mi_free
println!("{}", stats);
let info = ProcessInfo::get();       // elapsed/user/system time, RSS, commit, page faults
```

## Using your own mimalloc source

This repo expects the C sources under `libmimalloc-sys/c_src/mimalloc`.
Initialize the submodule after cloning:

```bash
git submodule update --init --recursive
```

If you keep the sources elsewhere, set `MIMALLOC_SRC` to the root of that checkout:

```bash
export MIMALLOC_SRC=/path/to/microsoft/mimalloc
```

## Requirements

A __C/C++__ compiler is required for building [mimalloc](https://github.com/microsoft/mimalloc)
with cargo. On MSVC the library is compiled as C++17 automatically (mimalloc v3 expects the C++
atomics path there).

## Usage with secure mode

Using secure mode adds guard pages, randomized allocation, encrypted free lists, etc.
The performance penalty is usually around 10% according to mimalloc's own benchmarks.

To enable secure mode, put in `Cargo.toml`:

```ini
[dependencies]
better_mimalloc_rs = { version = "*", features = ["secure"] }
```
