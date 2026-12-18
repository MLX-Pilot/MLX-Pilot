//! Automatic acquisition of a `llama-server` binary that matches the host hardware.
//!
//! The desktop app ships a CPU baseline next to the executable so inference works
//! offline out of the box. When an accelerated backend is available (e.g. a GPU with
//! the Vulkan loader installed) the matching prebuilt is downloaded once into a local
//! cache and reused on every subsequent run.

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mlx_ollama_core::ProviderError;
use sha2::{Digest, Sha256};
use tracing::{info, warn};

/// Digests and sizes from https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/b9601
const DEFAULT_RELEASE: &str = "b9601";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineVariant {
    Cpu,
    Vulkan,
    Cuda,
}

impl EngineVariant {
    pub fn slug(self) -> &'static str {
        match self {
            EngineVariant::Cpu => "cpu",
            EngineVariant::Vulkan => "vulkan",
            EngineVariant::Cuda => "cuda",
        }
    }
}

fn release_tag() -> String {
    std::env::var("APP_LLAMACPP_RELEASE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_RELEASE.to_string())
}

fn server_file_name() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// Pick the best engine variant for this machine.
///
/// `APP_LLAMACPP_VARIANT=cpu|vulkan|cuda|auto` forces a specific choice; otherwise we
/// auto-detect: a usable GPU (Vulkan loader present) selects the Vulkan build, and we
/// fall back to the universally-compatible CPU build.
pub fn detect_variant() -> EngineVariant {
    if let Ok(forced) = std::env::var("APP_LLAMACPP_VARIANT") {
        match forced.trim().to_ascii_lowercase().as_str() {
            "cpu" => return EngineVariant::Cpu,
            "vulkan" | "gpu" => return EngineVariant::Vulkan,
            "cuda" => return EngineVariant::Cuda,
            "" | "auto" => {}
            other => {
                warn!("APP_LLAMACPP_VARIANT desconhecido '{other}', usando deteccao automatica")
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if windows_has_vulkan_gpu() {
            return EngineVariant::Vulkan;
        }
        EngineVariant::Cpu
    }

    // MLX/Metal on Apple Silicon is handled by the dedicated provider and the daemon's
    // `auto` routing; for the cross-platform llama.cpp engine we default to CPU elsewhere.
    #[cfg(not(target_os = "windows"))]
    {
        EngineVariant::Cpu
    }
}

#[cfg(target_os = "windows")]
fn windows_has_vulkan_gpu() -> bool {
    // The Vulkan loader (`vulkan-1.dll`) is installed by GPU drivers, so its presence is a
    // reliable, dependency-free signal that an accelerated backend is usable on this host.
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    Path::new(&system_root)
        .join("System32")
        .join("vulkan-1.dll")
        .exists()
}

/// Per-user cache directory where provisioned engines are stored.
pub fn engine_cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("MLX Pilot").join("engine");
            }
        }
    }

    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("mlx-pilot")
                .join("engine");
        }
    }

    std::env::temp_dir().join("mlx-pilot").join("engine")
}

fn artifact(variant: EngineVariant) -> (&'static str, usize, &'static str) {
    match variant {
        EngineVariant::Cpu => (
            "cpu",
            16_721_960,
            "33b1888cdc8e0469561a58019174bad8a2705d2717270f35e99757b342c25596",
        ),
        EngineVariant::Vulkan => (
            "vulkan",
            38_415_754,
            "8ac86643963709946ccb9faf809b620e6c3aa5ec68c3b2059153f0d0244b57b3",
        ),
        EngineVariant::Cuda => (
            "cuda-12.4",
            260_955_478,
            "5b3322714efb6378e2e1294e9b9facc0d2a0aa605b2bd0703d84a1db348ece74",
        ),
    }
}

fn integrity(details: impl Into<String>) -> ProviderError {
    ProviderError::InvalidRequest {
        details: details.into(),
    }
}

