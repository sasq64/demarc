//! Refuses to build the MCP debug server into anything that is shipped.

use std::env;
use std::path::Path;

const DEV_PROFILES: [&str; 3] = ["debug", "release-fast", "profiling"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_MCP").is_none() {
        return;
    }
    // `PROFILE` only says what a custom profile inherits from; the directory has
    // its name.
    let out_dir = env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    let is_dev = Path::new(&out_dir)
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .any(|c| DEV_PROFILES.contains(&c));
    if !is_dev {
        println!(
            "cargo::error=the `mcp` feature only builds in a dev profile ({})",
            DEV_PROFILES.join(", ")
        );
    }
}
