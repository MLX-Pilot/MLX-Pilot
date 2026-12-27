use sha2::{Digest, Sha256};
use std::{env, fs, io, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=MLX_ENGINE_KIT");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut files = String::new();
    if let Some(kit) = env::var_os("MLX_ENGINE_KIT") {
        let dir = PathBuf::from(kit)
            .canonicalize()
            .expect("engine kit directory");
        println!("cargo:rerun-if-changed={}", dir.display());
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if name == "strata.exe" || name.ends_with(".dll") {
                let mut sha = Sha256::new();
                if name == "strata.exe" {
                    // Reject an old kit before pinning its digest, without executing the binary.
                    let exe = fs::read(entry.path()).unwrap();
                    let marker = b"[mlx-engine] kit=0.2.37/0.1.89\n";
                    assert!(
                        exe.windows(marker.len()).any(|w| w == marker),
                        "Rebuild MLX_ENGINE_KIT for Strata v0.2.37 (CUDA 13, engine 0.1.89)"
                    );
                    sha.update(exe);
                } else {
                    io::copy(&mut fs::File::open(entry.path()).unwrap(), &mut sha).unwrap();
                }
                files.push_str(&format!("({name:?},\"{:x}\"),", sha.finalize()));
            }
        }
        for required in [
            "strata.exe",
            "nvrtc64_130_0.dll",
            "nvrtc-builtins64_130.dll",
        ] {
            assert!(
                files.contains(&format!("({required:?},")),
                "kit is missing {required}"
            );
        }
    }
    let source = PathBuf::from("native/q3_down.cu");
    println!("cargo:rerun-if-changed={}", source.display());
    if let Ok(kernel) = fs::read(&source) {
        fs::write(out.join("q3_down.cu"), kernel).unwrap();
    } else {
        assert!(files.is_empty(), "missing Q3_K CUDA source");
        fs::write(out.join("q3_down.cu"), "").unwrap();
    }
    fs::write(out.join("kit.rs"), format!("&[{files}]")).unwrap();
}
