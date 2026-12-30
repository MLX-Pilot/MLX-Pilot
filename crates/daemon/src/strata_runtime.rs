use mlx_engine_builder::strata_metal;
use mlx_ollama_core::ProviderError;
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

mod kquant;
mod metal;
use metal::MetalObserved;
mod portable;
pub(crate) use portable::text_profile_dir;
mod release;
mod strata_drafting;
pub(crate) use strata_drafting::manual_profile;
use strata_drafting::Decision;
pub(crate) use strata_drafting::Drafting;

const WINDOWS_X64: bool = cfg!(all(windows, target_arch = "x86_64"));
pub(crate) const RELEASE: &str = if WINDOWS_X64 { "v0.2.37" } else { "v0.2.32" };
pub(crate) const CUDA13_ENGINE: &str = "0.1.89";
const READY_TIMEOUT: Duration = Duration::from_secs(300);
const PREPARE_TIMEOUT: Duration = Duration::from_secs(7200);
const DEFAULT_CONTEXT: u32 = 4096;
const STRATA_PARALLEL: u32 = 1;
const MAX_REASONING_TEMPLATE: u64 = 256 * 1024;

#[derive(Clone)]
pub(crate) struct StrataRuntime {
    pub(crate) root: PathBuf,
    pub(crate) experiment: Option<Arc<crate::engines::Launch>>,
    reservation: Arc<tokio::sync::RwLock<()>>,
    operation: Arc<Mutex<()>>,
    state: Arc<Mutex<RuntimeState>>,
}

#[derive(Default)]
struct RuntimeState {
    phase: Option<Phase>,
    owned: Option<OwnedServer>,
    active: Option<CancellationToken>,
}

struct OwnedServer {
    child: Child,
    log: PathBuf,
    selection: Option<crate::engines::Selection>,
    engine_fallback: Option<String>,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
    model: PathBuf,
    model_id: String,
    context: Option<u32>,
    requested_context: u32,
    base_url: String,
    key: String,
    profile_prepare_duration_ms: u64,
    model_load_duration_ms: u64,
    launch_profile: LaunchProfile,
    metal_monitor: Option<tokio::sync::watch::Receiver<metal::System>>,
    reasoning_template: Option<String>,
    requested_drafting: Drafting,
    decision: Decision,
    _directory: tempfile::TempDir,
}

