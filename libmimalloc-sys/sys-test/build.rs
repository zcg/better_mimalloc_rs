use std::env;

fn main() {
    let cargo_manifest_dir = env!("CARGO_MANIFEST_DIR");
    let secure = if env::var("CARGO_FEATURE_SECURE").is_ok() {
        Some("secure")
    } else {
        None
    };
    let extended = if env::var("CARGO_FEATURE_EXTENDED").is_ok() {
        Some("extended")
    } else {
        None
    };

    let mut cfg = ctest2::TestGenerator::new();
    cfg.header("mimalloc.h")
        .include(format!("{cargo_manifest_dir}/../c_src/mimalloc/include"))
        .cfg("feature", secure)
        .cfg("feature", extended)
        .fn_cname(|rust, link_name| link_name.unwrap_or(rust).to_string())
        // ignore whether or not the option enum is signed.
        .skip_signededness(|c| c.ends_with("_t") || c.ends_with("_e"))
        // Compatibility aliases that exist only on the Rust side (upstream
        // v3 only has the `mi_option_deprecated_*` names for these).
        .skip_const(|name| {
            matches!(
                name,
                "mi_option_eager_commit"
                    | "mi_option_eager_commit_delay"
                    | "mi_option_purge_extend_delay"
            )
        })
        .type_name(|ty, _is_struct, _is_union| {
            match ty {
                // Special cases. We do this to avoid having to also export
                // `mi_blah_s` typedefs from Rust.
                "mi_heap_area_t" => "struct mi_heap_area_s".into(),
                "mi_heap_t" => "struct mi_heap_s".into(),
                "mi_theap_t" => "struct mi_theap_s".into(),
                // The Rust binding names the commit callback without the `_t`
                // suffix; map it onto the C typedef (must precede the generic
                // `_fun` rule below).
                "mi_commit_fun" => "mi_commit_fun_t*".into(),
                // Our wide-char alias maps onto the platform `wchar_t`
                // (16-bit on Windows, 32-bit elsewhere — same as `u16`/`u32`).
                "c_wchar_t" => "wchar_t".into(),

                // mimalloc defines its callbacks with the pointer at the
                // location of use, e.g. `typedef ret mi_some_fun(a0 x, a1 y);`
                // and then uses `mi_some_fun *arg` as argument types, which
                // appears to upset ctest, which would prefer function pointers
                // be declared as pointers, so we clean things up for it.
                t if t.ends_with("_fun") => format!("{}*", t),

                t => t.to_string(),
            }
        });

    // The JSON statistics entry points live in `mimalloc-stats.h` in v3.
    cfg.header("mimalloc-stats.h")
        .include(format!("{cargo_manifest_dir}/../c_src/mimalloc/include"));

    cfg.generate("../src/lib.rs", "all.rs");
}
