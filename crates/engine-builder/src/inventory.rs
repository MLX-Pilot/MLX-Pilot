//! Passive hardware and model inspection, memory admission and streaming identity checks.

mod gguf;
#[cfg(windows)]
mod windows;

pub use gguf::{inspect, ModelInfo};
use mlx_hardware_fit::HardwareProfile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{File, Metadata, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio_util::sync::CancellationToken;

const MIB: u64 = 1024 * 1024;
pub const Q3_FILE: &str = "Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf";
pub const PLE_FILE: &str = "Qwen4-35B-A3B-ngram-Q8_0.gguf";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hardware {
    pub profile: HardwareProfile,
    pub os_version: Option<String>,
    pub arch: String,
    pub cpu_threads: usize,
    pub simd: Vec<String>,
    pub device_key: Option<String>,
    pub driver: Option<String>,
    pub compute_capability: Option<String>,
    pub free_vram_mib: Option<u64>,
    pub dxgi_available_mib: Option<u64>,
    pub commit_free_mib: Option<u64>,
    pub pcie_generation: Option<u32>,
    pub pcie_width: Option<u32>,
}

struct Cuda {
    uuid: String,
    driver: String,
    free_mib: u64,
    dxgi_mib: Option<u64>,
    pcie_gen: Option<u32>,
    pcie_width: Option<u32>,
}

fn snapshot(
    profile: HardwareProfile,
    cuda: Option<Cuda>,
    commit_free_mib: Option<u64>,
) -> Hardware {
    #[cfg(target_arch = "x86_64")]
    let simd = [
        ("AVX2", is_x86_feature_detected!("avx2")),
        ("FMA", is_x86_feature_detected!("fma")),
        ("AVX512F", is_x86_feature_detected!("avx512f")),
    ]
    .into_iter()
    .filter(|(_, ok)| *ok)
    .map(|(name, _)| name.to_string())
    .collect::<Vec<_>>();
    #[cfg(target_arch = "aarch64")]
    let simd = vec![String::from("NEON")];
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    let simd: Vec<String> = Vec::new();
    let os_version = System::long_os_version();
    let gpu = match profile.gpus.as_slice() {
        [gpu] if gpu.backend == "cuda" && profile.gpu_count == 1 && !profile.is_cpu_only => {
            Some(gpu)
        }
        _ => None,
    };
    let compute_capability = gpu.and_then(|g| g.compute_capability.clone());
    // Exclude dynamic memory, PCIe power state, and timestamps from persistent identity.
    let device_key = gpu.zip(cuda.as_ref()).and_then(|(gpu, c)| {
        let key = serde_json::to_vec(&(
            "mlx-device-v1",
            &profile.platform,
            std::env::consts::ARCH,
            &os_version,
            &profile.cpu_name,
            profile.cpu_cores,
            &simd,
            profile.ram_gb,
            &c.uuid,
            &c.driver,
            &gpu.name,
            gpu.vram_gb,
            compute_capability.as_ref()?,
        ))
        .ok()?;
        Some(format!("{:x}", Sha256::digest(key)))
    });
    let c = cuda.as_ref();
    Hardware {
        os_version,
        arch: std::env::consts::ARCH.into(),
        simd,
        cpu_threads: std::thread::available_parallelism().map_or(profile.cpu_cores, usize::from),
        device_key,
        driver: c.map(|c| c.driver.clone()),
        compute_capability,
        free_vram_mib: c.map(|c| c.free_mib),
        dxgi_available_mib: c.and_then(|c| c.dxgi_mib),
        commit_free_mib,
        pcie_generation: c.and_then(|c| c.pcie_gen),
        pcie_width: c.and_then(|c| c.pcie_width),
        profile,
    }
}

pub async fn hardware() -> Result<Hardware, String> {
    let profile = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        mlx_hardware_fit::detect_system(true),
    )
    .await
    .map_err(|_| "Hardware inventory timed out")??;
    #[cfg(windows)]
    let (cuda, commit) = (windows::cuda(), windows::commit_free_mib());
    #[cfg(not(windows))]
    let (cuda, commit) = (None, None);
    Ok(snapshot(profile, cuda, commit))
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub available_mib: u64,
    pub rss_mib: u64,
    pub vram_mib: Option<u64>,
}

