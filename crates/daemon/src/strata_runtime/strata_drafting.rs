use super::{ExpertBudget, LaunchProfile};
use mlx_hardware_fit::HardwareProfile;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Drafting {
    #[default]
    Auto,
    Off,
    Mtp,
    Dflash2,
}

impl Drafting {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Off => "off",
            Self::Mtp => "mtp",
            Self::Dflash2 => "dflash2",
        }
    }
    pub(super) fn mtp_arg(self) -> &'static str {
        match self {
            Self::Auto | Self::Dflash2 => "auto",
            Self::Off => "off",
            Self::Mtp => "on",
        }
    }
    pub(super) fn configure(self, cfg: &mut Value) {
        if self == Self::Auto {
            return;
        }
        // Control strips the MTP flags for DFlash2. Setting mtp=false disables both drafters.
        cfg["drafting"] = json!(self);
        cfg["mtp"] = json!(self != Self::Off);
        cfg["qwen4_mtp_mode"] = json!(self.mtp_arg());
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Decision {
    pub mode: Drafting,
    pub source: &'static str,
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison_fingerprint: Option<String>,
    pub dflash2_candidate: bool,
    pub effective: Option<Drafting>,
    pub engine_generation: Option<u64>,
}

impl Default for Decision {
    fn default() -> Self {
        Self {
            mode: Drafting::Auto,
            source: "upstream_auto",
            fingerprint: None,
            comparison_fingerprint: None,
            dflash2_candidate: false,
            effective: None,
            engine_generation: None,
        }
    }
}

impl Decision {
    pub(super) fn with_expert_budget(
        mut self,
        root: &Path,
        budget: ExpertBudget,
        cfg: &Value,
    ) -> Result<Self, String> {
        // A recovery budget is not the layout admitted for the profile comparison.
        self.comparison_fingerprint = None;
        self.fingerprint = self.fingerprint.map(|key| {
            format!(
                "{:x}",
                Sha256::digest(json!([key, budget]).to_string().as_bytes())
            )
        });
        // Manual settings apply to the entire start, but a benchmark only fits one memory layout.
        if matches!(
            self.source,
            "benchmark" | "desktop_benchmark" | "upstream_auto"
        ) {
            return choose(
                root,
                Drafting::Auto,
                self.fingerprint.map(|key| (key, None)),
                self.dflash2_candidate,
                cfg,
            );
        }
        Ok(self)
    }

    pub(super) fn verify(&self, requested: u32, actual: Option<u32>) -> Result<(), String> {
        if matches!(self.source, "benchmark" | "desktop_benchmark") && actual != Some(requested) {
            return Err("Strata changed the benchmark context. Remove the stale cache entry or choose a mode manually.".into());
        }
        if self.mode != Drafting::Auto && self.effective != Some(self.mode) {
            return Err(format!("Strata requested {}, engine reported {}. Check the engine and local drafter files.",
                self.mode.name(),self.effective.map_or("unknown",Drafting::name)));
        }
        Ok(())
    }
}

pub(super) async fn effective(base_url: &str, key: &str) -> Option<(Drafting, Option<u64>)> {
    let metrics = super::local_client()
        .ok()?
        .get(format!("{base_url}/metrics"))
        .bearer_auth(key)
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json::<Value>()
        .await
        .ok()?;
    // Do not relay engine paths, logs, prompts, or the rest of /metrics.
    let mode = serde_json::from_value(metrics.pointer("/engine/drafting")?.clone())
        .ok()
        .filter(|mode| *mode != Drafting::Auto)?;
    Some((mode, metrics["engine"]["gen"].as_u64()))
}

#[derive(Deserialize)]
struct Cache {
    schema: u32,
    entries: std::collections::BTreeMap<String, Drafting>,
}

fn read_mode(path: &Path, key: &str, legacy: Option<&str>) -> Result<Option<Drafting>, String> {
    let invalid = || format!("Invalid Strata settings in {}", path.display());
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= 1024 * 1024 => (),
        _ => return Err(invalid()),
    }
    let cache: Cache = serde_json::from_slice(&std::fs::read(path).map_err(|_| invalid())?)
        .map_err(|_| invalid())?;
    if cache.schema != 1 {
        return Err(invalid());
    }
    Ok(cache
        .entries
        .get(key)
        .or_else(|| cache.entries.get(legacy?))
        .copied())
}

pub(super) fn custom_args(cfg: &Value) -> bool {
    match &cfg["user_args"] {
        Value::Null => false,
        Value::Array(args) => !args.is_empty(),
        Value::Object(args) => !args.is_empty(),
        Value::String(args) => !args.is_empty(),
        _ => true,
    }
}

pub(crate) fn manual_profile(cfg: &Value) -> bool {
    // setup.py writes drafting=off even when qwen4_mtp_mode=auto.
    custom_args(cfg)
        || cfg["mtp"].is_boolean()
        || matches!(cfg["qwen4_mtp_mode"].as_str(), Some("on" | "off"))
        || matches!(cfg["drafting"].as_str(), Some("mtp" | "dflash2"))
        || (cfg["args_written"].is_array() && cfg["args_written"] != cfg["args"])
}