#[derive(Clone)]
enum Phase {
    Installing,
    Starting,
    Stopping,
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct StrataStatus {
    pub phase: &'static str,
    pub version: Option<&'static str>,
    pub message: String,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub vision: bool,
    pub context: Option<u32>,
    pub profile_prepare_duration_ms: Option<u64>,
    /// Wall time from spawning the serve child to authenticated readiness.
    pub model_load_duration_ms: Option<u64>,
    launch_profile: Option<LaunchProfile>,
    drafting_decision: Option<Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    engine_run: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    engine_fallback: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct LaunchProfile {
    family: String,
    variant: String,
    requested_context: u32,
    parallel: u32,
    configured_kv: Option<&'static str>,
    configured_ple: Option<&'static str>,
    configured_drafting: Option<&'static str>,
    configured_loop: bool,
    configured_vision: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    expert_budget: Option<ExpertBudget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metal_expert_cache: Option<strata_metal::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metal_observed: Option<MetalObserved>,
}

#[derive(Clone, Copy, Debug, Serialize)]
struct ExpertBudget {
    vram_budget_gib: f64,
    ram_reserve_mib: u64,
}

impl ExpertBudget {
    fn for_host(ram_mib: u64) -> Option<Self> {
        // Control accepts a physical RAM reserve. Leave 2 GiB for the 1,616 MiB SSD ring and hot experts.
        Some(Self {
            // The first CUDA image temporarily needs two copies of the vision weights.
            vram_budget_gib: 3.5,
            ram_reserve_mib: ram_mib.checked_sub(2048).filter(|v| *v > 0)?,
        })
    }

    fn configure(self, cfg: &mut Value) {
        cfg["user_args"] = serde_json::json!([
            "--vram-budget",
            self.vram_budget_gib.to_string(),
            "--ram-reserve-mib",
            self.ram_reserve_mib.to_string()
        ]);
    }
}

impl LaunchProfile {
    fn can_limit_experts(&self, cfg: &Value) -> bool {
        self.expert_budget.is_none()
            && self.configured_vision
            && self.family == "qwen4-35b-a3b"
            && self.variant == "Compact"
            && cfg["exe"] == "component:strata-q4-lite/strata-q4-lite"
            && cfg["backend"].as_str().unwrap_or("cuda") == "cuda"
            && cfg["memory_guard"] != false
            && !strata_drafting::custom_args(cfg)
            && cfg["args"].as_array().is_some_and(|args| {
                args.iter().all(|arg| {
                    arg.as_str()
                        .is_some_and(|a| !a.starts_with("--ram-") && !a.starts_with("--vram-"))
                })
            })
    }

    fn from_generated(selection: &ImportModel, context: u32, profile: &Value) -> Self {
        let arg = |flag: &str| {
            profile["args"]
                .as_array()?
                .windows(2)
                .rfind(|pair| pair[0].as_str() == Some(flag))
                .and_then(|pair| pair[1].as_str())
        };
        let configured_kv = match arg("--kv") {
            // Control can omit --kv for Metal, whose Qwen4 format is int8.
            None if selection.family == "qwen4-35b-a3b" && profile["backend"] == "metal" => {
                Some("int8")
            }
            Some("int8") => Some("int8"),
            Some("fp8") => Some("fp8"),
            Some("fp16") => Some("fp16"),
            Some("k8v4") => Some("k8v4"),
            Some("q4_0") => Some("q4_0"),
            _ => None,
        };
        let configured_ple =
            match arg("--ple-gguf").and_then(|path| path.rsplit(['\\', '/']).next()) {
                Some("Qwen4-35B-A3B-PLE-Q4.gguf") => Some("q4"),
                Some("Qwen4-35B-A3B-PLE-Q8_0.gguf" | "Qwen4-35B-A3B-ngram-Q8_0.gguf") => Some("q8"),
                Some("Qwen4-35B-A3B-ngram-BF16.gguf") => Some("bf16"),
                _ if profile["qwen4_ple"] == "bf16" => Some("bf16"),
                _ if profile["qwen4_ple"] == "default" => Some("default"),
                _ => None,
            };
        let configured_drafting = match profile["drafting"].as_str() {
            Some("dflash2") => Some("dflash2"),
            _ if profile["mtp"] == false => Some("off"),
            _ if profile["qwen4_mtp"].is_string() => Some(if profile["qwen4_mtp_mode"] == "on" {
                "mtp_on"
            } else {
                "mtp_auto"
            }),
            Some("off") => Some("off"),
            Some("auto") => Some("auto"),
            Some("mtp") => Some("mtp"),
            _ => None,
        };
        Self {
            family: selection.family.clone(),
            variant: selection.variant.clone(),
            requested_context: context,
            parallel: STRATA_PARALLEL,
            configured_kv,
            configured_ple,
            configured_drafting,
            configured_loop: profile["qwen4_loop"].is_string(),
            expert_budget: None,
            metal_expert_cache: None,
            metal_observed: None,
            configured_vision: profile["args"]
                .as_array()
                .is_some_and(|args| args.iter().any(|arg| arg == "--vision"))
                || profile["vision"].is_object(),
        }
    }
}

impl StrataRuntime {
    pub(crate) fn new(root: PathBuf) -> Self {
        let root = std::path::absolute(&root).unwrap_or(root);
        Self {
            root,
            experiment: None,
            reservation: Arc::default(),
            operation: Arc::new(Mutex::new(())),
            state: Arc::new(Mutex::new(RuntimeState::default())),
        }
    }

    pub(crate) async fn reserve(&self) -> anyhow::Result<tokio::sync::OwnedRwLockWriteGuard<()>> {
        let guard = self
            .reservation
            .clone()
            .try_write_owned()
            .map_err(|_| anyhow::anyhow!("Strata ocupado"))?;
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Strata ocupado"))?;
        anyhow::ensure!(
            self.status().await.base_url.is_none(),
            "Pare o modelo ativo antes de continuar."
        );
        Ok(guard)
    }

    pub(crate) async fn observation(&self) -> Option<(u32, PathBuf)> {
        let state = self.state.lock().await;
        let s = state.owned.as_ref()?;
        Some((s.child.id()?, s.log.clone()))
    }

    pub(crate) async fn status(&self) -> StrataStatus {
        let mut state = self.state.lock().await;
        Self::refresh(&mut state);
        let version = self.installed().then_some(RELEASE);
        let launch_profile = state.owned.as_ref().map(|s| {
            let mut profile = s.launch_profile.clone();
            if let (Some(obs), Some(rx)) = (&mut profile.metal_observed, &s.metal_monitor) {
                obs.update(&rx.borrow());
            }
            profile
        });
        let memory = launch_profile
            .as_ref()
            .and_then(|p| p.metal_observed.as_ref())
            .map(|m| m.state);
        let (phase, message) = match state.phase.as_ref() {
            Some(Phase::Installing) => ("installing", "Installing verified Strata Control".into()),
            Some(Phase::Starting) => ("starting", "Preparing the model and starting Strata".into()),
            Some(Phase::Stopping) => ("stopping", "Stopping the Strata process".into()),
            Some(Phase::Failed(message)) => ("failed", message.clone()),
            None if matches!(memory, Some("critical" | "degraded")) => (
                "ready",
                "Strata is running. A Metal or system memory threshold was exceeded. Defer additional loads.".into(),
            ),
            None if memory == Some("unverified") => (
                "ready",
                "Strata is running. Metal memory observations are incomplete.".into(),
            ),
            None if state.owned.is_some() => ("ready", "Strata is serving on loopback".into()),
            None if version.is_some() => ("stopped", "Strata Control is installed".into()),
            None => ("not_installed", "Strata Control is not installed".into()),
        };
        StrataStatus {
            phase,
            version,
            message,
            base_url: state.owned.as_ref().map(|server| server.base_url.clone()),
            model_id: state.owned.as_ref().map(|server| server.model_id.clone()),
            vision: state
                .owned
                .as_ref()
                .is_some_and(|server| server.launch_profile.configured_vision),
            context: state.owned.as_ref().and_then(|server| server.context),
            profile_prepare_duration_ms: state
                .owned
                .as_ref()
                .map(|server| server.profile_prepare_duration_ms),
            model_load_duration_ms: state
                .owned
                .as_ref()
                .map(|server| server.model_load_duration_ms),
            launch_profile,
            drafting_decision: state.owned.as_ref().map(|server| server.decision.clone()),
            engine_run: state
                .owned
                .as_ref()
                .and_then(|s| s.selection.as_ref())
                .map(|s| s.id.clone()),
            engine_fallback: state.owned.as_ref().and_then(|s| s.engine_fallback.clone()),
        }
    }

    pub(crate) async fn verified_status(&self) -> StrataStatus {
        let _operation = self.operation.lock().await;
        let mut status = self.status().await;
        if let (Some(decision), Ok((url, Some(key)))) =
            (&mut status.drafting_decision, self.connection().await)
        {
            let observed = strata_drafting::effective(&url, &key).await;
            let generation = observed.and_then(|(_, generation)| generation);
            if decision.engine_generation != generation {
                // A recycled Control engine has not proved the same allocations.
                // Keep VM readings, but never attribute the previous startup to it.
                if let Some(profile) = &mut status.launch_profile {
                    if let (Some(obs), Some(plan)) =
                        (&mut profile.metal_observed, &profile.metal_expert_cache)
                    {
                        obs.invalidate(plan);
                    }
                }
            }
            decision.effective = observed.map(|(mode, _)| mode);
            decision.engine_generation = generation;
        }
        status
    }

    pub(crate) async fn connection(&self) -> Result<(String, Option<String>), ProviderError> {
        let mut state = self.state.lock().await;
        Self::refresh(&mut state);
        let server = state
            .owned
            .as_ref()
            .ok_or_else(|| unavailable("The managed Strata server is stopped"))?;
        Ok((server.base_url.clone(), Some(server.key.clone())))
    }

    pub(crate) async fn connection_for(
        &self,
        model: &Path,
    ) -> Result<(String, String, Option<String>), ProviderError> {
        let model = model
            .canonicalize()
            .map_err(io_error("Resolve Strata model path"))?;
        let mut state = self.state.lock().await;
        Self::refresh(&mut state);
        let server = state
            .owned
            .as_ref()
            .filter(|server| server.model == model)
            .ok_or_else(|| {
                unavailable("Start this model in the managed Strata runtime before inference")
            })?;
        Ok((
            server.model_id.clone(),
            server.base_url.clone(),
            Some(server.key.clone()),
        ))
    }

    pub(crate) async fn active_reasoning_template(
        &self,
        artifact: &Path,
    ) -> Option<(String, String)> {
        let mut state = self.state.lock().await;
        Self::refresh(&mut state);
        let server = state
            .owned
            .as_ref()
            .filter(|server| server.model == artifact)?;
        Some((
            server.reasoning_template.clone()?,
            server.launch_profile.family.clone(),
        ))
    }

    async fn profile_reasoning_template(&self, profile: &Value) -> Option<String> {
        let tokenizer = Path::new(profile["tokenizer"].as_str()?);
        let candidate = tokenizer.join("chat_template.jinja");
        let path = confined_file(&self.root.join("data"), &candidate)?;
        let mut template = String::new();
        tokio::fs::File::open(path)
            .await
            .ok()?
            .take(MAX_REASONING_TEMPLATE + 1)
            .read_to_string(&mut template)
            .await
            .ok()?;
        (template.len() as u64 <= MAX_REASONING_TEMPLATE).then_some(template)
    }

    pub(crate) fn qwen4_template_path(&self, artifact: &Path) -> Option<PathBuf> {
        let pack = qwen4_native_pack(artifact)?;
        if artifact.file_stem()?.eq_ignore_ascii_case(pack) {
            let packs = self.root.join("data/packs");
            let installed = packs.join(pack).join("tokenizer");
            if installed.join("vocab.json").is_file() {
                if let Some(path) = confined_file(&packs, &installed.join("chat_template.jinja")) {
                    return Some(path);
                }
            }
        }

        // Control accepts the companion Qwen4 template only from its pinned tokenizer release.
        let model_dir = artifact.parent()?;
        [
            model_dir.join("tokenizer/chat_template.jinja"),
            model_dir.join("chat_template.jinja"),
        ]
        .iter()
        .filter_map(|candidate| confined_file(model_dir, candidate))
        .find(|path| {
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|file| file.take(11_898).read_to_end(&mut bytes))
                .is_ok_and(|size| size == 11_897)
                && format!("{:x}", Sha256::digest(bytes))
                    == "33d8fe1cbc49b3320af4afe54b00b9cb14dbf26745e2284fa601bbf46eb958e0"
        })
    }

    pub(crate) async fn install(&self) -> Result<StrataStatus, ProviderError> {
        let runtime = self.clone();
        tokio::spawn(async move { runtime.install_owned().await })
            .await
            .map_err(worker_error)?
    }

    async fn install_owned(&self) -> Result<StrataStatus, ProviderError> {
        let _available = self
            .reservation
            .try_read()
            .map_err(|_| unavailable("Engine build in progress"))?;
        let _operation = self.operation.lock().await;
        let token = self.begin_operation().await;
        let result = self.install_control(&token).await;
        self.end_operation(&token, result.as_ref().err()).await;
        result?;
        Ok(self.status().await)
    }

    pub(crate) async fn plan(&self, model: &Path, verify: bool) -> Result<Value, ProviderError> {
        let model = model
            .canonicalize()
            .map_err(io_error("Resolve Strata model path"))?;
        if let Some(variant) = kquant::variant(&model) {
            return kquant::scan(self, &model, variant, verify).await;
        }
        let output = self
            .command("strata.py", &self.root)?
            .args(["models", "import"])
            .arg(model)
            .args(["--plan", "--output", "json"])
            .output();
        let output = tokio::time::timeout(Duration::from_secs(45), output)
            .await
            .map_err(|_| ProviderError::Timeout { seconds: 45 })?
            .map_err(io_error("Inspect Strata model"))?;
        import_plan_output(&output)
    }

    pub(crate) fn vision_install_info(&self, model: &Path) -> Option<(u64, Option<u64>)> {
        release::control_asset()?;
        if kquant::variant(model).is_some() {
            kquant::projector(model.parent()?)?;
            return Some((0, None));
        }
        qwen4_native_pack(model)?;
        let managed = self.root.join("data/models/qwen4-35b-a3b");
        let bytes = if model
            .parent()
            .and_then(release::qwen4_vision_path)
            .is_some()
            || release::qwen4_vision_path(&managed).is_some()
        {
            0
        } else {
            release::QWEN4_VISION.bytes
        };
        let available = managed
            .ancestors()
            .find(|path| path.is_dir())
            .and_then(|path| fs2::available_space(path).ok());
        Some((bytes, available))
    }

    pub(crate) async fn start(
        &self,
        model: &Path,
        context: Option<u32>,
        drafting: Option<Drafting>,
        vision: bool,
    ) -> Result<StrataStatus, ProviderError> {
        if context.is_some_and(|n| !(DEFAULT_CONTEXT..=131_072).contains(&n)) {
            return Err(ProviderError::InvalidRequest {
                details: "Strata context must be between 4096 and 131072 tokens".into(),
            });
        }
        let model = model
            .canonicalize()
            .map_err(io_error("Resolve Strata model path"))?;
        let runtime = self.clone();
        tokio::spawn(async move { runtime.start_owned(model, context, drafting, vision).await })
            .await
            .map_err(worker_error)?
    }

    async fn start_owned(
        &self,
        model: PathBuf,
        context: Option<u32>,
        drafting: Option<Drafting>,
        vision: bool,
    ) -> Result<StrataStatus, ProviderError> {
        let _available = self
            .reservation
            .try_read()
            .map_err(|_| unavailable("Engine build in progress"))?;
        let _operation = self.operation.lock().await;
        let current = {
            let mut state = self.state.lock().await;
            Self::refresh(&mut state);
            if let Some(server) = &state.owned {
                if server.model != model {
                    return Err(unavailable(
                        "Stop the current Strata model before selecting another",
                    ));
                }
                if context.is_some_and(|context| context != server.requested_context) {
                    return Err(unavailable(
                        "Stop the current Strata model before changing its context",
                    ));
                }
                if drafting.is_some_and(|mode| mode != server.requested_drafting) {
                    return Err(unavailable(
                        "Stop the current Strata model before changing drafting",
                    ));
                }
                if !vision || server.launch_profile.configured_vision {
                    drop(state);
                    return Ok(self.status().await);
                }
                Some((server.requested_context, server.requested_drafting))
            } else {
                None
            }
        };
        let token = self.begin_operation().await;
        let result = async {
            if vision && self.vision_install_info(&model).is_none() {
                return Err(unavailable(
                    "This Strata artifact has no verified vision binding",
                ));
            }
            if self.experiment.is_some()
                && (!self.installed() || !release::feed_dir(&self.root).is_dir())
            {
                return Err(unavailable(
                    "Install Strata and prepare the model before building",
                ));
            }
            self.install_control(&token).await?;
            if vision && kquant::variant(&model).is_none() {
                self.state.lock().await.phase = Some(Phase::Installing);
                tokio::select! {
                    _ = token.cancelled() => return Err(cancelled()),
                    result = release::install_qwen4_vision(&self.root, &model) => result?,
                }
            }
            if current.is_some() {
                let server = self.state.lock().await.owned.take();
                if let Some(server) = server {
                    Self::unload(server).await?;
                }
            }
            let (context, drafting) = current.unwrap_or((
                context.unwrap_or(DEFAULT_CONTEXT),
                drafting.unwrap_or_default(),
            ));
            self.state.lock().await.phase = Some(Phase::Starting);
            let mut fallback=None;
            if self.experiment.is_none() && !vision && drafting==Drafting::Auto {
                match crate::engines::selected(&self.root,&model,context,&token).await {
                    Ok(Some(selection))=>{
                        let mut runtime=self.clone();
                        runtime.experiment=Some(selection.launch.clone());
                        // Fallback is possible only while starting, before any user request.
                        match Box::pin(runtime.start_server(model.clone(),context,drafting,false,&token)).await {
                            Ok(mut server) if server.decision.effective==Some(selection.drafting) && selection.loaded(&server.log, server.decision.fingerprint.as_deref()) => {
                                info!(run=%selection.id, "Approved Strata engine loaded");
                                server.selection=Some(selection);
                                return Ok(server);
                            }
                            Ok(server)=>Self::unload(server).await?,
                            Err(error)=>warn!(%error, "Specialized Strata startup failed"),
                        }
                        if token.is_cancelled(){return Err(cancelled())}
                        selection.quarantine();
                        fallback=Some("O motor não iniciou com o plano aprovado. O Strata original foi carregado.".into());
                    }
                    Err(error)=>{
                        warn!(%error,"Incompatible engine overlay");
                        fallback=Some("O motor está indisponível ou incompatível. O Strata original foi carregado.".into());
                    }
                    Ok(None)=>{}
                }
            }
            if token.is_cancelled(){return Err(cancelled())}
            let mut server=Box::pin(self.start_server(model, context, drafting, vision, &token)).await?;
            server.engine_fallback=server.engine_fallback.or(fallback);
            Ok(server)
        }
        .await;
        self.end_operation(&token, result.as_ref().err()).await;
        match result {
            Ok(server) => {
                let mut state = self.state.lock().await;
                state.owned = Some(server);
                state.phase = None;
            }
            Err(error) => return Err(error),
        }
        Ok(self.status().await)
    }

    pub(crate) async fn stop(&self) -> Result<StrataStatus, ProviderError> {
        let runtime = self.clone();
        tokio::spawn(async move { runtime.stop_owned().await })
            .await
            .map_err(worker_error)?
    }

    async fn stop_owned(&self) -> Result<StrataStatus, ProviderError> {
        let acquire = self.operation.lock();
        tokio::pin!(acquire);
        let _operation = loop {
            let active = self.state.lock().await.active.clone();
            if let Some(active) = active {
                active.cancel();
                break acquire.await;
            }
            tokio::select! {
                guard = &mut acquire => break guard,
                _ = tokio::time::sleep(Duration::from_millis(100)) => {},
            }
        };
        let server = {
            let mut state = self.state.lock().await;
            state.phase = Some(Phase::Stopping);
            state.owned.take()
        };
        let result = if let Some(server) = server {
            Self::unload(server).await
        } else {
            Ok(())
        };
        self.state.lock().await.phase = result
            .as_ref()
            .err()
            .map(|error| Phase::Failed(error.to_string()));
        result?;
        Ok(self.status().await)
    }

    async fn unload(mut server: OwnedServer) -> Result<(), ProviderError> {
        // Give the engine a chance to drain and release GPU memory before relaunching.
        if let Ok(client) = local_client() {
            let _ = client
                .post(format!("{}/v1/unload", server.base_url))
                .bearer_auth(&server.key)
                .json(&serde_json::json!({}))
                .send()
                .await;
        }
        stop_child(&mut server.child).await
    }

    fn refresh(state: &mut RuntimeState) {
        if let Some(server) = state.owned.as_mut() {
            let error = match server.child.try_wait() {
                Ok(Some(status)) => unavailable(format!("Strata exited ({status})")),
                Err(error) => unavailable(format!("Could not check Strata process: {error}")),
                Ok(None) => return,
            };
            if let Some(selection) = &server.selection {
                selection.quarantine();
            }
            state.owned = None;
            state.phase = Some(Phase::Failed(error.to_string()));
        }
    }

    fn control(&self) -> PathBuf {
        self.root.join(format!("control-{RELEASE}"))
    }

    fn installed(&self) -> bool {
        let control = self.control();
        release::control_asset().is_some_and(|asset| {
            std::fs::read_to_string(control.join(".verified-sha256"))
                .as_deref()
                .ok()
                == Some(asset.sha256)
                && release::verify_layout(&control).is_ok()
        })
    }

    async fn begin_operation(&self) -> CancellationToken {
        let token = CancellationToken::new();
        self.state.lock().await.active = Some(token.clone());
        token
    }

    async fn end_operation(&self, token: &CancellationToken, error: Option<&ProviderError>) {
        let mut state = self.state.lock().await;
        state.active = None;
        state.phase = if token.is_cancelled() || state.owned.is_some() {
            None
        } else {
            error.map(|error| Phase::Failed(error.to_string()))
        };
    }

    async fn install_control(&self, token: &CancellationToken) -> Result<(), ProviderError> {
        if self.installed() {
            return Ok(());
        }
        self.state.lock().await.phase = Some(Phase::Installing);
        let control = self.control();
        tokio::select! {
            _ = token.cancelled() => Err(cancelled()),
            result = release::install_control(&self.root, &control) => result,
        }
    }

    fn command(&self, script: &str, profile_dir: &Path) -> Result<Command, ProviderError> {
        if !self.installed() {
            return Err(unavailable("Install Strata Control to use this operation"));
        }
        let control = self.control();
        let mut command = Command::new(release::python_path(&control));
        command.args(["-E", "-s", "-u"]);
        command.args([
            "-P",
            "-c",
            include_str!("strata_runtime/control_launcher.py"),
        ]);
        command
            .arg(control.join(script))
            .current_dir(profile_dir)
            .kill_on_drop(true)
            .env_clear()
            .env("STRATA_INSTALL_DIR", profile_dir)
            .env("STRATA_HOME", &self.root)
            .env("STRATA_DATA_DIR", self.root.join("data"))
            // Control resolves the newest engine it finds. Never share components between releases.
            .env(
                "STRATA_COMPONENTS_DIR",
                self.root.join(format!("components-{RELEASE}")),
            )
            .env("STRATA_PROFILE_DIR", self.root.join("profiles"))
            .env("STRATA_RUNTIME_DIR", self.root.join("run"))
            .env("STRATA_STATE_DIR", self.root.join("state"))
            .env("STRATA_CONNECTION_DIR", self.root.join("connections"))
            .env("STRATA_CONTROL_INSTALL", "1")
            .env("STRATA_NEED_ENGINE", "1")
            .env("STRATA_UPDATE_FEED", release::feed_dir(&self.root))
            .env("MLX_STRATA_FEED_URL", release::feed_url())
            .env("HOME", &self.root)
            .env("USERPROFILE", &self.root)
            .env("APPDATA", self.root.join("config"))
            .env("LOCALAPPDATA", self.root.join("local"))
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("XDG_DATA_HOME", self.root.join("local"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .stdin(Stdio::null());
        for key in [
            "PATH",
            "SystemRoot",
            "WINDIR",
            "SystemDrive",
            "ComSpec",
            "TEMP",
            "TMP",
            "TMPDIR",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "CUDA_PATH",
            "LANG",
            "LC_ALL",
        ] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        if strata_drafting::pcie_fast_link() {
            command.env("STRATA_PCIE_FAST_LINK", "1");
        }
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        Ok(command)
    }

    async fn start_server(
        &self,
        model: PathBuf,
        context: u32,
        requested_drafting: Drafting,
        vision: bool,
        token: &CancellationToken,
    ) -> Result<OwnedServer, ProviderError> {
        let plan = tokio::select! {
            _ = token.cancelled() => return Err(cancelled()),
            result = self.plan(&model, true) => result?,
        };
        let selection = ImportModel::parse(&plan)?;
        let qwen4 = selection.family == "qwen4-35b-a3b";
        if !qwen4 && requested_drafting != Drafting::Auto {
            return Err(ProviderError::InvalidRequest {
                details: "Drafting selection requires Qwen4-35B-A3B".into(),
            });
        }
        tokio::select! {
            _ = token.cancelled() => return Err(cancelled()),
            result = release::install_feed(&self.root) => result?,
        }
        let text_profile = text_profile_dir(&self.root, &model, context, requested_drafting);
        let mut profile_dir = text_profile.clone().into_os_string();
        if vision {
            profile_dir.push("-vision");
        }
        let mut profile_dir = PathBuf::from(profile_dir);
        if self.experiment.is_none() {
            tokio::fs::create_dir_all(&profile_dir)
                .await
                .map_err(io_error("Create Strata profile folder"))?;
        }
        let directory =
            tempfile::tempdir_in(&self.root).map_err(io_error("Create Strata run folder"))?;
        let mut saved = None;
        let mut saved_cache = None;
        let mut transfer = None;
        let metal_gguf = cfg!(all(target_os = "macos", target_arch = "aarch64"))
            && model
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"));
        if qwen4 && (requested_drafting == Drafting::Auto || metal_gguf) {
            let previous_profile = profile_from_dir(&profile_dir).or_else(|error| {
                if vision && !portable::bound(&text_profile) {
                    profile_from_dir(&text_profile)
                } else {
                    Err(error)
                }
            });
            let mut local = if let Ok(path) = previous_profile {
                let bytes = tokio::fs::read(&path)
                    .await
                    .map_err(io_error("Read saved profile"))?;
                Some((path, bytes))
            } else {
                None
            };
            if let Some(files) = selection.kquant.as_ref().filter(|_| {
                requested_drafting == Drafting::Auto
                    && !vision
                    && (self.experiment.is_none() || portable::bound(&profile_dir))
            }) {
                match portable::prepare(
                    &profile_dir,
                    files,
                    context,
                    &mut local,
                    token,
                    portable::hardware(),
                )
                .await
                {
                    Ok(pending) if self.experiment.is_none() => transfer = pending,
                    Ok(_) => (),
                    Err(_) if token.is_cancelled() => return Err(cancelled()),
                    Err(error) => {
                        warn!(%error, "Ignoring incompatible Strata profile, using private setup");
                        local = None;
                        profile_dir = directory.path().join("prepare");
                        tokio::fs::create_dir(&profile_dir)
                            .await
                            .map_err(io_error("Create private profile"))?;
                    }
                }
            }
            if let Some((path, bytes)) = local {
                let previous: Value = serde_json::from_slice(&bytes)
                    .map_err(|_| unavailable("Invalid saved Strata profile"))?;
                if metal_gguf {
                    saved_cache = saved_metal_cache(&previous).map(str::to_owned);
                }
                if saved_cache.is_some()
                    || (requested_drafting == Drafting::Auto
                        && strata_drafting::manual_profile(&previous))
                {
                    // Setup rewrites its input. Preserve the original on disk.
                    profile_dir = directory.path().join("prepare");
                    tokio::fs::create_dir(&profile_dir)
                        .await
                        .map_err(io_error("Create temporary profile folder"))?;
                    let name = path
                        .file_name()
                        .ok_or_else(|| unavailable("Missing profile name"))?;
                    tokio::fs::write(profile_dir.join(name), bytes)
                        .await
                        .map_err(io_error("Copy saved profile"))?;
                    if requested_drafting == Drafting::Auto {
                        saved = Some(previous);
                    }
                }
            }
        }
        let prepare_started = Instant::now();
        if self.experiment.is_some() && saved.is_none() {
            profile_dir = directory.path().join("prepare");
            tokio::fs::create_dir_all(&profile_dir)
                .await
                .map_err(io_error("Create private profile"))?;
        }
        let prepared = self
            .prepare_profile(
                &selection,
                &profile_dir,
                context,
                requested_drafting,
                vision,
                token,
            )
            .await?;
        let profile_prepare_duration_ms = prepare_started.elapsed().as_millis() as u64;
        let mut config = tokio::fs::read(&prepared)
            .await
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default();
        let mut decision = Decision::default();
        if qwen4 {
            if !config.is_object() {
                return Err(unavailable("Invalid generated Strata profile"));
            }
            if let Some(pending) = &transfer {
                if !pending.check_backend(&config)? {
                    transfer = None;
                }
            }
            if let Some(previous) = &saved {
                strata_drafting::restore_preferences(previous, &mut config);
            }
            if let Some(value) = &saved_cache {
                restore_metal_cache(&mut config, value);
            }
            if let Some(trial) = &self.experiment {
                trial
                    .configure(&mut config)
                    .map_err(|e| unavailable(e.to_string()))?;
            }
            let launch = LaunchProfile::from_generated(&selection, context, &config);
            decision = tokio::select! {
                _ = token.cancelled() => return Err(cancelled()),
                result = strata_drafting::decide(&self.root, &model, &launch, &config, requested_drafting) =>
                    result.map_err(|details| ProviderError::InvalidRequest { details })?,
            };
        }
        let engine_log = prepared.with_extension("log");
        let reasoning_template = self.profile_reasoning_template(&config).await;
        let mut expert_budget: Option<ExpertBudget> = None;
        let mut first_spawn = None;
        loop {
            if token.is_cancelled() {
                return Err(cancelled());
            }
            let mut profile = prepared.clone();
            let mut generated = config.clone();
            if decision.source != "profile" {
                decision.mode.configure(&mut generated);
            }
            // Decide drafting first so a temporary budget cannot look like a manual
            // edit. Recompute on retries before we inject any benchmark user_args.
            let metal_cache = if qwen4 && cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                strata_metal::guard(&mut generated).map_err(|e| unavailable(format!("{e:#}")))?
            } else {
                None
            };
            let guarded = selection.guard_prefill(&mut generated)?;
            if guarded
                || self.experiment.is_some()
                || saved.is_some()
                || saved_cache.is_some()
                || decision.mode != Drafting::Auto
                || expert_budget.is_some()
                || metal_cache.is_some()
            {
                // Only the disposable copy is passed to serve. Keep Control's profile intact.
                if decision.source == "desktop_benchmark"
                    || (self.experiment.is_some() && requested_drafting != Drafting::Auto)
                {
                    strata_drafting::disable_lookup(&mut generated).map_err(unavailable)?;
                }
                if let Some(budget) = expert_budget {
                    budget.configure(&mut generated);
                }
                if let Some(launch) = &self.experiment {
                    launch
                        .prepare_session(&mut generated)
                        .map_err(|e| unavailable(e.to_string()))?;
                }
                profile = directory.path().join("drafting-profile.json");
                let bytes =
                    serde_json::to_vec(&generated).map_err(|e| unavailable(e.to_string()))?;
                tokio::fs::write(&profile, bytes)
                    .await
                    .map_err(io_error("Write Strata launch profile"))?;
            }
            let mut launch_profile = LaunchProfile::from_generated(&selection, context, &generated);
            launch_profile.expert_budget = expert_budget;
            launch_profile.metal_expert_cache = metal_cache;
            if vision && !launch_profile.configured_vision {
                return Err(unavailable(
                    "Strata Control did not enable the verified vision component",
                ));
            }
            let ready = directory
                .path()
                .join(if decision.source == "desktop_fallback" {
                    "ready-fallback.json"
                } else {
                    "ready.json"
                });
            let port = loopback_port()?;
            let base_url = format!("http://127.0.0.1:{port}");
            let key = uuid::Uuid::new_v4().simple().to_string();
            let mut serve = self.command("strata.py", directory.path())?;
            selection.preserve_ranking(&self.root, &mut serve);
            if let Some(trial) = &self.experiment {
                trial.environment(&mut serve);
            }
            serve
                .arg("serve")
                .arg("--profile")
                .arg(&profile)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "--parallel",
                    &STRATA_PARALLEL.to_string(),
                    "--max-queue",
                    "4",
                    "--queue-timeout",
                    "60",
                    "--offline",
                    "--shutdown-timeout",
                    "10",
                    "--output",
                    "jsonl",
                ])
                .arg("--ready-file")
                .arg(&ready)
                .env("STRATA_API_KEY", &key)
                .stdout(logfile(&directory.path().join("stdout.log"))?)
                .stderr(logfile(&directory.path().join("stderr.log"))?);
            let watch_pin = cfg!(windows) && launch_profile.can_limit_experts(&generated);
            let log_offset = if watch_pin || launch_profile.metal_expert_cache.is_some() {
                match std::fs::metadata(&engine_log) {
                    Ok(meta) if meta.is_file() => Some(meta.len()),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => Some(0),
                    _ => None,
                }
            } else {
                None
            };
            let serve_started = *first_spawn.get_or_insert_with(Instant::now);
            if token.is_cancelled() {
                return Err(cancelled());
            }
            let metal_monitor = launch_profile
                .metal_expert_cache
                .as_ref()
                .map(|_| metal::monitor())
                .transpose()
                .map_err(unavailable)?;
            if metal_monitor.is_some() {
                serve.env("STRATA_START_RETRIES", "0");
            }
            let mut child = serve.spawn().map_err(io_error("Start Strata server"))?;
            // Windows can exit the desktop before Tokio drops the Control process and its engine.
            #[cfg(windows)]
            let job = mlx_ollama_core::windows_job::attach_kill_on_close_job(&child)?;
            let observe_metal = || {
                let plan = launch_profile.metal_expert_cache.as_ref()?;
                let rx = metal_monitor.as_ref()?;
                let log = log_offset
                    .map(|offset| log_tail(&engine_log, offset, 128 * 1024))
                    .unwrap_or_default();
                Some(MetalObserved::read(&log, plan, &rx.borrow()))
            };
            let interrupted = || {
                let Some(observed) = observe_metal() else {
                    return unavailable("Strata Metal load deferred: startup monitor unavailable");
                };
                let message =
                    observed.startup_failure(context, serve_started.elapsed().as_millis());
                warn!(plan = ?launch_profile.metal_expert_cache, ?observed, %message);
                unavailable(message)
            };
            let ready_model = tokio::select! {
                biased;
                _ = token.cancelled() => {
                    if let Some(observed) = observe_metal() {
                        info!(context, ?observed, "Strata Metal startup canceled");
                    }
                    Err(cancelled())
                }
                _ = metal::startup_veto(metal_monitor.as_ref()) => {
                    let error = interrupted();
                    stop_child(&mut child).await?;
                    return Err(error);
                }
                result = wait_ready(&mut child, &ready, &base_url, &key) => result,
            };
            match ready_model {
                Ok((model_id, actual_context)) => {
                    let model_load_duration_ms = serve_started.elapsed().as_millis() as u64;
                    if vision {
                        if actual_context != Some(context) {
                            let _ = stop_child(&mut child).await;
                            return Err(unavailable(
                                "Strata did not confirm the requested vision context",
                            ));
                        }
                        let result = async {
                            let client = local_client()?;
                            let props =
                                model_properties(&client, &base_url, Some(&key), "/props").await?;
                            if !confirmed_visual_input(&client, &base_url, Some(&key), &props, true)
                                .await?
                            {
                                return Err(unavailable(
                                    "The loaded Strata engine cannot read images",
                                ));
                            }
                            Ok(())
                        }
                        .await;
                        if let Err(error) = result {
                            let _ = stop_child(&mut child).await;
                            return Err(log_error(
                                error,
                                &directory.path().join("stderr.log"),
                                &key,
                            ));
                        }
                    }
                    if qwen4 {
                        if let Some((mode, generation)) =
                            strata_drafting::effective(&base_url, &key).await
                        {
                            decision.effective = Some(mode);
                            decision.engine_generation = generation;
                        }
                        // Authentication and mode verification can outlive the ready signal.
                        if metal_monitor.as_ref().is_some_and(|rx| {
                            rx.has_changed().is_err() || !rx.borrow().startup_safe()
                        }) {
                            let error = interrupted();
                            stop_child(&mut child).await?;
                            return Err(error);
                        }
                        if let Err(message) = decision.verify(context, actual_context) {
                            stop_child(&mut child).await?;
                            if retry_original_drafting(&mut decision, self.experiment.is_some()) {
                                warn!(%message, "Retrying with the original Strata profile");
                                continue;
                            }
                            return Err(unavailable(message));
                        }
                    }
                    if let Some(observed) = observe_metal() {
                        if observed.state != "sampled" {
                            warn!(plan = ?launch_profile.metal_expert_cache, ?observed, "Check Strata Metal memory observations");
                        }
                        launch_profile.metal_observed = Some(observed);
                    }
                    if let Some(pending) = transfer {
                        if actual_context == Some(context)
                            && decision.source == "profile"
                            && decision.fingerprint.is_some()
                            && decision.effective == Some(decision.mode)
                            && !token.is_cancelled()
                        {
                            if let Err(error) = pending.publish() {
                                warn!(%error, "Could not save portable Strata preferences");
                            }
                        }
                    }
                    info!(%model_id, ?actual_context, ?launch_profile, profile_prepare_duration_ms,
                    serve_readiness_duration_ms = model_load_duration_ms, "Managed Strata is ready");
                    return Ok(OwnedServer {
                        child,
                        log: engine_log,
                        selection: None,
                        engine_fallback: (decision.source == "desktop_fallback").then(||
                            "O drafting calibrado falhou. O Strata iniciou com o perfil original.".into()
                        ),
                        #[cfg(windows)]
                        _job: job,
                        model,
                        model_id,
                        context: actual_context,
                        requested_context: context,
                        base_url,
                        key,
                        profile_prepare_duration_ms,
                        model_load_duration_ms,
                        launch_profile,
                        metal_monitor,
                        reasoning_template,
                        requested_drafting,
                        decision,
                        _directory: directory,
                    });
                }
                Err(error) => {
                    let exited = child
                        .try_wait()
                        .ok()
                        .flatten()
                        .is_some_and(|status| !status.success());
                    let stopped = stop_child(&mut child).await;
                    if token.is_cancelled() {
                        return Err(cancelled());
                    }
                    if retry_original_drafting(&mut decision, self.experiment.is_some()) {
                        stopped?;
                        warn!(%error, "Retrying with the original Strata profile");
                        continue;
                    }
                    if watch_pin
                        && exited
                        && !ready.exists()
                        && log_offset.is_some_and(|offset| pin_failure(&engine_log, offset))
                    {
                        let hardware = tokio::select! {
                            _ = token.cancelled() => return Err(cancelled()),
                            result = mlx_hardware_fit::detect_system(false) => result.ok(),
                        };
                        if let Some(budget) =
                            hardware.and_then(|h| ExpertBudget::for_host((h.ram_gb * 1024.) as u64))
                        {
                            warn!(%error, ?budget, context, "Strata failed to pin expert RAM. Retrying startup once with SSD-backed experts");
                            decision = decision
                                .with_expert_budget(&self.root, budget, &config)
                                .map_err(|details| ProviderError::InvalidRequest { details })?;
                            expert_budget = Some(budget);
                            continue;
                        }
                    }
                    warn!(%error, "Managed Strata failed to start");
                    let error = log_error(error, &directory.path().join("stderr.log"), &key);
                    return Err(if expert_budget.is_some() {
                        unavailable(format!("Strata could not pin expert RAM and the SSD-backed start also failed: {error}"))
                    } else {
                        error
                    });
                }
            }
        }
    }