/// RSS is the sum of working sets for the owned process tree. VRAM covers the whole adapter.
pub fn usage(root_pid: u32) -> Usage {
    let mut system = System::new();
    system.refresh_memory();
    let mut rss = 0u64;
    if root_pid != 0 {
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::new().with_memory(),
        );
        let mut children = HashMap::new();
        for (&pid, process) in system.processes() {
            if let Some(parent) = process.parent() {
                children.entry(parent).or_insert_with(Vec::new).push(pid);
            }
        }
        let mut visited = HashSet::new();
        let mut pending = vec![Pid::from_u32(root_pid)];
        while let Some(pid) = pending.pop() {
            if !visited.insert(pid) {
                continue;
            }
            if let Some(process) = system.process(pid) {
                rss = rss.saturating_add(process.memory());
                if let Some(group) = children.get(&pid) {
                    pending.extend_from_slice(group);
                }
            }
        }
    }
    Usage {
        available_mib: mlx_hardware_fit::available_memory(&system).unwrap_or(0) / MIB,
        rss_mib: rss / MIB,
        #[cfg(windows)]
        vram_mib: windows::used_mib(),
        #[cfg(not(windows))]
        vram_mib: None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryPlan {
    pub context: u32,
    pub prefill: u32,
    pub vram_reserve_mib: u32,
    pub kv_mib: u64,
    pub gpu_expert_mib: u64,
    pub ram_expert_mib: u64,
    pub file_expert_mib: u64,
    pub gpu_slots_estimate: u32,
    pub bottleneck: String,
}

/// Single-sequence Qwen4 Q3_K, KV INT8 and MTP. The executor performs final placement
/// after allocating its CUDA context and rechecking actual memory pressure.
pub fn plan(
    hw: &Hardware,
    model: &ModelInfo,
    ctx: u32,
    prefill: u32,
    reserve_mib: u32,
) -> Result<MemoryPlan, String> {
    if hw.device_key.is_none() {
        return Err("A single identifiable CUDA GPU is required".into());
    }
    if !(4096..=131072).contains(&ctx)
        || ctx > model.max_context
        || prefill > ctx
        || reserve_mib < 1024
        || model.layers != 40
        || model.experts != 256
        || model.kv_heads != 2
        || model.attention_layers != 10
        || model.expert_bytes != 12_635_340_800
        || model.slot_bytes_per_layer.len() != 40
    {
        return Err("Unsupported context, reserve or expert layout".into());
    }
    let driver = hw.free_vram_mib.ok_or("No live VRAM sample")?;
    let vram = driver.min(hw.dxgi_available_mib.unwrap_or(driver));
    let physical = (hw.profile.available_ram_gb * 1024.0) as u64;
    // 10 full attention layers, K and V, 256 elements per head, INT8 plus FP16 scale per 32.
    let kv_mib = (u64::from(ctx) * 10 * 2 * 2 * 256 / 32 * 34).div_ceil(MIB);
    // Includes resident projections, draft layer and recurrent state. The 970 MiB token
    // embedding is host-mapped. PLE pages are read on demand, not allocated up front.
    let scratch = u64::from(if prefill == 0 { 1024 } else { prefill }).div_ceil(2);
    let fixed = 3200 + scratch + kv_mib;
    let gpu_budget = vram.saturating_sub(u64::from(reserve_mib) + fixed);
    // The file-backed embedding and physical OS headroom do not reserve private commit.
    let physical_budget = physical.saturating_sub(4096 + 970 + 800);
    let commit_budget = hw
        .commit_free_mib
        .unwrap_or(physical)
        .saturating_sub(800 + 512);
    let host_budget = physical_budget.min(commit_budget);
    if gpu_budget == 0 || host_budget == 0 {
        return Err("Insufficient headroom for fixed allocations and safety reserves".into());
    }
    let mut placed = 0u64;
    let mut slots = 0;
    // The initial profile orders experts by rank across layers. Each layer has its own blob size.
    for &bytes in model.slot_bytes_per_layer.iter().cycle().take(40 * 256) {
        if bytes == 0
            || placed
                .checked_add(bytes)
                .is_none_or(|size| size.div_ceil(MIB) > gpu_budget || size > model.expert_bytes)
        {
            break;
        }
        placed += bytes;
        slots += 1;
    }
    let gpu_expert_mib = placed.div_ceil(MIB);
    let remaining = (model.expert_bytes - placed).div_ceil(MIB);
    let ram_expert_mib = remaining.min(host_budget);
    let file_expert_mib = remaining - ram_expert_mib;
    Ok(MemoryPlan {
        context: ctx,
        prefill,
        vram_reserve_mib: reserve_mib,
        kv_mib,
        gpu_expert_mib,
        ram_expert_mib,
        file_expert_mib,
        gpu_slots_estimate: slots,
        bottleneck: if file_expert_mib > 0 {
            "file_io"
        } else if ram_expert_mib > 0 {
            "pcie"
        } else {
            "gpu"
        }
        .into(),
    })
}

fn open_regular(path: &Path) -> Result<(File, Metadata), String> {
    for parent in path.ancestors().filter(|a| !a.as_os_str().is_empty()) {
        let meta = parent.symlink_metadata().map_err(|e| e.to_string())?;
        #[cfg(windows)]
        let link = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
        #[cfg(not(windows))]
        let link = meta.is_symlink();
        if link || (parent == path && !meta.is_file()) {
            return Err("Expected a regular file outside symlinks and reparse points".into());
        }
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1);
    let file = options.open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Expected regular file".into());
    }
    Ok((file, meta))
}