// setup.py clears an old mtp=false when called with --mtp auto. Preserve
// explicit controls while still refreshing the model paths through setup.
pub(super) fn restore_preferences(saved: &Value, cfg: &mut Value) {
    for field in [
        "mtp",
        "qwen4_mtp_mode",
        "drafting",
        "user_args",
        "draft_model",
        "dflash2",
    ] {
        // Setup already merged user_args with newer edits to the Metal argument list.
        if field == "user_args"
            && cfg["backend"] == "metal"
            && cfg["args_written"].is_array()
            && saved["args_written"].is_array()
            && saved["args_written"] != saved["args"]
        {
            continue;
        }
        if let Some(value) = saved.get(field) {
            cfg[field] = value.clone();
        }
    }
}

fn choose(
    root: &Path,
    requested: Drafting,
    keys: Option<(String, Option<String>)>,
    dflash: bool,
    cfg: &Value,
) -> Result<Decision, String> {
    let (key, legacy) = keys.unzip();
    let mut decision = Decision {
        fingerprint: key,
        dflash2_candidate: dflash,
        ..Decision::default()
    };
    if requested != Drafting::Auto {
        if custom_args(cfg) {
            return Err("Use a clean profile for explicit drafting experiments".into());
        }
        decision.mode = requested;
        decision.source = "manual";
    } else if manual_profile(cfg) {
        // Control writes drafting=off for auto. Only enforce an explicit saved choice.
        decision.mode = if cfg["drafting"] == "dflash2" {
            Drafting::Dflash2
        } else if cfg["mtp"] == false || cfg["qwen4_mtp_mode"] == "off" {
            Drafting::Off
        } else if cfg["drafting"] == "mtp" || cfg["qwen4_mtp_mode"] == "on" {
            Drafting::Mtp
        } else {
            Drafting::Auto
        };
        decision.source = "profile";
    } else if let Some(key) = &decision.fingerprint {
        let overrides = root.join("drafting-overrides.json");
        if let Some(mode) = read_mode(&overrides, key, legacy.flatten().as_deref())? {
            decision.mode = mode;
            decision.source = "manual_override";
        } else if let Some(mode) = crate::engines::calibrated(root, key)
            .filter(|mode| *mode != Drafting::Dflash2 || dflash)
        {
            decision.mode = mode;
            decision.source = "desktop_benchmark";
        } else if let Ok(Some(mode)) = read_mode(&root.join("drafting-benchmarks.json"), key, None)
        {
            if mode != Drafting::Auto && (mode != Drafting::Dflash2 || dflash) {
                decision.mode = mode;
                decision.source = "benchmark";
            }
        }
    }
    if decision.mode == Drafting::Dflash2 && !dflash {
        return Err(
            "DFlash2 requires one compatible NVIDIA or Intel Arc GPU and a local Qwen4 DFlash2 pack".into(),
        );
    }
    Ok(decision)
}

// The suffix predictor can propose tokens even with drafting=off. Compare all arms
// without it and keep that setting when the user explicitly applies the winner.
pub(super) fn disable_lookup(cfg: &mut Value) -> Result<(), String> {
    const FLAG: &str = "--suffix-draft";
    let mut seen = false;
    for field in ["args", "user_args"] {
        if cfg[field].is_null() {
            continue;
        }
        let args = cfg[field]
            .as_array_mut()
            .ok_or("Invalid Strata arguments")?;
        for i in 0..args.len() {
            if args[i]
                .as_str()
                .is_some_and(|s| s.starts_with("--suffix-draft="))
            {
                return Err("Ambiguous suffix drafting argument".into());
            }
            if args[i] == FLAG {
                if seen
                    || !args
                        .get(i + 1)
                        .and_then(Value::as_str)
                        .is_some_and(|v| v.parse::<u32>().is_ok())
                {
                    return Err("Invalid suffix drafting argument".into());
                }
                args[i + 1] = json!("0");
                seen = true;
            }
        }
    }
    if !seen {
        if cfg["user_args"].is_null() {
            cfg["user_args"] = json!([]);
        }
        cfg["user_args"]
            .as_array_mut()
            .ok_or("Invalid Strata arguments")?
            .extend([json!(FLAG), json!("0")]);
    }
    Ok(())
}

pub(super) fn file_stamp(path: &Path) -> Option<Value> {
    let m = std::fs::metadata(path).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(json!([
        path.to_str()?,
        m.len(),
        t.as_secs(),
        t.subsec_nanos()
    ]))
}