    async fn prepare_profile(
        &self,
        selection: &ImportModel,
        dir: &Path,
        context: u32,
        drafting: Drafting,
        vision: bool,
        token: &CancellationToken,
    ) -> Result<PathBuf, ProviderError> {
        let log = dir.join("prepare.log");
        let stderr = dir.join("prepare.stderr.log");
        let mut command = self.command("setup.py", dir)?;
        selection.preserve_ranking(&self.root, &mut command);
        command
            .args([
                "--yes",
                "--no-start",
                "--no-browser",
                "--host",
                "127.0.0.1",
                "--context",
                &context.to_string(),
                "--vision",
                if vision { "yes" } else { "no" },
                "--family",
                &selection.family,
                "--model",
                &selection.variant,
            ])
            .arg("--data-dir")
            .arg(self.root.join("data"))
            .arg("--gguf-dir")
            .arg(engine_path(&selection.source))
            .arg("--feed")
            .arg(release::feed_dir(&self.root))
            .stdout(logfile(&log)?)
            .stderr(logfile(&stderr)?);
        if selection.custom {
            // A fixed label in a per-model folder cannot alter any other model's configuration.
            command.args(["--custom-label", "MLX Pilot"]);
        }
        if let Some(files) = &selection.kquant {
            files.configure(&mut command, vision)?;
        }
        command.args(selection.qwen4_setup_args(drafting));
        let mut child = command
            .spawn()
            .map_err(io_error("Prepare Strata profile"))?;
        #[cfg(windows)]
        let _job = mlx_ollama_core::windows_job::attach_kill_on_close_job(&child)?;
        let result = tokio::select! {
            _ = token.cancelled() => {
                let _ = stop_child(&mut child).await;
                return Err(cancelled());
            }
            result = tokio::time::timeout(PREPARE_TIMEOUT, child.wait()) => result,
        };
        match result {
            Ok(Ok(status)) if status.success() => {}
            Ok(Ok(status)) => {
                let error = log_error(
                    unavailable(format!("Strata preparation failed ({status})")),
                    &log,
                    "",
                );
                return Err(log_error(error, &stderr, ""));
            }
            Ok(Err(error)) => return Err(io_error("Wait for Strata preparation")(error)),
            Err(_) => {
                let _ = stop_child(&mut child).await;
                return Err(ProviderError::Timeout {
                    seconds: PREPARE_TIMEOUT.as_secs(),
                });
            }
        }
        profile_from_dir(dir)
    }
}

