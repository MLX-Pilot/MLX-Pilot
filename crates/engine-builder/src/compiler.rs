//! Closed CUDA compiler. The child reads no paths, code, flags or weights from the client.
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf};

pub const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/q3_down.cu"));
const KIT: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/kit.rs"));
pub const ABI: &str = "mlx-q3-down-sm120-v1";
pub const MAX_CUBIN: usize = 4 * 1024 * 1024;

pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn compiler_key() -> String {
    let mut names = KIT.to_vec();
    names.sort_unstable();
    hash(format!("{ABI}:{names:?}:{SOURCE}").as_bytes())
}

pub fn kit_path() -> Result<PathBuf> {
    ensure!(
        cfg!(windows) && !KIT.is_empty() && !SOURCE.is_empty(),
        "Este build não contém o kit CUDA da RTX 5070."
    );
    let dir = std::env::current_exe()?.with_file_name("engine-kit");
    for (name, _) in KIT {
        ensure!(dir.join(name).is_file(), "Kit incompleto. Falta {name}.");
    }
    Ok(dir)
}

pub fn verify_kit() -> Result<PathBuf> {
    let dir = kit_path()?;
    ensure!(
        dir.canonicalize()?
            == std::env::current_exe()?
                .canonicalize()?
                .with_file_name("engine-kit"),
        "Unexpected kit location"
    );
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("dll"))
        {
            ensure!(
                KIT.iter().any(|(n, _)| entry.file_name() == *n),
                "Unexpected library in engine kit"
            );
        }
    }
    for (name, expected) in KIT {
        let path = dir.join(name);
        ensure!(
            path.canonicalize()? == dir.canonicalize()?.join(name),
            "Unexpected kit file path"
        );
        let mut h = ring::digest::Context::new(&ring::digest::SHA256);
        let mut f = std::fs::File::open(&path)?;
        let mut buf = vec![0; 1024 * 1024];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        let actual = h
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        ensure!(actual == *expected, "Invalid engine kit file: {name}");
    }
    Ok(dir)
}

/// Called only by the signed host's worker entry point.
pub fn compile(threads: u32) -> Result<Vec<u8>> {
    ensure!(matches!(threads, 128 | 256), "Invalid block size");
    let dir = verify_kit()?;
    #[cfg(windows)]
    {
        let cubin = cuda::compile(&dir, threads)?;
        check_cubin(&cubin)?;
        Ok(cubin)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        bail!("CUDA kit unavailable on this platform")
    }
}

pub fn check_cubin(bytes: &[u8]) -> Result<()> {
    ensure!(
        (64..=MAX_CUBIN).contains(&bytes.len()) && bytes.starts_with(b"\x7fELF\x02\x01"),
        "Not a CUDA ELF image"
    );
    let field = |i| bytes.get(i).copied().context("Invalid ELF header");
    // CUDA 13 ELF ABI v8 encodes the real SM in the second byte of e_flags.
    ensure!(
        field(8)? == 8 && field(18)? == 190 && field(19)? == 0 && field(49)? == 120,
        "Unexpected CUDA architecture"
    );
    ensure!(
        bytes
            .windows(b"mlx_q3_down".len())
            .any(|s| s == b"mlx_q3_down"),
        "Missing Q3_K symbol"
    );
    Ok(())
}

#[cfg(windows)]
mod cuda {
    use super::*;
    use std::{
        ffi::{c_char, c_void, CString},
        os::windows::ffi::OsStrExt,
        ptr,
    };
    use windows::{
        core::{PCSTR, PCWSTR},
        Win32::{
            Foundation::{FreeLibrary, HMODULE},
            System::LibraryLoader::{
                GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            },
        },
    };
    type Program = *mut c_void;
    type Create = unsafe extern "C" fn(
        *mut Program,
        *const c_char,
        *const c_char,
        i32,
        *const *const c_char,
        *const *const c_char,
    ) -> i32;
    type Compile = unsafe extern "C" fn(Program, i32, *const *const c_char) -> i32;
    type Size = unsafe extern "C" fn(Program, *mut usize) -> i32;
    type Read = unsafe extern "C" fn(Program, *mut u8) -> i32;
    type Destroy = unsafe extern "C" fn(*mut Program) -> i32;
    struct Library(HMODULE);
    impl Drop for Library {
        fn drop(&mut self) {
            unsafe {
                let _ = FreeLibrary(self.0);
            }
        }
    }
    struct Unit(Program, Destroy);
    impl Drop for Unit {
        fn drop(&mut self) {
            unsafe {
                (self.1)(&mut self.0);
            }
        }
    }

    pub fn compile(dir: &std::path::Path, threads: u32) -> Result<Vec<u8>> {
        let library = |name: &str| -> Result<Library> {
            let path: Vec<u16> = dir
                .join(name)
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect();
            Ok(Library(unsafe {
                LoadLibraryExW(
                    PCWSTR(path.as_ptr()),
                    None,
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                )?
            }))
        };
        let source = CString::new(SOURCE)?;
        let block = CString::new(format!("-DMLX_THREADS={threads}"))?;
        let opts = [
            c"--gpu-architecture=sm_120".as_ptr(),
            c"--std=c++17".as_ptr(),
            block.as_ptr(),
        ];
        // Fixed NVRTC ABI. Keep the verified DLL alive until the program and its output have been released.
        unsafe {
            let _builtins = library("nvrtc-builtins64_130.dll")?;
            let lib = library("nvrtc64_130_0.dll")?;
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let f = GetProcAddress(lib.0, PCSTR(concat!($name, "\0").as_ptr()))
                        .context($name)?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f)
                }};
            }
            let create = sym!("nvrtcCreateProgram", Create);
            let compile = sym!("nvrtcCompileProgram", Compile);
            let destroy = sym!("nvrtcDestroyProgram", Destroy);
            let mut p = ptr::null_mut();
            ensure!(
                create(
                    &mut p,
                    source.as_ptr(),
                    c"q3_down.cu".as_ptr(),
                    0,
                    ptr::null(),
                    ptr::null()
                ) == 0,
                "nvrtcCreateProgram"
            );
            let unit = Unit(p, destroy);
            let fetch = |size: Size, read: Read| -> Result<Vec<u8>> {
                let mut n = 0;
                ensure!(
                    size(unit.0, &mut n) == 0 && (1..=MAX_CUBIN).contains(&n),
                    "Invalid compiler output size"
                );
                let mut data = vec![0; n];
                ensure!(
                    read(unit.0, data.as_mut_ptr()) == 0,
                    "NVRTC output unavailable"
                );
                Ok(data)
            };
            let status = compile(unit.0, opts.len() as i32, opts.as_ptr());
            if status != 0 {
                let log = fetch(
                    sym!("nvrtcGetProgramLogSize", Size),
                    sym!("nvrtcGetProgramLog", Read),
                )?;
                bail!(
                    "NVRTC {status}: {}",
                    String::from_utf8_lossy(&log).trim_end_matches('\0')
                );
            }
            fetch(sym!("nvrtcGetCUBINSize", Size), sym!("nvrtcGetCUBIN", Read))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_target_and_source() {
        assert!(compile(42).is_err());
        assert!(check_cubin(b".version 8.0").is_err());
        assert!(check_cubin(&[0; 80]).is_err());
    }
}