// Follow the pinned Control's data_dir_of for imported Qwen4 models.
fn pack_stamps(root: &Path, cfg: &Value) -> Vec<Value> {
    let args = cfg["args"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let arg = |flag: &str| {
        args.windows(2)
            .find(|p| p[0] == flag)?
            .get(1)?
            .as_str()
            .map(Path::new)
    };
    let data = ["--pack", "--mtp"]
        .iter()
        .filter_map(|f| arg(f))
        .find_map(|p| p.parent()?.parent())
        .or_else(|| {
            ["--model", "--native", "--ple-gguf"]
                .iter()
                .filter_map(|f| arg(f))
                .find_map(|p| {
                    p.ancestors()
                        .skip(1)
                        .find(|a| {
                            a.file_name()
                                .is_some_and(|n| n.eq_ignore_ascii_case("models"))
                        })?
                        .parent()
                })
        })
        .map(Path::to_owned)
        .unwrap_or_else(|| root.join("data"));
    // Size is a preflight only. Control verifies the pack and engine compatibility.
    [
        ("qwen4-35b-a3b-dflash2.q4_0.pack", 405419008u64),
        ("qwen4-35b-a3b-dflash2.q4_0-selq4.pack", 222655488),
    ]
    .into_iter()
    .filter_map(|(name, size)| {
        file_stamp(&data.join("dflash2").join(name)).filter(|stamp| stamp[1] == size)
    })
    .collect()
}

fn can_try_dflash(h: &HardwareProfile) -> bool {
    h.gpu_count == 1
        && h.gpus.len() == 1
        && h.gpus[0].backend.eq_ignore_ascii_case("cuda")
        && h.gpus[0]
            .compute_capability
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .is_some_and(|cc| cc.is_finite() && cc >= 7.5)
}

pub(super) async fn driver_version(h: &HardwareProfile) -> Option<String> {
    let mut command = if h
        .gpus
        .iter()
        .any(|g| g.backend.eq_ignore_ascii_case("cuda"))
    {
        let mut cmd = tokio::process::Command::new("nvidia-smi");
        cmd.args(["--query-gpu=driver_version", "--format=csv,noheader"]);
        cmd
    } else if cfg!(target_os = "macos") {
        let mut cmd = tokio::process::Command::new("/usr/bin/sw_vers");
        cmd.arg("-buildVersion");
        cmd
    } else {
        return None;
    };
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    // A cold nvidia-smi on Windows can take over 14 seconds under load.
    let seconds = if cfg!(windows) { 45 } else { 5 };
    let out = tokio::time::timeout(std::time::Duration::from_secs(seconds), command.output())
        .await
        .ok()?
        .ok()?;
    let version = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !version.is_empty()).then_some(version)
}

pub(super) fn pcie_fast_link() -> bool {
    std::env::var("STRATA_PCIE_FAST_LINK").as_deref() == Ok("1")
}

fn fingerprint(
    h: &HardwareProfile,
    driver: &str,
    model: &Path,
    launch: &LaunchProfile,
    cfg: &Value,
    packs: &[Value],
    fast_link: bool,
) -> Option<(String, Option<String>)> {
    if h.gpus.is_empty() || h.is_cpu_only || launch.configured_kv.is_none() {
        return None;
    }
    let mut files = Vec::new();
    for entry in std::fs::read_dir(model.parent()?).ok()? {
        let path = entry.ok()?.path();
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("gguf") || s.eq_ignore_ascii_case("strata"))
        {
            files.push(file_stamp(&path)?);
        }
    }
    files.sort_by_cached_key(Value::to_string);
    // Omit volatile free RAM, detection time and the mode being compared.
    let mut identity = json!({
        "schema":1, "release":super::RELEASE, "feed":super::release::FEED.sha256,
        "engine":cfg["exe"], "backend":cfg["backend"], "gpu":cfg["gpu"],
        "os":h.platform, "arch":std::env::consts::ARCH, "driver":driver,
        "cpu":h.cpu_name, "cores":h.cpu_cores, "ram":h.ram_gb, "gpus":h.gpus,
        "model":file_stamp(model)?, "files":files, "packs":packs,
        "family":launch.family, "variant":launch.variant, "context":launch.requested_context,
        "parallel":launch.parallel, "vision":launch.configured_vision, "kv":launch.configured_kv,
        "ple":launch.configured_ple, "loop":launch.configured_loop
    });
    if fast_link {
        identity["pcie_fast_link"] = json!(true);
    }
    // --mtp disappears in the control arm. Locate the same prepared layer from
    // --native in every arm so changing it also invalidates a saved choice.
    if launch.variant == "GSQ-RCO-Q3_K" {
        if let Some(trunk) = cfg["args"]
            .as_array()
            .and_then(|args| args.windows(2).find(|pair| pair[0] == "--native")?[1].as_str())
            .map(Path::new)
        {
            let prepared = trunk.parent()?;
            let catalog = model.parent()?;
            let mtp = catalog.join("mtp-rt-blk40");
            let mtp = if mtp.join("dense.bin").is_file() {
                mtp
            } else {
                prepared.join("mtp-rt-blk40")
            };
            identity["prepared"] = json!([
                file_stamp(trunk),
                file_stamp(&mtp.join("dense.bin")),
                file_stamp(&mtp.join("experts.bin")),
                file_stamp(&prepared.join("mtp/mtp-q2_0.gguf")),
                file_stamp(&prepared.join("mtp/mtp-source.txt")),
                file_stamp(&prepared.join("Qwen4-35B-A3B-MTP.strata")),
                file_stamp(
                    &prepared
                        .parent()?
                        .parent()?
                        .join("Qwen4-35B-A3B-MTP.strata")
                )
            ]);
        }
    }
    if launch.configured_vision {
        let args = cfg["args"].as_array()?;
        let sidecar = cfg
            .pointer("/vision/mmproj")
            .and_then(Value::as_str)
            .or_else(|| {
                args.windows(2)
                    .rfind(|pair| pair[0] == "--vision")
                    .and_then(|pair| pair[1].as_str())
            })?;
        identity["vision_sidecar"] = file_stamp(Path::new(sidecar))?;
        identity["vision_pack_sha256"] = json!(super::release::QWEN4_VISION.sha256);
    }
    let digest = |id: &Value| format!("{:x}", Sha256::digest(id.to_string().as_bytes()));
    let current = digest(&identity);
    if super::WINDOWS_X64 && cfg["exe"] == "component:strata-q4-lite" {
        // Only manual overrides migrate from the previous Windows release.
        identity["release"] = json!("v0.2.32");
        identity["feed"] =
            json!("9c04eb86b1c9318d84bf6f3fd5648b6873e342831dac7865d7e0ed7508f90d56");
        return Some((current, Some(digest(&identity))));
    }
    // Older manual overrides predate prepared-layer stamps and n-gram PLE recognition.
    let prepared = identity.as_object_mut()?.remove("prepared").is_some();
    let ple = cfg["args"]
        .as_array()
        .and_then(|args| args.windows(2).rfind(|p| p[0] == "--ple-gguf")?[1].as_str())
        .and_then(|path| path.rsplit(['\\', '/']).next());
    let ngram = matches!(
        ple,
        Some("Qwen4-35B-A3B-ngram-Q8_0.gguf" | "Qwen4-35B-A3B-ngram-BF16.gguf")
    );
    if ngram {
        identity["ple"] = match cfg["qwen4_ple"].as_str() {
            Some("bf16" | "default") => cfg["qwen4_ple"].clone(),
            _ => Value::Null,
        };
    }
    Some((current, (prepared || ngram).then(|| digest(&identity))))
}