pub(crate) async fn model_properties(
    client: &Client,
    base: &str,
    key: Option<&str>,
    path: &str,
) -> Result<Value, ProviderError> {
    let mut req = client
        .get(format!("{base}{path}"))
        .header("Accept", "application/json");
    if let Some(key) = key {
        req = req.bearer_auth(key);
    }
    req.send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| unavailable(format!("Read Strata {path}: {error}")))?
        .json()
        .await
        .map_err(|error| unavailable(format!("Decode Strata {path}: {error}")))
}

pub(crate) async fn confirmed_visual_input(
    client: &Client,
    base: &str,
    key: Option<&str>,
    props: &Value,
    configured_vision: bool,
) -> Result<bool, ProviderError> {
    if props.pointer("/modalities/vision").and_then(Value::as_bool) == Some(true) {
        return Ok(true);
    }
    if !configured_vision {
        return Ok(false);
    }
    // Control v0.2.29 omits the native Qwen4 reader in /props. The actual
    // engine's INFO images=1 determines whether its serving path accepts pixels.
    let metrics = model_properties(client, base, key, "/metrics").await?;
    Ok(metrics.pointer("/engine/images").and_then(Value::as_u64) == Some(1))
}

pub(crate) fn engine_path(path: &Path) -> &Path {
    // The main engine appends "/index.txt", which Windows rejects on verbatim paths.
    #[cfg(windows)]
    if let Some(plain) = path
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .map(Path::new)
    {
        if plain.is_absolute() && plain.canonicalize().is_ok_and(|resolved| resolved == path) {
            return plain;
        }
    }
    path
}

