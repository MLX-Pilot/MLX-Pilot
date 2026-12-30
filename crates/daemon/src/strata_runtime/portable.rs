//! Keep Control's path-based directory. Only a verified manual launch can seed a move.
use super::{kquant, profile_from_dir, release, strata_drafting, unavailable, Drafting, RELEASE};
use mlx_engine_builder::{compiler::hash, inventory};
use mlx_ollama_core::ProviderError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

const RECORD: &str = ".mlx-pilot-profile-v1.json";

pub(super) fn bound(dir: &Path) -> bool {
    !matches!(dir.join(RECORD).symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

pub(crate) fn text_profile_dir(root: &Path, model: &Path, context: u32, mode: Drafting) -> PathBuf {
    let id = hash(model.as_os_str().as_encoded_bytes());
    let mut name = format!("{id}-{context}");
    if mode != Drafting::Auto {
        name.push('-');
        name.push_str(mode.name());
    }
    root.join("profiles").join(name)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    schema: u8,
    scope: String,
    weights: String,
    profile: String,
    local_stamp: String,
}

fn digest(value: Value) -> String {
    hash(value.to_string().as_bytes())
}

pub(super) async fn hardware() -> Option<String> {
    let hw = inventory::hardware().await.ok()?;
    let h = &hw.profile;
    let [gpu] = h.gpus.as_slice() else {
        return None;
    };
    if h.is_cpu_only
        || h.gpu_count != 1
        || h.ram_gb <= 0.0
        || gpu.vram_gb <= 0.0
        || h.cpu_cores == 0
        || h.cpu_name.trim().is_empty()
        || gpu.name.trim().is_empty()
    {
        return None;
    }
    match gpu.backend.as_str() {
        "cuda" => hw.device_key,
        "metal" if cfg!(all(target_os = "macos", target_arch = "aarch64")) => {
            mlx_hardware_fit::apple_silicon_spec(&h.cpu_name, Some(h.ram_gb))?;
            let build = strata_drafting::driver_version(h).await?;
            Some(digest(json!([
                h.platform,
                hw.arch,
                build,
                h.cpu_name,
                h.cpu_cores,
                h.ram_gb,
                gpu
            ])))
        }
        _ => None,
    }
}

// Never replay executable, environment, generated arguments or paths from a different install.
fn preferences(bytes: &[u8], metal: bool) -> Option<Value> {
    let cfg: Value = serde_json::from_slice(bytes).ok()?;
    let mut clean = match (
        cfg["drafting"].as_str(),
        cfg["mtp"].as_bool(),
        cfg["qwen4_mtp_mode"].as_str(),
    ) {
        (Some("off") | None, Some(false), Some("off" | "auto") | None) => {
            json!({"drafting":"off", "mtp":false, "qwen4_mtp_mode":"off"})
        }
        (Some(mode @ ("mtp" | "dflash2")), Some(true), Some("on" | "auto"))
            if !metal || mode == "mtp" =>
        {
            json!({"drafting":mode, "mtp":true, "qwen4_mtp_mode":cfg["qwen4_mtp_mode"]})
        }
        _ => return None,
    };
    if (cfg["args_written"].is_array() && cfg["args"] != cfg["args_written"])
        || !cfg["draft_model"].is_null()
        || !cfg["dflash2"].is_null()
    {
        return None;
    }
    if let Some(value) = cfg.get("user_args") {
        let args = value.as_array()?;
        if metal && !args.is_empty() {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        for pair in args.chunks(2) {
            let [flag, value] = pair else { return None };
            if !seen.insert(flag.as_str()?)
                || !matches!(
                    (flag.as_str()?, value.as_str()?),
                    ("--prefill", "auto" | "256" | "512" | "1024" | "4096")
                        | ("--vram-reserve-mib", "1024" | "1536")
                        | ("--spec", "1" | "2" | "3" | "4")
                )
            {
                return None;
            }
        }
        clean["user_args"] = value.clone();
    }
    Some(clean)
}

fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

fn binding(dir: &Path) -> Option<Binding> {
    let b: Binding = serde_json::from_slice(&read(&dir.join(RECORD), 4096)?).ok()?;
    (b.schema == 1).then_some(b)
}

fn calibrating(path: &Path) -> bool {
    path.with_extension("json.calibrating")
        .try_exists()
        .unwrap_or(true)
}

fn candidates(dir: &Path, context: u32) -> Option<Vec<(PathBuf, Binding)>> {
    let profiles = dir.parent()?;
    let suffix = format!("-{context}");
    let mut result = Vec::new();
    for entry in fs::read_dir(profiles).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path == dir
            || !entry.file_type().ok()?.is_dir()
            || !entry
                .file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(&suffix))
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            continue;
        }
        if let Some(b) = binding(&path) {
            result.push((path, b));
        }
    }
    Some(result)
}

fn select(
    sources: &[(PathBuf, Binding)],
    name: &str,
    scope: &str,
    weights: &str,
    metal: bool,
) -> Option<Vec<u8>> {
    let mut result = None;
    for (dir, b) in sources {
        if b.scope != scope || b.weights != weights {
            continue;
        }
        let path = profile_from_dir(dir).ok()?;
        if path != dir.join(name) || calibrating(&path) {
            return None;
        }
        let bytes = read(&path, 512 * 1024)?;
        if hash(&bytes) != b.profile {
            return None;
        }
        let clean = preferences(&bytes, metal)?;
        if result.as_ref().is_some_and(|old| old != &clean) {
            return None;
        }
        result = Some(clean);
    }
    serde_json::to_vec(&result?).ok()
}

pub(super) struct Pending {
    path: PathBuf,
    binding: Binding,
    migrated: Option<Vec<u8>>,
    previous: Option<Vec<u8>>,
}