fn execution_keys(root: &Path, cfg: &Value, base: &str) -> Option<(String, String)> {
    let engine = root.join(format!(
        "components-{}/shapes/q4_lite/engine/{}-windows-x86_64-cuda-cuda13/strata.exe",
        super::RELEASE,
        super::CUDA13_ENGINE
    ));
    let mut settings = serde_json::Map::new();
    let mut ranking = None;
    for field in ["args", "user_args"] {
        for pair in cfg[field]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .windows(2)
        {
            if pair[0] == "--expert-profile" {
                ranking = Some(pair[1].as_str()?);
            }
            if let Some(
                flag @ ("--prefill"
                | "--expert-cache"
                | "--conversation-cache-mib"
                | "--suffix-draft"
                | "--vram-reserve-mib"
                | "--pcie-frac"
                | "--ram-keep-gib"),
            ) = pair[0].as_str()
            {
                settings.insert(flag.to_owned(), pair[1].clone());
            }
        }
    }
    let template = cfg["tokenizer"]
        .as_str()
        .and_then(|path| file_stamp(&Path::new(path).join("chat_template.jinja")));
    if let Some(path) = ranking {
        let file = super::confined_file(root, Path::new(path))?;
        // Bound reads of user-supplied paths. The Q3_K STRP is 81,944 bytes.
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .ok()?
            .take(81945)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() != 81944 {
            return None;
        }
        settings.insert(
            "--expert-profile".into(),
            json!(format!("{:x}", Sha256::digest(&bytes))),
        );
    }
    let engine = file_stamp(&engine);
    let digest = |args: &serde_json::Map<String, Value>| {
        let input = json!([base, engine, template, args, cfg["env"]]);
        format!("{:x}", Sha256::digest(input.to_string().as_bytes()))
    };
    let execution = digest(&settings);
    // Only these two variables can differ across strata-profile-bench arms.
    settings.remove("--prefill");
    settings.remove("--vram-reserve-mib");
    Some((execution, digest(&settings)))
}