fn confined_file(root: &Path, file: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let file = file.canonicalize().ok()?;
    (file.starts_with(root) && file.is_file()).then_some(file)
}

fn qwen4_native_pack(path: &Path) -> Option<&'static str> {
    if !path.extension()?.eq_ignore_ascii_case("strata") {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let (pack, manifest_sha256) = qwen4_manifest(size)?;
    let mut header = [0; 0x30];
    file.read_exact(&mut header).ok()?;
    if !header.starts_with(b"STRATA\0\x01") {
        return None;
    }
    let offset = u64::from_le_bytes(header[0x20..0x28].try_into().ok()?);
    let length = u64::from_le_bytes(header[0x28..0x30].try_into().ok()?);
    if length != 16_384 || offset != size - length {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut section = [0; 16_384];
    file.read_exact(&mut section).ok()?;
    (format!("{:x}", Sha256::digest(section)) == manifest_sha256).then_some(pack)
}

// Control installs v2 and v3 under the same names. Pin the 16 KiB section zero of each pack.
fn qwen4_manifest(size: u64) -> Option<(&'static str, &'static str)> {
    match size {
        11_489_329_152 => Some((
            "qwen4-35b-a3b-compact",
            "aec303b56a9ea64d004f1477b5e7cc375a9da188e30e49c31752ccbb1f09195f",
        )),
        15_262_613_504 => Some((
            "qwen4-35b-a3b-compact",
            "f2735dba0b018718148bebfa15b45c4a5704297e97a9eb14e495dcef9f2a9d6d",
        )),
        22_636_199_936 => Some((
            "qwen4-35b-a3b-balanced",
            "7bd3afe15bb34dd6caf7a586d622920f65267885c683034e9ba27708e1a56df0",
        )),
        24_869_666_816 => Some((
            "qwen4-35b-a3b-balanced",
            "4b91303ca2e1c3ede57d992f5d3277dfc5fb1eed1733a063676048bd0333fcf4",
        )),
        28_078_309_376 => Some((
            "qwen4-35b-a3b-ultra",
            "e3eed7a38a482fd58aab46c7f426f64ad7ab86093815a612c23a48e936067e18",
        )),
        _ => None,
    }
}

#[test]
fn qwen4_native_generations_share_the_profile_but_not_the_manifest() {
    for (tier, v2, v3) in [
        ("qwen4-35b-a3b-compact", 11_489_329_152, 15_262_613_504),
        ("qwen4-35b-a3b-balanced", 22_636_199_936, 24_869_666_816),
    ] {
        let (old_pack, old_manifest) = qwen4_manifest(v2).unwrap();
        let (new_pack, new_manifest) = qwen4_manifest(v3).unwrap();
        assert_eq!((old_pack, new_pack), (tier, tier));
        assert_ne!(old_manifest, new_manifest);
        assert!(qwen4_manifest(v3 - 1).is_none());
    }
}

struct ImportModel {
    family: String,
    variant: String,
    source: PathBuf,
    custom: bool,
    kquant: Option<kquant::Files>,
}

impl ImportModel {
    fn preserve_ranking(&self, root: &Path, command: &mut Command) {
        // Control 0.1.89 migrates a uniform STRP in both setup and serve.
        if WINDOWS_X64
            && self.family == "qwen4-35b-a3b"
            && self.variant == "GSQ-RCO-Q3_K"
            && (self.custom
                || self.source.join("expert-profile-40x256.bin").is_file()
                || root
                    .join(
                        "data/models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K/expert-profile-40x256.bin",
                    )
                    .is_file())
        {
            command.env("STRATA_QWEN4_STRP_PROFILE", "0");
        }
    }

    fn guard_prefill(&self, cfg: &mut Value) -> Result<bool, ProviderError> {
        // 0.1.89 faults on long Q3_K prefills in the layer-major CUDA path on Windows.
        if !cfg!(windows)
            || self.family != "qwen4-35b-a3b"
            || self.variant != "GSQ-RCO-Q3_K"
            || cfg["backend"].as_str().unwrap_or("cuda") != "cuda"
        {
            return Ok(false);
        }
        if !cfg["env"].is_null() && !cfg["env"].is_object() {
            return Err(unavailable("Invalid Strata profile environment"));
        }
        cfg["env"]["STRATA_PREFILL_LAYER_MAJOR"] = Value::from("0");
        Ok(true)
    }

    fn qwen4_setup_args(&self, drafting: Drafting) -> Vec<&'static str> {
        if self.family != "qwen4-35b-a3b" {
            return Vec::new();
        }
        // In local import mode Strata can use a compatible local sidecar, or continue without one.
        let mut args = vec!["--mtp", drafting.mtp_arg()];
        let model_dir = if self.source.is_dir() {
            self.source.as_path()
        } else {
            self.source.parent().unwrap_or(self.source.as_path())
        };
        if self.kquant.is_none() && model_dir.join("Qwen4-35B-A3B-PLE-Q4.gguf").is_file() {
            args.extend(["--ple", "q4"]);
        }
        args
    }

    fn parse(plan: &Value) -> Result<Self, ProviderError> {
        if plan["file_set_status"] != "plausible"
            || plan["candidate_selection"]["launch_only"] == true
        {
            let issues = plan["plain_issues"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .take(4)
                .collect::<Vec<_>>()
                .join(". ");
            return Err(ProviderError::InvalidRequest {
                details: if issues.is_empty() {
                    "Strata could not prepare this model".into()
                } else {
                    issues
                },
            });
        }
        let candidate = &plan["candidate_selection"];
        let custom = candidate["custom"].as_bool().unwrap_or(false);
        let source = if custom || plan["file_kind"] == "strata" {
            &plan["files"][0]["path"]
        } else {
            &plan["model_dir"]
        };
        Ok(Self {
            family: selection_token(&candidate["family"])?,
            variant: selection_token(&candidate["model"])?,
            kquant: plan
                .get("kquant")
                .map(|files| serde_json::from_value(files.clone()))
                .transpose()
                .map_err(|_| unavailable("Invalid Qwen4 GGUF file selection"))?,
            source: source
                .as_str()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .ok_or_else(|| {
                    unavailable("Strata model plan does not contain an absolute source path")
                })?,
            custom,
        })
    }
}

fn selection_token(value: &Value) -> Result<String, ProviderError> {
    value
        .as_str()
        .filter(|token| {
            token.len() <= 80
                && token
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        })
        .map(str::to_owned)
        .ok_or_else(|| unavailable("Strata returned an unsupported model selection"))
}

fn import_plan_output(output: &Output) -> Result<Value, ProviderError> {
    // The CLI also reports planned refusals in JSON with a nonzero exit.
    let mut result: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| command_error("inspect the model", output))?;
    if result["schema_version"] == 1 && result["plan"].is_object() {
        return Ok(result["plan"].take());
    }
    if let Some(message) = result.pointer("/error/message").and_then(Value::as_str) {
        return Err(ProviderError::InvalidRequest {
            details: message.to_string(),
        });
    }
    Err(unavailable(
        "Strata returned an unsupported import plan schema",
    ))
}

