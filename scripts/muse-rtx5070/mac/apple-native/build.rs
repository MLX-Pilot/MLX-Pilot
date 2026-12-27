use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=MLX_ROOT");
    println!("cargo:rerun-if-changed=muse.cpp");
    println!("cargo:rerun-if-changed=muse.h");
    assert_eq!(env::var("TARGET").unwrap(), "aarch64-apple-darwin");
    let root =
        PathBuf::from(env::var_os("MLX_ROOT").expect("set MLX_ROOT to an MLX C++ installation"))
            .canonicalize()
            .expect("MLX_ROOT not found");
    let lib = root.join("lib");
    assert!(lib.join("libmlx.dylib").is_file());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let object = out.join("muse.o");
    let mut cmd = Command::new("xcrun");
    cmd.args([
        "clang++",
        "-std=c++20",
        "-O3",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-isystem",
    ])
    .arg(root.join("include"));
    if env::var_os("CARGO_FEATURE_FIXTURE").is_some() {
        cmd.arg("-DMUSE_FIXTURE");
    }
    if env::var_os("CARGO_FEATURE_NORMALIZED").is_some() {
        cmd.arg("-DMUSE_NORMALIZED");
    }
    let source = if env::var_os("CARGO_FEATURE_DFLASH").is_some() {
        for file in ["flash.h", "flash.cpp", "flash_kv_test.inc"] {
            println!("cargo:rerun-if-changed={file}");
        }
        "flash.cpp"
    } else {
        "muse.cpp"
    };
    let built = cmd
        .args(["-c", source, "-o"])
        .arg(&object)
        .status()
        .unwrap();
    assert!(built.success());
    let archived = Command::new("xcrun")
        .args(["ar", "rcs"])
        .arg(out.join("libmuse.a"))
        .arg(object)
        .status()
        .unwrap();
    assert!(archived.success());
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=static=muse");
    println!("cargo:rustc-link-lib=dylib=mlx");
    println!("cargo:rustc-link-lib=dylib=c++");
    println!("cargo:rustc-link-arg=-Wl,-rpath,@loader_path/lib");
}