fn publish_file(path: &Path, bytes: &[u8], previous: Option<&[u8]>) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    if let Some(old) = previous {
        if read(path, 4096).as_deref() != Some(old) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        file.persist(path)?;
    } else {
        file.persist_noclobber(path)?;
    }
    Ok(())
}

impl Pending {
    pub(super) fn check_backend(&self, config: &Value) -> Result<bool, ProviderError> {
        let expected = if cfg!(target_os = "macos") {
            "metal"
        } else {
            "cuda"
        };
        let matches = config["backend"].as_str().unwrap_or("cuda") == expected;
        if !matches && self.migrated.is_some() {
            return Err(unavailable(
                "Strata selected a different backend for the moved model",
            ));
        }
        Ok(matches)
    }

    pub(super) fn publish(self) -> io::Result<()> {
        let dir = self.path.parent().unwrap();
        if calibrating(&self.path) {
            return Ok(());
        }
        if let Some(bytes) = self.migrated {
            if fs::read_dir(dir)?.next().is_some() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            publish_file(&dir.join(RECORD), &serde_json::to_vec(&self.binding)?, None)?;
            publish_file(&self.path, &bytes, None)?;
            tracing::info!("Migrated verified Strata preferences");
        } else if read(&self.path, 512 * 1024).is_some_and(|v| hash(&v) == self.binding.profile) {
            publish_file(
                &dir.join(RECORD),
                &serde_json::to_vec(&self.binding)?,
                self.previous.as_deref(),
            )?;
        }
        Ok(())
    }
}

pub(super) async fn prepare(
    dir: &Path,
    files: &kquant::Files,
    context: u32,
    local: &mut Option<(PathBuf, Vec<u8>)>,
    cancel: &CancellationToken,
    detect: impl std::future::Future<Output = Option<String>>,
) -> Result<Option<Pending>, ProviderError> {
    let Some(variant) = kquant::variant(&files.shard1) else {
        return Ok(None);
    };
    let name = format!("strata-qwen4-35b-a3b-{}.json", variant.to_ascii_lowercase());
    let path = dir.join(&name);
    let metal = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    let bound = bound(dir);
    let incompatible =
        || unavailable("Cannot verify the saved Strata profile for this model and hardware");
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !dir
            .parent()
            .is_some_and(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
    {
        return Err(incompatible());
    }
    let sources = if let Some((existing, bytes)) = local {
        if bound && existing != &path {
            return Err(incompatible());
        }
        if !bound
            && (existing != &path || calibrating(&path) || preferences(bytes, metal).is_none())
        {
            return Ok(None);
        }
        Vec::new()
    } else {
        if bound {
            return Err(incompatible());
        }
        // A malformed, partial or ambiguous local profile is never a migration target.
        if !fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none()) {
            return Err(incompatible());
        }
        let sources = candidates(dir, context).unwrap_or_default();
        if sources.is_empty() {
            return Ok(None);
        }
        sources
    };
    let host = tokio::select! {
        _ = cancel.cancelled() => return Err(super::cancelled()),
        host = detect => host,
    };
    let Some(host) = host else {
        return if bound { Err(incompatible()) } else { Ok(None) };
    };
    let scope = digest(json!([
        RELEASE,
        release::FEED.sha256,
        host,
        variant,
        context,
        "text",
        strata_drafting::pcie_fast_link()
    ]));
    let stamp = || {
        Some(digest(json!([
            strata_drafting::file_stamp(&files.shard1)?,
            strata_drafting::file_stamp(&files.shard2)?
        ])))
    };
    let local_stamp = stamp().ok_or_else(incompatible)?;
    let old = read(&dir.join(RECORD), 4096);
    let previous = old
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<Binding>(bytes).ok());
    if bound {
        let b = previous
            .as_ref()
            .filter(|b| b.schema == 1 && b.scope == scope)
            .ok_or_else(incompatible)?;
        if b.local_stamp == local_stamp {
            let Some((_, bytes)) = local else {
                return Err(incompatible());
            };
            if b.profile == hash(bytes) || calibrating(&path) || preferences(bytes, metal).is_none()
            {
                return Ok(None);
            }
        }
    } else if local.is_none() && !sources.iter().any(|(_, b)| b.scope == scope) {
        return Ok(None);
    }
    // Full ordered SHA-256 on enrollment and relocation. Never compare stamps across paths.
    let paths = [files.shard1.clone(), files.shard2.clone()];
    let token = cancel.clone();
    let weights = tokio::task::spawn_blocking(move || inventory::integrity(&paths, &token))
        .await
        .map_err(super::worker_error)?;
    if cancel.is_cancelled() {
        return Err(super::cancelled());
    }
    let Ok(weights) = weights else {
        return if bound { Err(incompatible()) } else { Ok(None) };
    };
    if stamp().as_ref() != Some(&local_stamp) {
        return Err(incompatible());
    }
    if let Some(b) = previous {
        if b.weights != weights {
            return Err(incompatible());
        }
        if calibrating(&path)
            || local
                .as_ref()
                .and_then(|(_, bytes)| preferences(bytes, metal))
                .is_none()
        {
            return Ok(None);
        }
    }
    let migrated = if local.is_none() {
        let Some(bytes) = select(&sources, &name, &scope, &weights, metal) else {
            return Ok(None);
        };
        *local = Some((path.clone(), bytes.clone()));
        Some(bytes)
    } else {
        None
    };
    let profile = hash(&local.as_ref().unwrap().1);
    Ok(Some(Pending {
        path,
        migrated,
        previous: old,
        binding: Binding {
            schema: 1,
            scope,
            weights,
            profile,
            local_stamp,
        },
    }))
}

#[cfg(test)]
mod tests;