// Control captures edits relative to args_written. Generated numeric budgets and
// older GGUF profiles without that stamp would otherwise be reset to auto by setup.
fn saved_metal_cache(cfg: &Value) -> Option<&str> {
    if cfg["backend"] != "metal" {
        return None;
    }
    let args = cfg["args"].as_array()?;
    let mut matches = args.windows(2).filter(|p| p[0] == "--expert-cache");
    let value = matches.next()?[1].as_str()?;
    (matches.next().is_none() && value.parse::<u32>().is_ok()).then_some(value)
}

fn restore_metal_cache(cfg: &mut Value, value: &str) {
    if cfg["backend"] != "metal"
        || cfg["user_args"].as_array().is_some_and(|args| {
            args.iter()
                .any(|a| a.as_str().is_some_and(|s| s.starts_with("--expert-cache")))
        })
    {
        return;
    }
    if let Some(args) = cfg["args"].as_array_mut() {
        if let Some(i) = args
            .windows(2)
            .position(|p| p[0] == "--expert-cache" && p[1] == "auto")
        {
            args[i + 1] = Value::String(value.to_owned());
        }
    }
}

fn profile_from_dir(dir: &Path) -> Result<PathBuf, ProviderError> {
    let mut profiles = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io_error("Find the Strata profile"))? {
        let entry = entry.map_err(io_error("Read Strata profile entry"))?;
        if entry
            .file_type()
            .map_err(io_error("Inspect the Strata profile"))?
            .is_file()
            && entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("strata-") && name.ends_with(".json"))
        {
            profiles.push(entry.path());
        }
    }
    if profiles.len() != 1 {
        return Err(unavailable(
            "Strata did not generate exactly one run profile",
        ));
    }
    Ok(profiles.remove(0))
}