fn cache_io(source: std::io::Error) -> ProviderError {
    ProviderError::Io {
        context: "llama.cpp engine cache".into(),
        source,
    }
}

// Detect changes to the launcher and all DLLs, including additional files.
fn inventory(dir: &Path, digest: &str) -> Result<Vec<u8>, ProviderError> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(cache_io)? {
        let entry = entry.map_err(cache_io)?;
        if !entry.file_type().map_err(cache_io)?.is_file() {
            return Err(integrity("Unexpected llama.cpp cache entry"));
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| integrity("Invalid filename"))?;
        if name != "verified.json" {
            let mut hasher = Sha256::new();
            std::io::copy(
                &mut fs::File::open(entry.path()).map_err(cache_io)?,
                &mut hasher,
            )
            .map_err(cache_io)?;
            files.insert(name, format!("{:x}", hasher.finalize()));
        }
    }
    serde_json::to_vec(&(digest, files)).map_err(|_| integrity("Invalid llama.cpp inventory"))
}

pub fn verified_binary(cache: &Path, variant: EngineVariant) -> Option<PathBuf> {
    let dir = cache.join(variant.slug()).join(DEFAULT_RELEASE);
    let binary = dir.join(server_file_name());
    (binary.is_file()
        && fs::read(dir.join("verified.json")).ok()?
            == inventory(&dir, artifact(variant).2).ok()?)
    .then_some(binary)
}

fn stage_package(
    bytes: &[u8],
    dest: &Path,
    size: usize,
    digest: &str,
) -> Result<tempfile::TempDir, ProviderError> {
    if bytes.len() != size || format!("{:x}", Sha256::digest(bytes)) != digest {
        return Err(integrity("llama.cpp ZIP size or SHA-256 mismatch"));
    }
    fs::create_dir_all(dest).map_err(cache_io)?;
    let stage = tempfile::tempdir_in(dest).map_err(cache_io)?;
    extract_engine_zip(bytes, stage.path())?;
    fs::write(
        stage.path().join("verified.json"),
        inventory(stage.path(), digest)?,
    )
    .map_err(cache_io)?;
    Ok(stage)
}

pub async fn provision_variant(variant: EngineVariant) -> Result<PathBuf, ProviderError> {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Err(ProviderError::Unavailable {
            details: "llama.cpp prebuilt packages require Windows x64".into(),
        });
    }
    if release_tag() != DEFAULT_RELEASE {
        return Err(integrity(
            "Unverified APP_LLAMACPP_RELEASE. Set APP_LLAMACPP_SERVER_BINARY for a custom build.",
        ));
    }
    let dest = engine_cache_dir().join(variant.slug());
    // The discovery pass has already tried any verified package.
    if dest.join(DEFAULT_RELEASE).exists() {
        return Err(integrity(
            "Existing llama.cpp package is invalid or failed to start",
        ));
    }
    let (suffix, size, digest) = artifact(variant);
    let url = format!("https://github.com/ggml-org/llama.cpp/releases/download/{DEFAULT_RELEASE}/llama-{DEFAULT_RELEASE}-bin-win-{suffix}-x64.zip");
    info!(
        "provisioning llama.cpp engine variant '{}' from {}",
        variant.slug(),
        url
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|source| ProviderError::Unavailable {
            details: format!("falha criando cliente HTTP para download do engine: {source}"),
        })?;

    let mut response =
        client
            .get(&url)
            .send()
            .await
            .map_err(|source| ProviderError::Unavailable {
                details: format!("falha baixando engine de {url}: {source}"),
            })?;

    if !response.status().is_success() {
        return Err(ProviderError::Unavailable {
            details: format!(
                "download do engine retornou HTTP {} ({url})",
                response.status()
            ),
        });
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|source| ProviderError::Unavailable {
            details: format!("falha lendo corpo do download do engine: {source}"),
        })?
    {
        if chunk.len() > size - bytes.len() {
            return Err(integrity("llama.cpp ZIP exceeds the pinned size"));
        }
        bytes.extend_from_slice(&chunk);
    }
    let final_dir = dest.join(DEFAULT_RELEASE);
    let stage = tokio::task::spawn_blocking(move || stage_package(&bytes, &dest, size, digest))
        .await
        .map_err(|source| ProviderError::Unavailable {
            details: format!("falha aguardando extracao do engine: {source}"),
        })??;
    // Cancellation during extraction drops the staging directory without activating it.
    fs::rename(stage.path(), &final_dir).map_err(cache_io)?;
    Ok(final_dir.join(server_file_name()))
}

