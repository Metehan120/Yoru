use std::{env, os::unix::fs::symlink, path::PathBuf, process::Command};

/// Where distributions put `libmpv.so.2`.
const DIRS: [&str; 6] = [
    "/usr/lib",
    "/usr/lib64",
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/usr/local/lib",
    "/usr/local/lib64",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");

    // `libmpv2-sys` links `-lmpv`, which needs a `libmpv.so`. A dev package has it, and some systems
    // only have the runtime `libmpv.so.2`, which gets a link of the right name in the build folder.
    if let Ok(dir) = env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
        return;
    }
    if Command::new("pkg-config")
        .args(["--exists", "mpv"])
        .status()
        .is_ok_and(|status| status.success())
    {
        return;
    }
    let runtime = DIRS
        .iter()
        .map(|dir| PathBuf::from(dir).join("libmpv.so.2"))
        .find(|path| path.exists())
        .expect(
            "libmpv was not found: install it, or set MPV_LIB_DIR to the folder holding libmpv.so",
        );

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let link = out.join("libmpv.so");
    if !link.exists() {
        symlink(&runtime, &link).expect("could not link libmpv");
    }
    println!("cargo:rustc-link-search=native={}", out.display());
}