fn loopback_port() -> Result<u16, ProviderError> {
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(io_error("Reserve a loopback port for Strata"))?;
    Ok(socket
        .local_addr()
        .map_err(io_error("Read the Strata port"))?
        .port())
}

fn retry_original_drafting(decision: &mut Decision, experiment: bool) -> bool {
    if experiment || decision.source != "desktop_benchmark" {
        return false;
    }
    decision.source = "desktop_fallback";
    decision.mode = Drafting::Auto;
    decision.effective = None;
    decision.engine_generation = None;
    true
}

async fn wait_ready(
    child: &mut Child,
    ready: &Path,
    base_url: &str,
    key: &str,
) -> Result<(String, Option<u32>), ProviderError> {
    let client = local_client()?;
    let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
    while tokio::time::Instant::now() < deadline {
        if let Some(status) = child
            .try_wait()
            .map_err(io_error("Check the Strata child"))?
        {
            return Err(unavailable(format!(
                "Strata exited before it became ready ({status})"
            )));
        }
        if ready.is_file() {
            if let Ok(response) = client
                .get(format!("{base_url}/v1/models"))
                .bearer_auth(key)
                .send()
                .await
            {
                if let Ok(response) = response.error_for_status() {
                    if let Ok(models) = response.json::<Value>().await {
                        let row = &models["data"][0];
                        if let Some(model) = row["id"].as_str().filter(|id| !id.trim().is_empty()) {
                            let context = row["context_length"]
                                .as_u64()
                                .and_then(|length| u32::try_from(length).ok())
                                .filter(|length| *length > 0);
                            return Ok((model.to_owned(), context));
                        }
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(750)).await;
    }
    Err(ProviderError::Timeout {
        seconds: READY_TIMEOUT.as_secs(),
    })
}

async fn stop_child(child: &mut Child) -> Result<(), ProviderError> {
    if let Some(pid) = child.id() {
        #[cfg(unix)]
        {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
            if let Ok(result) = tokio::time::timeout(Duration::from_secs(14), child.wait()).await {
                return result.map(|_| ()).map_err(io_error("Reap Strata"));
            }
        }
        #[cfg(windows)]
        {
            if let Some(system_root) = std::env::var_os("SystemRoot") {
                let taskkill = PathBuf::from(system_root).join("System32/taskkill.exe");
                let killed = Command::new(taskkill)
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(0x0800_0000)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
                if killed.is_ok_and(|status| status.success()) {
                    return child
                        .wait()
                        .await
                        .map(|_| ())
                        .map_err(io_error("Reap Strata"));
                }
            }
        }
        child.kill().await.map_err(io_error("Terminate Strata"))?;
    }
    child
        .wait()
        .await
        .map(|_| ())
        .map_err(io_error("Reap Strata"))
}

fn local_client() -> Result<Client, ProviderError> {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| unavailable(format!("Configure Strata HTTP client: {e}")))
}

fn logfile(path: &Path) -> Result<Stdio, ProviderError> {
    std::fs::File::create(path)
        .map(Stdio::from)
        .map_err(io_error("Open Strata log file"))
}

fn pin_failure(path: &Path, offset: u64) -> bool {
    log_tail(path, offset, 8192)
        .lines()
        .any(|line| line.starts_with("elastic experts: the driver could not pin RAM for "))
}

fn log_tail(path: &Path, offset: u64, limit: u64) -> String {
    (|| -> io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(limit).max(offset)))?;
        let mut buf = Vec::new();
        file.take(limit).read_to_end(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).trim().to_owned())
    })()
    .unwrap_or_default()
}

fn log_error(error: ProviderError, path: &Path, key: &str) -> ProviderError {
    let snippet = log_tail(path, 0, 2048);
    if snippet.is_empty() {
        error
    } else {
        let data = if key.is_empty() {
            snippet
        } else {
            snippet.replace(key, "[redacted]")
        };
        unavailable(format!("{error}: {data}"))
    }
}

fn command_error(step: &str, output: &Output) -> ProviderError {
    let log = String::from_utf8_lossy(&output.stderr);
    let last = log
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    unavailable(format!(
        "Strata could not {step} ({}): {}",
        output.status,
        last.chars().take(500).collect::<String>()
    ))
}

fn io_error(context: &'static str) -> impl FnOnce(io::Error) -> ProviderError {
    move |source| ProviderError::Io {
        context: context.into(),
        source,
    }
}

fn unavailable(details: impl Into<String>) -> ProviderError {
    ProviderError::Unavailable {
        details: details.into(),
    }
}

fn cancelled() -> ProviderError {
    unavailable("Strata operation canceled")
}