/// Extract the server launcher plus every shared library from a llama.cpp release zip.
fn extract_engine_zip(bytes: &[u8], dest: &Path) -> Result<(), ProviderError> {
    std::fs::create_dir_all(dest).map_err(|source| ProviderError::Io {
        context: format!("criando diretorio do engine {}", dest.display()),
        source,
    })?;

    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|source| ProviderError::Unavailable {
            details: format!("arquivo zip do engine invalido: {source}"),
        })?;

    let server_name = server_file_name();
    let mut libraries = 0usize;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|source| ProviderError::Unavailable {
                details: format!("falha lendo entrada {index} do zip: {source}"),
            })?;

        if !entry.is_file() {
            continue;
        }

        let path = entry
            .enclosed_name()
            .ok_or_else(|| ProviderError::Unavailable {
                details: format!("caminho inseguro na entrada {index} do zip do engine"),
            })?;
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        // Keep every shared library plus the server launcher; the other CLI exes are unused.
        let lower = file_name.to_ascii_lowercase();
        let keep = lower.ends_with(".dll") || lower.ends_with(".so") || file_name == server_name;
        if !keep {
            continue;
        }

        let out_path = dest.join(file_name);
        let mut out_file =
            std::fs::File::create_new(&out_path).map_err(|source| ProviderError::Io {
                context: format!("criando {}", out_path.display()),
                source,
            })?;
        std::io::copy(&mut entry, &mut out_file).map_err(|source| ProviderError::Io {
            context: format!("escrevendo {}", out_path.display()),
            source,
        })?;
        if file_name != server_name {
            libraries += 1;
        }
    }

    if libraries == 0 || !dest.join(server_name).is_file() {
        return Err(ProviderError::Unavailable {
            details: "zip do engine nao continha binarios utilizaveis".to_string(),
        });
    }

    Ok(())
}

#[test]
fn engine_zip_rejects_tampering_and_activates_only_the_server_and_libraries() {
    use std::io::Write;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for name in [server_file_name(), "ggml.dll", "llama-cli.exe"] {
        writer.start_file(format!("bin/{name}"), options).unwrap();
        writer.write_all(b"test").unwrap();
    }
    let data = writer.finish().unwrap().into_inner();
    let parent = tempfile::tempdir().unwrap();
    let dest = parent.path().join("cpu");
    let sha = format!("{:x}", Sha256::digest(&data));
    let mut bad = data.clone();
    bad[0] ^= 1;
    assert!(stage_package(&bad, &dest, data.len(), &sha).is_err());
    assert!(!dest.exists());
    let stage = stage_package(&data, &dest, data.len(), &sha).unwrap();
    let active = dest.join(DEFAULT_RELEASE);
    assert!(!active.exists());
    fs::rename(stage.path(), &active).unwrap();
    let dir = active.as_path();
    assert!(dir.join(server_file_name()).is_file());
    assert!(dir.join("ggml.dll").is_file());
    assert!(!dir.join("llama-cli.exe").exists());
    let expected = inventory(dir, &sha).unwrap();
    assert_eq!(fs::read(dir.join("verified.json")).unwrap(), expected);
    fs::write(dir.join("ggml.dll"), b"changed").unwrap();
    assert_ne!(inventory(dir, &sha).unwrap(), expected);
    assert!(verified_binary(parent.path(), EngineVariant::Cpu).is_none());
}