/// The input sequence defines file roles. Bind lengths and payloads, not install paths.
/// Call this on a blocking worker, never during preview.
pub fn integrity(paths: &[PathBuf], cancel: &CancellationToken) -> Result<String, String> {
    if paths.is_empty() || paths.len() > 128 {
        return Err("Invalid artifact file count".into());
    }
    // Retain read-only handles for the whole pass. Windows refuses concurrent writes and renames.
    let mut files = Vec::with_capacity(paths.len());
    let mut total = 0u64;
    for path in paths {
        if cancel.is_cancelled() {
            return Err("Cancelled".into());
        }
        let (file, meta) = open_regular(path)?;
        total = total
            .checked_add(meta.len())
            .filter(|s| *s <= 128 * 1024 * MIB)
            .ok_or("Artifact set too large")?;
        files.push((file, meta));
    }
    if paths.len() > 2 {
        gguf::verify_prepared(paths)?;
    }
    let mut set = Sha256::new();
    set.update(b"mlx-engine-files-v1");
    let mut buffer = vec![0; MIB as usize];
    for (path, (file, meta)) in paths.iter().zip(&mut files) {
        let len = meta.len();
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut left = len;
        while left > 0 {
            if cancel.is_cancelled() {
                return Err("Cancelled".into());
            }
            let chunk = left.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..chunk])
                .map_err(|e| e.to_string())?;
            digest.update(&buffer[..chunk]);
            left -= chunk as u64;
        }
        let hash = digest.finish();
        let hex = || {
            use std::fmt::Write;
            let mut out = String::with_capacity(64);
            for b in hash.as_ref() {
                write!(out, "{b:02x}").expect("infallible String write");
            }
            out
        };
        // The packaged Control and the upstream 0.2.32 source pin two same-size Q3_K revisions.
        let valid = match path.file_name().and_then(|n| n.to_str()) {
            Some(name) if name.eq_ignore_ascii_case(Q3_FILE) => matches!(
                hex().as_str(),
                "9dfb9b4696d471f16497e8053fd209550858f3dd64ebee7e2572a6e76cfc54f5"
                    | "a1c3c47b3c37f4163e7618c92d5b2acab8d0d41300593e84bfaf1ad80bb7d06b"
            ),
            Some(name) if name.eq_ignore_ascii_case(PLE_FILE) => {
                hex() == "537fac733dd303202d4d13e517fd27eb0726b4e6452a45ae6540fa5db067ba0e"
            }
            _ => true,
        };
        if !valid {
            return Err("Unrecognized Q3_K or PLE SHA-256".into());
        }
        set.update(len.to_le_bytes());
        set.update(hash.as_ref());
    }
    for (path, (_, meta)) in paths.iter().zip(&files) {
        let after = path.symlink_metadata().map_err(|e| e.to_string())?;
        if after.is_symlink()
            || meta.len() != after.len()
            || meta.modified().ok() != after.modified().ok()
        {
            return Err("Artifact changed while hashing".into());
        }
    }
    Ok(format!("{:x}", set.finalize()))
}

#[cfg(test)]
mod tests;