fn worker_error(error: tokio::task::JoinError) -> ProviderError {
    unavailable(format!("Managed Strata worker ended: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_q3_ranking_is_preserved_without_changing_new_installs() {
        let root = tempfile::tempdir().unwrap();
        let model = ImportModel {
            family: "qwen4-35b-a3b".into(),
            variant: "GSQ-RCO-Q3_K".into(),
            source: root.path().join("model"),
            custom: false,
            kquant: None,
        };
        let protected = |m: &ImportModel| {
            let mut command = Command::new("python");
            m.preserve_ranking(root.path(), &mut command);
            command.as_std().get_envs().any(|(key, value)| {
                key == "STRATA_QWEN4_STRP_PROFILE" && value == Some(std::ffi::OsStr::new("0"))
            })
        };
        assert!(!protected(&model));
        std::fs::create_dir(&model.source).unwrap();
        std::fs::write(model.source.join("expert-profile-40x256.bin"), "beside").unwrap();
        assert_eq!(protected(&model), WINDOWS_X64);
        let model = ImportModel {
            source: root.path().join("another"),
            ..model
        };
        let path = root
            .path()
            .join("data/models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("expert-profile-40x256.bin"), "existing").unwrap();
        assert_eq!(protected(&model), WINDOWS_X64);
        assert!(!protected(&ImportModel {
            variant: "Compact".into(),
            ..model
        }));
    }

    #[test]
    fn layer_major_workaround_only_applies_to_windows_cuda_q3_k() {
        let mut model = ImportModel {
            family: "qwen4-35b-a3b".into(),
            variant: "GSQ-RCO-Q3_K".into(),
            source: PathBuf::new(),
            custom: false,
            kquant: None,
        };
        let disabled = |model: &ImportModel, backend: &str| {
            let mut cfg = json!({"backend":backend, "env":{"KEEP":"1"}});
            let applied = model.guard_prefill(&mut cfg).unwrap();
            assert_eq!(cfg["env"]["STRATA_PREFILL_LAYER_MAJOR"] == "0", applied);
            assert_eq!(cfg["env"]["KEEP"], "1");
            applied
        };
        assert_eq!(disabled(&model, "cuda"), cfg!(windows));
        assert_eq!(
            model.guard_prefill(&mut json!({"env": []})).is_err(),
            cfg!(windows)
        );
        assert!(!disabled(&model, "hip"));
        model.variant = "GSQ-RCO-Q3_K_XL".into();
        assert!(!disabled(&model, "cuda"));
        model.variant = "Compact".into();
        assert!(!disabled(&model, "cuda"));
    }

    #[test]
    fn drafting_retry_is_single_use_and_excludes_experiments_and_manual_choices() {
        let mut decision = Decision {
            source: "desktop_benchmark",
            mode: Drafting::Dflash2,
            effective: Some(Drafting::Off),
            engine_generation: Some(2),
            ..Decision::default()
        };
        assert!(!retry_original_drafting(&mut decision, true));
        assert!(retry_original_drafting(&mut decision, false));
        assert_eq!(decision.mode, Drafting::Auto);
        assert_eq!(
            (decision.effective, decision.engine_generation),
            (None, None)
        );
        assert!(!retry_original_drafting(&mut decision, false));
        for mode in ["manual", "manual_override", "profile", "benchmark"] {
            decision.source = mode;
            assert!(!retry_original_drafting(&mut decision, false));
        }
    }

    #[tokio::test]
    async fn reasoning_template_matches_the_loaded_profile_path() {
        let state = tempfile::tempdir().unwrap();
        let pack = state.path().join("data/packs/variant/tokenizer");
        let outside = state.path().join("outside");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(pack.join("chat_template.jinja"), "variant template").unwrap();
        std::fs::write(outside.join("chat_template.jinja"), "unrelated template").unwrap();
        let runtime = StrataRuntime::new(state.path().into());
        let template = runtime
            .profile_reasoning_template(&json!({ "tokenizer": pack }))
            .await;
        assert_eq!(template.as_deref(), Some("variant template"));
        assert!(runtime
            .profile_reasoning_template(&json!({ "tokenizer": outside }))
            .await
            .is_none());
        assert!(runtime
            .profile_reasoning_template(&Value::Null)
            .await
            .is_none());
    }

    #[test]
    #[cfg(windows)]
    fn engine_can_append_a_forward_slash_to_the_validated_pack_path() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("index.txt");
        std::fs::write(&file, []).unwrap();
        let canonical = dir.path().canonicalize().unwrap();
        let joined = format!("{}/index.txt", engine_path(&canonical).display());
        assert_eq!(
            Path::new(&joined).canonicalize().unwrap(),
            file.canonicalize().unwrap()
        );
    }

    #[test]
    fn upstream_candidate_selects_the_existing_native_pack() {
        let source = std::path::absolute("existing/weights.strata").unwrap();
        let plan = json!({
            "file_set_status": "plausible",
            "file_kind": "strata",
            "candidate_selection": {"family": "qwen4-35b-a3b", "model": "Compact", "custom": false},
            "files": [{"path": source}],
        });
        let selected = ImportModel::parse(&plan).unwrap();
        assert_eq!(selected.source, source);
        assert_eq!(selected.variant, "Compact");
        let mut unsafe_plan = plan;
        unsafe_plan["candidate_selection"]["model"] = json!("--build");
        assert!(ImportModel::parse(&unsafe_plan).is_err());
        unsafe_plan["candidate_selection"]["launch_only"] = json!(true);
        assert!(ImportModel::parse(&unsafe_plan).is_err());
    }

    #[test]
    fn qwen4_profile_defers_drafting_to_strata_and_keeps_the_existing_ple() {
        let dir = tempfile::tempdir().unwrap();
        let mut model = ImportModel {
            family: "qwen4-35b-a3b".into(),
            variant: "Compact".into(),
            source: dir.path().join("fixture.strata"),
            custom: false,
            kquant: None,
        };
        assert_eq!(model.qwen4_setup_args(Drafting::Auto), ["--mtp", "auto"]);
        for (file, expected) in [
            ("Qwen4-35B-A3B-ngram-Q8_0.gguf", "q8"),
            ("Qwen4-35B-A3B-ngram-BF16.gguf", "bf16"),
        ] {
            let profile = json!({"args":["--ple-gguf",format!("models/{file}")]});
            assert_eq!(
                LaunchProfile::from_generated(&model, 8192, &profile).configured_ple,
                Some(expected)
            );
        }
        std::fs::write(dir.path().join("Qwen4-35B-A3B-PLE-Q4.gguf"), []).unwrap();
        assert_eq!(
            model.qwen4_setup_args(Drafting::Auto),
            ["--mtp", "auto", "--ple", "q4"]
        );
        assert_eq!(
            LaunchProfile::from_generated(&model, 8192, &json!({"backend":"metal"})).configured_kv,
            Some("int8")
        );
        for (mode, arg) in [
            (Drafting::Off, "off"),
            (Drafting::Mtp, "on"),
            (Drafting::Dflash2, "auto"),
        ] {
            assert_eq!(model.qwen4_setup_args(mode)[1], arg);
        }
        model.family = "inkling-2-mini".into();
        assert!(model.qwen4_setup_args(Drafting::Auto).is_empty());
    }

    #[test]
    fn pin_failure_ignores_old_logs_and_nonfatal_shrinks() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("strata-compact.log");
        let fatal =
            "elastic experts: the driver could not pin RAM for the ring of the SSD tier (1616 MiB)";
        assert!(!pin_failure(&log, 0));
        std::fs::write(&log, format!("{fatal}\n")).unwrap();
        let offset = log.metadata().unwrap().len();
        let other = "q4lite tier: pinning 1364 MiB of RAM failed for the RAM tier\nEngineDied";
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(file, "{other}").unwrap();
        assert!(!pin_failure(&log, offset));
        writeln!(file, "{fatal}\r\nmodel Qwen4").unwrap();
        assert!(pin_failure(&log, offset));
    }

    #[test]
    fn expert_budget_is_one_shot_and_preserves_manual_memory_settings() {
        let model = ImportModel {
            family: "qwen4-35b-a3b".into(),
            variant: "Compact".into(),
            source: PathBuf::new(),
            custom: false,
            kquant: None,
        };
        let cfg = json!({
            "exe":"component:strata-q4-lite/strata-q4-lite",
            "args":["--max-ctx", "8192", "--vision", "visual.strata", "--kv", "int8"],
            "drafting":"off"
        });
        let mut launch = LaunchProfile::from_generated(&model, 8192, &cfg);
        assert!(launch.can_limit_experts(&cfg));
        for (key, value) in [
            ("user_args", json!(["--ram-reserve-mib", "20000"])),
            (
                "args",
                json!(["--vision", "visual.strata", "--vram-budget=6"]),
            ),
            ("args", json!(["--vram-reserve", "2048"])),
            ("backend", json!("metal")),
            ("memory_guard", json!(false)),
            ("exe", json!("other")),
        ] {
            let mut manual = cfg.clone();
            manual[key] = value;
            assert!(!launch.can_limit_experts(&manual));
        }
        launch.configured_vision = false;
        assert!(!launch.can_limit_experts(&cfg));
        launch.configured_vision = true;
        assert!(ExpertBudget::for_host(2048).is_none());
        let budget = ExpertBudget::for_host(32649).unwrap();
        launch.expert_budget = Some(budget);
        assert!(!launch.can_limit_experts(&cfg));
        let mut copy = cfg.clone();
        budget.configure(&mut copy);
        assert_eq!(
            copy["user_args"],
            json!(["--vram-budget", "3.5", "--ram-reserve-mib", "30601"])
        );
        assert_eq!(copy["args"], cfg["args"]);
        assert_eq!(copy["drafting"], cfg["drafting"]);
        assert!(cfg.get("user_args").is_none());
    }

    #[test]
    fn metal_legacy_budget_survives_setup_without_replacing_a_newer_control_edit() {
        let original = json!({"backend":"metal","args":["--expert-cache","137","--pack","old"]});
        let value = saved_metal_cache(&original).unwrap();
        let mut generated =
            json!({"backend":"metal","args":["--pack","fresh","--expert-cache","auto"]});
        restore_metal_cache(&mut generated, value);
        assert_eq!(
            generated["args"],
            json!(["--pack", "fresh", "--expert-cache", "137"])
        );
        assert!(saved_metal_cache(&json!({"backend":"cuda","args":original["args"]})).is_none());
        assert!(
            saved_metal_cache(&json!({"backend":"metal","args":["--expert-cache","auto"]}))
                .is_none()
        );
        let saved = json!({"backend":"metal","args":["--expert-cache","93"], "user_args":["--expert-cache","137"], "args_written":["--expert-cache","137"]});
        let mut refreshed = json!({"backend":"metal","args":["--expert-cache","93"], "user_args":["--expert-cache","93"], "args_written":["--expert-cache","93"]});
        strata_drafting::restore_preferences(&saved, &mut refreshed);
        restore_metal_cache(&mut refreshed, value);
        assert_eq!(refreshed["user_args"], json!(["--expert-cache", "93"]));
        assert_eq!(refreshed["args"], json!(["--expert-cache", "93"]));
    }

    #[test]
    fn readiness_profile_reports_configured_choices_without_paths_or_keys() {
        let model = ImportModel {
            family: "qwen4-35b-a3b".into(),
            variant: "Compact".into(),
            source: PathBuf::new(),
            custom: false,
            kquant: None,
        };
        let profile = json!({
            "args": ["--ple-gguf", "C:\\private\\Qwen4-35B-A3B-PLE-Q4.gguf", "--kv", "int8"],
            "drafting": "off",
            "qwen4_mtp": "C:\\private\\Qwen4-35B-A3B-MTP.strata",
            "qwen4_mtp_mode": "auto",
            "api_key": "never-report-this",
            "env": {"PRIVATE_KEY": "never-report-this"},
        });
        let report =
            serde_json::to_value(LaunchProfile::from_generated(&model, 4096, &profile)).unwrap();
        assert_eq!(report["configured_kv"], "int8");
        assert_eq!(report["configured_ple"], "q4");
        assert_eq!(report["configured_drafting"], "mtp_auto");
        assert_eq!(report["parallel"], 1);
        let serialized = report.to_string();
        assert!(!serialized.contains("private"));
        assert!(!serialized.contains("never-report-this"));
    }

    #[tokio::test]
    async fn stopping_cancels_preparation_before_waiting_for_the_operation() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = StrataRuntime::new(dir.path().to_owned());
        let operation = runtime.operation.lock().await;
        let token = runtime.begin_operation().await;
        let stopper = runtime.clone();
        let stop = tokio::spawn(async move { stopper.stop().await });
        tokio::time::timeout(Duration::from_secs(2), token.cancelled())
            .await
            .unwrap();
        runtime.end_operation(&token, None).await;
        drop(operation);
        assert_eq!(stop.await.unwrap().unwrap().phase, "not_installed");
    }

    #[tokio::test]
    async fn unsupported_context_and_inactive_model_never_start_the_engine() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = StrataRuntime::new(dir.path().to_owned());
        let pack = dir.path().join("fixture.strata");
        std::fs::write(&pack, b"pack").unwrap();
        assert!(matches!(
            runtime.start(&pack, Some(1), None, false).await,
            Err(ProviderError::InvalidRequest { .. })
        ));
        assert!(runtime.connection_for(&pack).await.is_err());
        assert_eq!(runtime.status().await.phase, "not_installed");
    }
}