pub(super) async fn decide(
    root: &Path,
    model: &Path,
    launch: &LaunchProfile,
    cfg: &Value,
    requested: Drafting,
) -> Result<Decision, String> {
    let packs = pack_stamps(root, cfg);
    if cfg["backend"] == "sycl" {
        // Control detects Arc. hardware-fit cannot identify its driver for the benchmark cache.
        let single_gpu = match &cfg["gpu"] {
            Value::Null => true,
            Value::Array(ids) => ids.len() == 1 && ids[0].is_u64(),
            index => index.is_u64(),
        };
        let dflash =
            single_gpu && launch.parallel == 1 && !launch.configured_loop && !packs.is_empty();
        return choose(root, requested, None, dflash, cfg);
    }
    let hardware = mlx_hardware_fit::detect_system(true).await.ok();
    let dflash = !packs.is_empty()
        && cfg["backend"].as_str().unwrap_or("cuda") == "cuda"
        && hardware.as_ref().is_some_and(can_try_dflash);
    let mut comparison = None;
    let key = if let Some(h) = hardware {
        driver_version(&h).await.and_then(|driver| {
            let (mut key, legacy) =
                fingerprint(&h, &driver, model, launch, cfg, &packs, pcie_fast_link())?;
            if super::WINDOWS_X64 && cfg["exe"] == "component:strata-q4-lite" {
                let (execution, common) = execution_keys(root, cfg, &key)?;
                key = execution;
                comparison = Some(common);
            }
            Some((key, legacy))
        })
    } else {
        None
    };
    let mut decision = choose(root, requested, key, dflash, cfg)?;
    decision.comparison_fingerprint = comparison;
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn drafting_disables_prompt_lookup_once() {
        let mut cfg = json!({"args":["--spec","2"]});
        disable_lookup(&mut cfg).unwrap();
        disable_lookup(&mut cfg).unwrap();
        assert_eq!(cfg["user_args"], json!(["--suffix-draft", "0"]));
        cfg["args"] = json!(["--suffix-draft", "3"]);
        assert!(disable_lookup(&mut cfg).is_err());
        cfg["user_args"] = Value::Null;
        disable_lookup(&mut cfg).unwrap();
        assert_eq!(cfg["args"][1], "0");
        assert!(disable_lookup(&mut json!({"args":["--suffix-draft","--other"]})).is_err());
    }

    fn gpu() -> HardwareProfile {
        serde_json::from_value(json!({
            "platform":"windows","cpu_name":"CPU","cpu_cores":8,"ram_gb":32,"available_ram_gb":12,
            "gpus":[{"name":"RTX 5070","vram_gb":12,"index":0,"backend":"cuda","compute_capability":"12.0"}],
            "gpu_count":1,"total_vram_gb":12,"primary_backend":"cuda","is_cpu_only":false,"detected_at":"now"
        })).unwrap()
    }

    fn launch() -> LaunchProfile {
        LaunchProfile {
            family: "qwen4-35b-a3b".into(),
            variant: "Compact".into(),
            requested_context: 8192,
            parallel: 1,
            configured_kv: Some("int8"),
            configured_ple: Some("q4"),
            configured_drafting: None,
            configured_loop: false,
            configured_vision: false,
            expert_budget: None,
            metal_expert_cache: None,
            metal_observed: None,
        }
    }

    #[test]
    fn comparison_and_drafting_depend_on_actual_expert_ranking() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("ranks.bin");
        let cfg = json!({"args":["--expert-profile",file]});
        let key = || execution_keys(root.path(), &cfg, "hardware");
        assert!(key().is_none());
        let mut bytes = vec![0; 81944];
        fs::write(&file, &bytes).unwrap();
        let first = key().unwrap();
        bytes[28] = 1;
        fs::write(&file, &bytes).unwrap();
        let second = key().unwrap();
        assert_ne!(first.0, second.0);
        assert_ne!(first.1, second.1);
        fs::write(&file, "partial").unwrap();
        assert!(key().is_none());
    }

    #[test]
    fn execution_identity_separates_cache_template_binary_and_prefill() {
        let root = tempfile::tempdir().unwrap();
        let mut cfg = json!({"exe":"component:strata-q4-lite","args":["--prefill","1024"], "tokenizer":root.path()});
        let key = |cfg: &Value| execution_keys(root.path(), cfg, "hardware").unwrap();
        let old = key(&cfg);
        cfg["user_args"] = json!(["--prefill", "4096", "--vram-reserve-mib", "1024"]);
        let tuned = key(&cfg);
        assert_ne!(old.0, tuned.0);
        assert_eq!(old.1, tuned.1);
        cfg["args"] = json!(["--suffix-draft", "0", "--conversation-cache-mib", "0"]);
        assert_ne!(tuned.1, key(&cfg).1);
        let previous = key(&cfg);
        fs::write(root.path().join("chat_template.jinja"), "template").unwrap();
        assert_ne!(previous.1, key(&cfg).1);
        let before = key(&cfg);
        let dir = root.path().join(format!(
            "components-{}/shapes/q4_lite/engine/{}-windows-x86_64-cuda-cuda13",
            super::super::RELEASE,
            super::super::CUDA13_ENGINE
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("strata.exe"), "fixture").unwrap();
        assert_ne!(before.1, key(&cfg).1);
    }

    #[test]
    fn fingerprint_tracks_context_hardware_driver_and_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.strata");
        fs::write(&model, "test").unwrap();
        let key = |h: &HardwareProfile, driver: &str, p: &LaunchProfile| {
            fingerprint(
                h,
                driver,
                &model,
                p,
                &json!({"exe":"component:strata-q4-lite"}),
                &[],
                false,
            )
            .unwrap()
        };
        let baseline = key(&gpu(), "621", &launch());
        let mut h = gpu();
        h.available_ram_gb = 5.;
        assert_eq!(baseline, key(&h, "621", &launch()));
        h.gpus[0].name = "RTX 5090".into();
        assert_ne!(baseline, key(&h, "621", &launch()));
        assert_ne!(baseline, key(&gpu(), "622", &launch()));
        for p in [
            LaunchProfile {
                requested_context: 32768,
                ..launch()
            },
            LaunchProfile {
                configured_ple: Some("q8"),
                ..launch()
            },
            LaunchProfile {
                configured_kv: Some("fp16"),
                ..launch()
            },
            LaunchProfile {
                variant: "Ultra".into(),
                ..launch()
            },
        ] {
            assert_ne!(baseline, key(&gpu(), "621", &p));
        }
        fs::write(&model, "new weights").unwrap();
        assert_ne!(baseline, key(&gpu(), "621", &launch()));
        let baseline = key(&gpu(), "621", &launch());
        fs::write(dir.path().join("mtp.strata"), "draft").unwrap();
        assert_ne!(baseline, key(&gpu(), "621", &launch()));
    }

    #[test]
    fn off_and_mtp_share_identity_until_prepared_weights_change() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("q3.gguf");
        let trunk = dir.path().join("prepared/trunk.gguf");
        let layer = trunk.parent().unwrap().join("mtp-rt-blk40");
        fs::create_dir_all(&layer).unwrap();
        fs::write(&model, "weights").unwrap();
        fs::write(&trunk, "trunk").unwrap();
        let launch = LaunchProfile {
            variant: "GSQ-RCO-Q3_K".into(),
            ..launch()
        };
        let key = |args: Value| {
            fingerprint(
                &gpu(),
                "621",
                &model,
                &launch,
                &json!({"args":args}),
                &[],
                false,
            )
            .unwrap()
        };
        let plain = key(json!(["--native", trunk]));
        assert_eq!(plain, key(json!(["--native", trunk, "--mtp", layer])));
        fs::write(layer.join("experts.bin"), "new").unwrap();
        assert_ne!(plain, key(json!(["--native", trunk])));
    }

    #[test]
    fn legacy_q3_key_is_only_used_for_manual_overrides() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let model = root.join("q3.gguf");
        fs::write(&model, "weights").unwrap();
        let profile = LaunchProfile {
            variant: "GSQ-RCO-Q3_K".into(),
            configured_ple: Some("q8"),
            ..launch()
        };
        let old_profile = LaunchProfile {
            configured_ple: Some("default"),
            ..profile.clone()
        };
        let cfg = json!({"args":["--native", model, "--ple-gguf", "Qwen4-35B-A3B-ngram-Q8_0.gguf"], "qwen4_ple":"default"});
        let keys = fingerprint(&gpu(), "621", &model, &profile, &cfg, &[], false).unwrap();
        let old = fingerprint(&gpu(), "621", &model, &old_profile, &json!({}), &[], false)
            .unwrap()
            .0;
        assert_ne!(keys.0, old);
        assert_eq!(keys.1.as_ref(), Some(&old));
        let select = || choose(root, Drafting::Auto, Some(keys.clone()), false, &cfg).unwrap();
        let entry = json!({"schema":1,"entries":{(old.as_str()):"off"}});
        fs::write(root.join("drafting-benchmarks.json"), entry.to_string()).unwrap();
        assert_eq!(select().source, "upstream_auto");
        let overrides = root.join("drafting-overrides.json");
        fs::write(&overrides, entry.to_string()).unwrap();
        assert_eq!(select().mode, Drafting::Off);
        assert_eq!(select().fingerprint.as_ref(), Some(&keys.0));
        let mut both = entry;
        both["entries"][&keys.0] = json!("mtp");
        fs::write(overrides, both.to_string()).unwrap();
        assert_eq!(select().mode, Drafting::Mtp);
    }

    #[test]
    fn visual_sidecar_is_part_of_the_benchmark_identity() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.strata");
        let sidecar = dir.path().join("encoder.bin");
        fs::write(&model, "weights").unwrap();
        fs::write(&sidecar, "vision").unwrap();
        let cfg = json!({"exe":"component:strata-q4-lite", "args":["--vision", sidecar]});
        let visual = LaunchProfile {
            configured_vision: true,
            ..launch()
        };
        let key =
            |profile: &LaunchProfile| fingerprint(&gpu(), "621", &model, profile, &cfg, &[], false);
        assert_ne!(
            key(&visual),
            fingerprint(&gpu(), "621", &model, &visual, &cfg, &[], true)
        );
        assert_ne!(key(&launch()), key(&visual));
        let original = key(&visual).unwrap();
        fs::write(&sidecar, "replacement").unwrap();
        assert_ne!(Some(original), key(&visual));
        fs::remove_file(&sidecar).unwrap();
        assert_eq!(key(&visual), None);
    }

    #[test]
    fn memory_recovery_preserves_manual_selection_and_separates_benchmarks() {
        let dir = tempfile::tempdir().unwrap();
        let limited = |source| {
            Decision {
                mode: Drafting::Mtp,
                source,
                fingerprint: Some("normal".into()),
                ..Decision::default()
            }
            .with_expert_budget(
                dir.path(),
                ExpertBudget::for_host(32649).unwrap(),
                &json!({}),
            )
            .unwrap()
        };
        let recovered = limited("benchmark");
        assert_eq!(recovered.source, "upstream_auto");
        assert_eq!(recovered.mode, Drafting::Auto);
        let key = recovered.fingerprint.unwrap();
        assert_ne!(key, "normal");
        fs::write(
            dir.path().join("drafting-benchmarks.json"),
            json!({"schema":1,"entries":{(key.as_str()):"off"}}).to_string(),
        )
        .unwrap();
        assert_eq!(limited("benchmark").mode, Drafting::Off);
        for source in ["manual", "manual_override", "profile"] {
            let d = limited(source);
            assert_eq!(d.fingerprint.as_ref(), Some(&key));
            assert_eq!(d.source, source);
            assert_eq!(d.mode, Drafting::Mtp);
        }
    }

    #[test]
    fn explicit_request_and_manual_settings_beat_cache() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let select = |mode, key: &str, cfg: &Value| {
            choose(root, mode, Some((key.into(), None)), false, cfg).unwrap()
        };
        let cfg = json!({"drafting":"off","qwen4_mtp_mode":"auto"});
        let auto = || select(Drafting::Auto, "k", &cfg);
        let cache = root.join("drafting-benchmarks.json");
        fs::write(&cache, "broken").unwrap();
        assert_eq!(auto().source, "upstream_auto");
        fs::write(
            &cache,
            r#"{"schema":1,"entries":{"k":"off","other":"dflash2"}}"#,
        )
        .unwrap();
        assert_eq!(auto().mode, Drafting::Off);
        assert_eq!(
            select(Drafting::Auto, "other", &cfg).source,
            "upstream_auto"
        );
        assert_eq!(
            select(Drafting::Auto, "missing", &cfg).source,
            "upstream_auto"
        );
        for profile in [
            json!({"mtp":false}),
            json!({"qwen4_mtp_mode":"on"}),
            json!({"user_args":["--spec","1"]}),
        ] {
            assert_eq!(select(Drafting::Auto, "k", &profile).source, "profile");
        }
        fs::write(
            root.join("drafting-overrides.json"),
            r#"{"schema":1,"entries":{"k":"auto"}}"#,
        )
        .unwrap();
        assert_eq!(auto().source, "manual_override");
        assert_eq!(auto().mode, Drafting::Auto);
        assert_eq!(select(Drafting::Mtp, "k", &cfg).mode, Drafting::Mtp);
    }

    #[test]
    fn restored_drafting_requires_the_requested_runtime_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        for (saved, mode) in [
            (
                json!({"mtp":true,"drafting":"mtp","qwen4_mtp_mode":"on"}),
                Drafting::Mtp,
            ),
            (json!({"mtp":false}), Drafting::Off),
            (json!({"drafting":"dflash2"}), Drafting::Dflash2),
        ] {
            let mut cfg = json!({"drafting":"off","qwen4_mtp_mode":"auto"});
            restore_preferences(&saved, &mut cfg);
            let mut decision = choose(dir.path(), Drafting::Auto, None, true, &cfg).unwrap();
            assert_eq!(decision.mode, mode);
            assert!(decision.verify(4096, Some(4096)).is_err());
            decision.effective = Some(mode);
            decision.verify(4096, Some(4096)).unwrap();
            if mode == Drafting::Dflash2 {
                assert!(choose(dir.path(), Drafting::Auto, None, false, &cfg).is_err());
            }
        }
    }

    #[test]
    fn manual_modes_and_missing_drafter_do_not_reuse_benchmark() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let cfg = json!({"qwen4_mtp_mode":"auto"});
        let cache = root.join("drafting-benchmarks.json");
        assert_eq!(
            choose(root, Drafting::Auto, None, true, &cfg)
                .unwrap()
                .source,
            "upstream_auto"
        );
        let contents = br#"{"schema":1,"entries":{"k":"dflash2"}}"#;
        fs::write(&cache, contents).unwrap();
        let select = |requested, available| {
            choose(root, requested, Some(("k".into(), None)), available, &cfg)
        };
        for mode in [Drafting::Off, Drafting::Mtp, Drafting::Dflash2] {
            let choice = select(mode, true).unwrap();
            assert_eq!(choice.mode, mode);
            assert_eq!(choice.source, "manual");
        }
        assert_eq!(select(Drafting::Auto, true).unwrap().source, "benchmark");
        assert_eq!(
            select(Drafting::Auto, false).unwrap().source,
            "upstream_auto"
        );
        assert!(select(Drafting::Dflash2, false).is_err());
        assert_eq!(fs::read(&cache).unwrap(), contents);
    }

    #[test]
    fn manual_off_survives_setup_and_pack_preflight_uses_the_import_path() {
        let saved = json!({"mtp":false,"user_args":["--spec","1"],"args":["old"]});
        let mut cfg = json!({"args":["new"],"qwen4_mtp_mode":"auto"});
        restore_preferences(&saved, &mut cfg);
        assert_eq!(cfg["args"], json!(["new"]));
        assert_eq!(cfg["mtp"], false);
        assert!(manual_profile(&cfg));
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("catalog");
        let cfg = json!({"args":["--model",data.join("models/Qwen4/compact.strata")]});
        fs::create_dir_all(data.join("dflash2")).unwrap();
        let pack =
            fs::File::create(data.join("dflash2/qwen4-35b-a3b-dflash2.q4_0-selq4.pack")).unwrap();
        assert!(pack_stamps(dir.path(), &cfg).is_empty());
        pack.set_len(222655488).unwrap();
        assert_eq!(pack_stamps(dir.path(), &cfg).len(), 1);
    }

    #[test]
    fn dflash_requires_supported_hardware_and_an_open_draft_layer() {
        let mut h = gpu();
        assert!(can_try_dflash(&h));
        h.gpus[0].compute_capability = Some("7.0".into());
        assert!(!can_try_dflash(&h));
        h.gpus[0].backend = "metal".into();
        h.gpus[0].compute_capability = None;
        assert!(!can_try_dflash(&h));
        let mut cfg = json!({"qwen4_mtp":"sidecar"});
        assert!(choose(Path::new("."), Drafting::Dflash2, None, false, &cfg).is_err());
        Drafting::Dflash2.configure(&mut cfg);
        assert_eq!(cfg["mtp"], true);
        assert_eq!(cfg["qwen4_mtp_mode"], "auto");
        assert_eq!(cfg["drafting"], "dflash2");
        Drafting::Off.configure(&mut cfg);
        assert_eq!(cfg["mtp"], false);
        assert_eq!(cfg["qwen4_mtp_mode"], "off");
        Drafting::Mtp.configure(&mut cfg);
        assert_eq!(cfg["qwen4_mtp_mode"], "on");
    }

    #[tokio::test]
    async fn arc_dflash_requires_a_local_pack_and_one_gpu_and_leaves_auto_to_control() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let model = root.join("Qwen4-35B-A3B-GSQ-RCO-Q3_K_XL-00001-of-00002.gguf");
        let mut launch = launch();
        launch.variant = "GSQ-RCO-Q3_K_XL".into();
        let mut cfg = json!({"backend":"sycl", "drafting":"off", "args":["--native", model]});
        assert!(decide(root, &model, &launch, &cfg, Drafting::Dflash2)
            .await
            .is_err());
        let folder = root.join("data/dflash2");
        fs::create_dir_all(&folder).unwrap();
        fs::File::create(folder.join("qwen4-35b-a3b-dflash2.q4_0.pack"))
            .unwrap()
            .set_len(405419008)
            .unwrap();
        let auto = decide(root, &model, &launch, &cfg, Drafting::Auto)
            .await
            .unwrap();
        assert!(auto.dflash2_candidate);
        assert_eq!(auto.mode, Drafting::Auto);
        assert_eq!(auto.source, "upstream_auto");
        assert!(auto.fingerprint.is_none());
        cfg["gpu"] = json!(0);
        let manual = decide(root, &model, &launch, &cfg, Drafting::Dflash2)
            .await
            .unwrap();
        assert_eq!(manual.mode, Drafting::Dflash2);
        cfg["gpu"] = json!([0, 1]);
        assert!(decide(root, &model, &launch, &cfg, Drafting::Dflash2)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn metrics_verify_engine_not_just_requested_drafter() {
        use axum::{http::HeaderMap, routing::get, Json, Router};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new().route(
            "/metrics",
            get(|headers: HeaderMap| async move {
                assert_eq!(headers["authorization"], "Bearer test");
                assert_eq!(headers["accept"], "application/json");
                Json(json!({"engine":{"drafting":"off","gen":2}}))
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (mode, generation) = effective(&url, "test").await.unwrap();
        server.abort();
        assert_eq!((mode, generation), (Drafting::Off, Some(2)));
        let mut d = Decision {
            mode: Drafting::Mtp,
            effective: Some(mode),
            source: "benchmark",
            ..Default::default()
        };
        assert!(d.verify(8192, Some(8192)).is_err());
        d.mode = Drafting::Off;
        assert!(d.verify(8192, Some(4096)).is_err());
        assert!(d.verify(8192, Some(8192)).is_ok());
    }

    #[tokio::test]
    #[ignore = "requires a local CUDA or Metal GPU"]
    async fn local_hardware_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("fixture.strata");
        fs::write(&model, []).unwrap();
        let cfg = json!({"args":[],"exe":"fixture"});
        let d = decide(dir.path(), &model, &launch(), &cfg, Drafting::Auto)
            .await
            .unwrap();
        let key = d.fingerprint.expect("missing hardware or driver identity");
        fs::write(
            dir.path().join("drafting-benchmarks.json"),
            json!({"schema":1,"entries":{(key.as_str()):"off"}}).to_string(),
        )
        .unwrap();
        let d = decide(dir.path(), &model, &launch(), &cfg, Drafting::Auto)
            .await
            .unwrap();
        assert_eq!(d.fingerprint.as_deref(), Some(key.as_str()));
        assert_eq!(d.source, "benchmark");
        assert_eq!(d.mode, Drafting::Off);
    }
}
