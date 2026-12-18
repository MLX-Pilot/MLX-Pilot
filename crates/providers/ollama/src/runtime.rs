use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fs2::FileExt;
use futures_util::{stream, StreamExt};
#[cfg(windows)]
use mlx_ollama_core::windows_job::attach_kill_on_close_job;
use mlx_ollama_core::ProviderError;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, RwLock};
use tokio::time::sleep;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{silence_console, OllamaModel, OllamaReasoning, OllamaShowResponse};

mod amx;
mod archive;
mod download;

pub const MANAGED_OLLAMA_VERSION: &str = "0.30.7";
const MIN_OLLAMA_VERSION: &str = "0.30.0";
const MAX_OLLAMA_VERSION_EXCLUSIVE: &str = "0.31.0";
const DEFAULT_MANAGED_URL: &str = "http://127.0.0.1:11438";
const SHOW_RESPONSE_LIMIT: usize = 2 * 1024 * 1024;
const SHOW_RESPONSE_TIMEOUT: Duration = Duration::from_secs(2);
const SHOW_CATALOGUE_BUDGET: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimePhase {
    Idle,
    InstallRequired,
    Checking,
    Downloading,
    Installing,
    Updating,
    Starting,
    Validating,
    Ready,
    Degraded,
    Failed,
    Cancelled,
}

impl RuntimePhase {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::InstallRequired
                | Self::Ready
                | Self::Degraded
                | Self::Failed
                | Self::Cancelled
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuStatus {
    pub expected: bool,
    pub detected: bool,
    pub name: Option<String>,
    pub vram_bytes: Option<u64>,
    pub backend: Option<String>,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaRuntimeStatus {
    pub provider: String,
    pub phase: RuntimePhase,
    pub step: String,
    pub message: String,
    pub progress_percent: Option<f64>,
    pub bytes_downloaded: u64,
    pub bytes_total: Option<u64>,
    pub bytes_per_second: Option<u64>,
    pub can_cancel: bool,
    pub provider_ready: bool,
    pub operation_id: Option<String>,
    pub executable_path: Option<String>,
    pub installed_version: Option<String>,
    pub required_version: String,
    #[serde(default)]
    pub install_path: Option<String>,
    #[serde(default)]
    pub install_size_bytes: Option<u64>,
    pub compatible_range: String,
    pub pid: Option<u32>,
    pub process_origin: String,
    pub external_server_detected: bool,
    pub external_server_version: Option<String>,
    pub external_server_pid: Option<u32>,
    #[serde(default)]
    pub system_executable_path: Option<String>,
    #[serde(default)]
    pub system_client_version: Option<String>,
    #[serde(default)]
    pub system_payload_valid: Option<bool>,
    pub gpu: GpuStatus,
    pub selected_model: Option<String>,
    pub model_available: Option<bool>,
    /// A load/warmup succeeded for selected_model in the current serving runtime.
    /// Not a guarantee of future inference, or proof that a token was generated.
    #[serde(default)]
    pub model_warmup_succeeded: bool,
    pub recovery_attempted: bool,
    pub error: Option<String>,
    pub log_path: Option<String>,
    pub updated_at_epoch_ms: u128,
}

impl Default for OllamaRuntimeStatus {
    fn default() -> Self {
        Self {
            provider: "ollama".to_string(),
            phase: RuntimePhase::Idle,
            step: "idle".into(),
            message: "Ollama sob demanda".into(),
            install_path: None,
            install_size_bytes: None,
            progress_percent: None,
            bytes_downloaded: 0,
            bytes_total: None,
            bytes_per_second: None,
            can_cancel: false,
            provider_ready: false,
            operation_id: None,
            executable_path: None,
            installed_version: None,
            required_version: MANAGED_OLLAMA_VERSION.to_string(),
            compatible_range: format!(">={MIN_OLLAMA_VERSION}, <{MAX_OLLAMA_VERSION_EXCLUSIVE}"),
            pid: None,
            process_origin: "none".to_string(),
            external_server_detected: false,
            external_server_version: None,
            external_server_pid: None,
            system_executable_path: None,
            system_client_version: None,
            system_payload_valid: None,
            gpu: GpuStatus::default(),
            selected_model: None,
            model_available: None,
            model_warmup_succeeded: false,
            recovery_attempted: false,
            error: None,
            log_path: None,
            updated_at_epoch_ms: epoch_ms(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveRuntimeManifest {
    schema_version: u32,
    version: String,
    executable_relative_path: String,
    executable_sha256: String,
    source_url: String,
    installed_at_epoch_ms: u128,
    validated_at_epoch_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProcessMarker {
    pid: u32,
    executable_path: String,
    base_url: String,
    owner_pid: u32,
    started_at_epoch_ms: u128,
}

#[derive(Debug)]
struct ManagedProcess {
    child: Child,
    executable: PathBuf,
    #[cfg(windows)]
    _job: Option<std::os::windows::io::OwnedHandle>,
}

#[derive(Debug, Clone)]
pub struct OllamaRuntimeConfig {
    pub root: PathBuf,
    pub base_url: String,
    pub models_dir: PathBuf,
    pub startup_timeout: Duration,
    pub auto_install: bool,
    pub auto_start: bool,
}

impl OllamaRuntimeConfig {
    pub fn from_provider(
        base_url: String,
        startup_timeout: Duration,
        auto_install: bool,
        auto_start: bool,
    ) -> Self {
        let root = runtime_root();
        let explicit_start = std::env::var("APP_OLLAMA_AUTO_START").is_ok_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        });
        let auto_start = auto_start && managed_endpoint(&base_url, explicit_start);
        let models_dir = std::env::var("OLLAMA_MODELS")
            .ok()
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| root.join("models"));
        Self {
            root,
            base_url: if base_url.trim().is_empty() {
                DEFAULT_MANAGED_URL.to_string()
            } else {
                base_url
            },
            models_dir,
            startup_timeout,
            auto_install,
            auto_start,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OllamaRuntime {
    cfg: OllamaRuntimeConfig,
    client: reqwest::Client,
    status: Arc<RwLock<OllamaRuntimeStatus>>,
    catalogue: Arc<RwLock<OllamaCatalogue>>,
    operation_lock: Arc<Mutex<()>>,
    cancel: Arc<AtomicBool>,
    process: Arc<Mutex<Option<ManagedProcess>>>,
}

#[derive(Debug, Default)]
struct OllamaCatalogue {
    version: String,
    models: Vec<OllamaModel>,
}

impl OllamaRuntime {
    pub fn new(cfg: OllamaRuntimeConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(runtime_http_timeout(cfg.startup_timeout))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            cfg,
            client,
            status: Arc::new(RwLock::new(OllamaRuntimeStatus::default())),
            catalogue: Arc::default(),
            operation_lock: Arc::new(Mutex::new(())),
            cancel: Arc::new(AtomicBool::new(false)),
            process: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn status(&self) -> OllamaRuntimeStatus {
        self.status.read().await.clone()
    }

    /// A failed real inference invalidates the warmup cache, not API readiness.
    /// Never replays a request; the next caller must validate the model again.
    pub(crate) async fn record_chat_failure(&self, model: &str, code: StatusCode) {
        self.update_status(|status| {
            if status.selected_model.as_deref() == Some(model) && status.model_warmup_succeeded {
                status.model_warmup_succeeded = false;
                status.phase = RuntimePhase::Degraded;
                status.step = "model_inference_failed".into();
                status.message = "Falha na inferencia do modelo".into();
                status.error = Some(format!(
                    "Ollama /api/chat falhou para '{model}' (HTTP {code})"
                ));
            }
        })
        .await;
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub async fn diagnostic_detail(&self, response_detail: &str) -> String {
        let status = self.status().await;
        let log_tail = status
            .log_path
            .as_deref()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|content| {
                content
                    .lines()
                    .rev()
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
            .unwrap_or_default();
        format!(
            "runner Ollama falhou. resposta_http={}; executable={}; pid={}; gpu_expected={}; gpu_detected={}; backend={}; log_tail={}",
            response_detail.trim(),
            status.executable_path.as_deref().unwrap_or("unknown"),
            status.pid.map(|value| value.to_string()).unwrap_or_else(|| "unknown".to_string()),
            status.gpu.expected,
            status.gpu.detected,
            status.gpu.backend.as_deref().unwrap_or("unknown"),
            if log_tail.is_empty() { "unavailable" } else { &log_tail },
        )
    }

    pub async fn cached_models(&self) -> Vec<mlx_ollama_core::ModelDescriptor> {
        self.catalogue
            .read()
            .await
            .models
            .iter()
            .map(|entry| entry.descriptor.clone())
            .collect()
    }

    pub(crate) async fn reasoning_capability(&self, model: &str) -> Option<OllamaReasoning> {
        self.catalogue
            .read()
            .await
            .models
            .iter()
            .find(|entry| entry.descriptor.id == model || entry.descriptor.name == model)?
            .reasoning
            .clone()
    }

    pub(crate) async fn model_modalities(&self, model: &str) -> Option<(bool, bool)> {
        let cached = self
            .catalogue
            .read()
            .await
            .models
            .iter()
            .find(|entry| entry.descriptor.id == model || entry.descriptor.name == model)
            .map(|entry| entry.modalities)?;
        if cached.is_some() {
            return cached;
        }
        let (reasoning, modalities) = self.show_capabilities(model).await?;
        if let Some(entry) = self
            .catalogue
            .write()
            .await
            .models
            .iter_mut()
            .find(|entry| entry.descriptor.id == model || entry.descriptor.name == model)
        {
            entry.modalities = Some(modalities);
            entry.reasoning = reasoning;
        }
        Some(modalities)
    }

    pub async fn forget_model(&self, model: &str) {
        self.catalogue
            .write()
            .await
            .models
            .retain(|entry| entry.descriptor.id != model && entry.descriptor.name != model);
        if self.status().await.selected_model.as_deref() == Some(model) {
            self.update_status(|s| {
                s.model_available = Some(false);
                s.model_warmup_succeeded = false;
            })
            .await;
        }
    }

    pub async fn connect(&self, install: bool) {
        let Ok(operation) = self.operation_lock.clone().try_lock_owned() else {
            return;
        };
        let reconnect = self.status().await.provider_ready;
        if reconnect {
            self.cancel.store(false, Ordering::SeqCst);
            self.update_status(|s| {
                s.operation_id = Some(Uuid::new_v4().to_string());
                s.phase = RuntimePhase::Checking;
                s.step = "checking".into();
                s.message = "Atualizando catalogo do Ollama".into();
                s.provider_ready = false;
                s.selected_model = None;
                s.model_available = None;
                s.model_warmup_succeeded = false;
                s.can_cancel = true;
            })
            .await;
        } else {
            self.reset_status(None).await;
        }
        let runtime = self.clone();
        tokio::spawn(async move {
            let _operation = operation;
            if reconnect {
                match api_version(&runtime.client, &runtime.cfg.base_url).await {
                    Ok(version) => {
                        let result = runtime.validate_serving_runtime(version, None).await;
                        runtime.finish_operation(result).await.ok();
                        return;
                    }
                    Err(error) if !runtime.cfg.auto_start => {
                        runtime.finish_operation(Err(error)).await.ok();
                        return;
                    }
                    Err(_) => {}
                }
            }
            if let Err(error) = runtime.prepare_operation(None, install).await {
                warn!(%error, "Ollama connection failed");
            }
        });
    }

    pub async fn prepare(&self, selected_model: Option<String>) -> Result<(), ProviderError> {
        let _operation = self.operation_lock.lock().await;
        self.reset_status(selected_model.clone()).await;
        self.prepare_operation(selected_model, false).await
    }

    async fn prepare_operation(
        &self,
        selected_model: Option<String>,
        install: bool,
    ) -> Result<(), ProviderError> {
        let result = self
            .prepare_inner(selected_model.as_deref(), install && self.cfg.auto_install)
            .await;
        self.finish_operation(result).await
    }

    async fn finish_operation(
        &self,
        result: Result<(), ProviderError>,
    ) -> Result<(), ProviderError> {
        if let Err(error) = &result {
            self.catalogue.write().await.models.clear();
            let cancelled = self.cancel.load(Ordering::SeqCst);
            self.update_status(|status| {
                if !cancelled && status.phase == RuntimePhase::InstallRequired {
                    return;
                }
                status.phase = if cancelled {
                    RuntimePhase::Cancelled
                } else {
                    RuntimePhase::Failed
                };
                status.step = if cancelled {
                    "cancelled".to_string()
                } else {
                    "failed".to_string()
                };
                status.message = if cancelled {
                    "Operacao cancelada com seguranca".to_string()
                } else {
                    "Ollama indisponivel".to_string()
                };
                status.can_cancel = false;
                status.provider_ready = false;
                status.error = Some(error.to_string());
            })
            .await;
        }
        result
    }

    async fn record_server_failure(&self, version: Option<String>, error: &ProviderError) {
        self.catalogue.write().await.models.clear();
        self.update_status(|s| {
            s.phase = RuntimePhase::Failed;
            s.step = "server_validation_failed".into();
            s.message = "Servidor Ollama indisponivel ou incompativel".into();
            s.error = Some(error.to_string());
            s.provider_ready = false;
            s.can_cancel = false;
            s.model_available = None;
            s.model_warmup_succeeded = false;
            if s.process_origin == "external" {
                s.external_server_detected = version.is_some();
                s.external_server_version = version.clone();
            }
            s.installed_version = version;
        })
        .await;
    }

    pub async fn ensure_ready_for_model(&self, model: Option<&str>) -> Result<(), ProviderError> {
        let status = self.status().await;
        let _operation = match self.operation_lock.try_lock() {
            Ok(lock) => lock,
            Err(_)
                if matches!(
                    status.phase,
                    RuntimePhase::Downloading | RuntimePhase::Installing | RuntimePhase::Updating
                ) =>
            {
                return Err(ProviderError::Unavailable {
                    details: format!(
                        "Ollama em preparacao: {} ({} bytes recebidos)",
                        status.message, status.bytes_downloaded
                    ),
                });
            }
            Err(_) => self.operation_lock.lock().await,
        };
        let status = self.status().await;
        if status.provider_ready {
            // A cached Ready status must not authorize a replacement server on the same port.
            let version = match api_version(&self.client, &self.cfg.base_url).await {
                Ok(version) => version,
                Err(error) => {
                    self.record_server_failure(None, &error).await;
                    return Err(error);
                }
            };
            if let Err(error) = require_compatible_version(&version) {
                self.record_server_failure(Some(version), &error).await;
                return Err(error);
            }
            let server_changed = status.installed_version.as_deref() != Some(version.as_str());
            if server_changed {
                for model in &mut self.catalogue.write().await.models {
                    model.reasoning = None;
                }
                self.update_status(|s| {
                    s.installed_version = Some(version);
                    s.model_warmup_succeeded = false;
                })
                .await;
            }
            if let Some(model) = model.filter(|value| !value.trim().is_empty()) {
                if server_changed
                    || status.selected_model.as_deref() != Some(model)
                    || status.model_available != Some(true)
                    || !status.model_warmup_succeeded
                {
                    return self.validate_model(model).await;
                }
            }
            return Ok(());
        }
        self.reset_status(model.map(ToString::to_string)).await;
        self.prepare_operation(model.map(ToString::to_string), false)
            .await?;
        if let Some(model) = model.filter(|value| !value.trim().is_empty()) {
            self.validate_model(model).await?;
        }
        Ok(())
    }

    async fn prepare_inner(
        &self,
        selected_model: Option<&str>,
        install: bool,
    ) -> Result<(), ProviderError> {
        self.ensure_not_cancelled()?;
        if !self.cfg.auto_start {
            // The configured endpoint owns its process and model storage in this mode.
            // A remote Ollama server needs neither a local executable nor an installer.
            let version = api_version(&self.client, &self.cfg.base_url).await?;
            self.update_status(|status| {
                status.process_origin = "external".to_string();
                status.external_server_detected = true;
                status.external_server_version = Some(version.clone());
            })
            .await;
            return self.validate_serving_runtime(version, selected_model).await;
        }
        fs::create_dir_all(&self.cfg.root).map_err(|source| ProviderError::Io {
            context: format!("criando runtime Ollama em {}", self.cfg.root.display()),
            source,
        })?;
        fs::create_dir_all(&self.cfg.models_dir).map_err(|source| ProviderError::Io {
            context: format!(
                "criando diretorio persistente de modelos {}",
                self.cfg.models_dir.display()
            ),
            source,
        })?;

        let gpu = discover_nvidia_gpu().await;
        let external = detect_external_ollama(&self.client, &self.cfg.base_url).await;
        let system = detect_system_ollama().await;
        self.update_status(|status| {
            status.gpu = gpu.clone();
            status.external_server_detected = external.detected;
            status.external_server_version = external.version.clone();
            status.external_server_pid = external.pid;
            status.system_executable_path = system
                .as_ref()
                .map(|runtime| runtime.executable.display().to_string());
            status.system_client_version = system
                .as_ref()
                .and_then(|runtime| runtime.client_version.clone());
            status.system_payload_valid = system.as_ref().map(|runtime| runtime.payload_valid);
            status.step = "checking".to_string();
            status.message = match system.as_ref() {
                Some(runtime) if runtime.payload_valid => {
                    "Instalacao do Ollama encontrada no sistema".to_string()
                }
                Some(runtime) => format!(
                    "Ollama {} encontrado, mas a instalacao esta incompleta",
                    runtime
                        .client_version
                        .as_deref()
                        .unwrap_or("sem versao detectavel")
                ),
                None => "Verificando instalacao e processos do Ollama".to_string(),
            };
        })
        .await;
        let system_executable_log = system
            .as_ref()
            .map(|runtime| runtime.executable.display().to_string())
            .unwrap_or_else(|| "none".to_string());
        info!(
            gpu_expected = gpu.expected,
            gpu_name = gpu.name.as_deref().unwrap_or("none"),
            vram_bytes = gpu.vram_bytes.unwrap_or_default(),
            external_server_detected = external.detected,
            external_server_pid = external.pid.unwrap_or_default(),
            external_server_version = external.version.as_deref().unwrap_or("none"),
            system_executable = %system_executable_log,
            system_client_version = system
                .as_ref()
                .and_then(|runtime| runtime.client_version.as_deref())
                .unwrap_or("none"),
            system_payload_valid = system
                .as_ref()
                .map(|runtime| runtime.payload_valid)
                .unwrap_or(false),
            "Ollama runtime discovery completed"
        );

        let (executable, process_origin) = match self.valid_active_runtime().await {
            Ok(Some(runtime)) => (runtime, "managed"),
            Ok(None) if system.as_ref().is_some_and(|runtime| runtime.payload_valid) => {
                let runtime = system.as_ref().expect("valid system runtime payload");
                self.update_status(|status| {
                    status.executable_path = Some(runtime.executable.display().to_string());
                    status.message = "Usando a instalacao existente do Ollama".to_string();
                })
                .await;
                (runtime.executable.clone(), "system")
            }
            Ok(None) if install => (self.install_or_update(system.as_ref()).await?, "managed"),
            Ok(None) if self.cfg.auto_install => return self.request_install().await,
            Ok(None) => {
                return Err(ProviderError::Unavailable {
                    details: unavailable_system_runtime_message(system.as_ref()),
                })
            }
            Err(error) if install => {
                warn!("runtime Ollama ativo invalido, preparando substituto: {error}");
                (self.install_or_update(system.as_ref()).await?, "managed")
            }
            Err(_) if self.cfg.auto_install => return self.request_install().await,
            Err(error) => return Err(error),
        };

        self.ensure_not_cancelled()?;
        let startup = self
            .start_and_validate(&executable, selected_model, false, process_origin)
            .await;
        if process_origin == "system"
            && self.cfg.auto_install
            && startup.as_ref().is_err_and(is_incompatible_server_version)
        {
            warn!(
                error = %startup.as_ref().expect_err("incompatible system runtime"),
                "system Ollama server version is incompatible; preparing isolated runtime"
            );
            if !install {
                return self.request_install().await;
            }
            let managed = self.install_or_update(system.as_ref()).await?;
            return self
                .start_and_validate(&managed, selected_model, false, "managed")
                .await;
        }
        startup
    }

    async fn request_install(&self) -> Result<(), ProviderError> {
        let asset = archive::release_asset(std::env::consts::OS, std::env::consts::ARCH)?;
        let size = if asset == "ollama-windows-amd64.zip"
            && MANAGED_OLLAMA_VERSION == "0.30.7"
            && std::env::var_os("APP_OLLAMA_RUNTIME_URL").is_none()
        {
            Some(1_456_640_666)
        } else {
            let url = release_url(asset);
            self.client
                .head(url)
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .ok()
                .filter(|response| response.status().is_success())
                .and_then(|response| {
                    response
                        .headers()
                        .get(reqwest::header::CONTENT_LENGTH)?
                        .to_str()
                        .ok()?
                        .parse()
                        .ok()
                })
        };
        let details =
            "Ollama precisa de instalacao gerenciada. Confirme a instalacao para continuar.";
        self.update_status(|s| {
            s.phase = RuntimePhase::InstallRequired;
            s.step = "install_required".into();
            s.message = details.into();
            s.install_size_bytes = size;
            s.install_path = Some(self.cfg.root.display().to_string());
            s.can_cancel = false;
        })
        .await;
        Err(ProviderError::Unavailable {
            details: details.into(),
        })
    }

    async fn reset_status(&self, selected_model: Option<String>) {
        self.cancel.store(false, Ordering::SeqCst);
        let status = OllamaRuntimeStatus {
            phase: RuntimePhase::Checking,
            step: "checking".into(),
            message: "Verificando o Ollama".into(),
            can_cancel: true,
            operation_id: Some(Uuid::new_v4().to_string()),
            selected_model,
            ..Default::default()
        };
        *self.status.write().await = status.clone();
        let _ = write_json_atomic(&self.cfg.root.join("runtime-state.json"), &status);
    }

    async fn update_status(&self, update: impl FnOnce(&mut OllamaRuntimeStatus)) {
        let mut status = self.status.write().await;
        update(&mut status);
        status.updated_at_epoch_ms = epoch_ms();
        let persisted = status.clone();
        drop(status);
        let _ = write_json_atomic(&self.cfg.root.join("runtime-state.json"), &persisted);
    }

    async fn valid_active_runtime(&self) -> Result<Option<PathBuf>, ProviderError> {
        let path = self.cfg.root.join("active.json");
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&path).map_err(|source| ProviderError::Io {
            context: format!("lendo {}", path.display()),
            source,
        })?;
        let manifest: ActiveRuntimeManifest =
            serde_json::from_slice(&bytes).map_err(|error| ProviderError::Unavailable {
                details: format!("manifesto do runtime Ollama invalido: {error}"),
            })?;
        if !version_is_compatible(&manifest.version) {
            return Ok(None);
        }
        let executable = self
            .cfg
            .root
            .join("versions")
            .join(&manifest.version)
            .join(&manifest.executable_relative_path);
        validate_runtime_payload(&executable)?;
        let hash = sha256_file(&executable)?;
        if hash != manifest.executable_sha256 {
            return Err(ProviderError::Unavailable {
                details: format!(
                    "integridade do Ollama falhou em {}: hash divergente",
                    executable.display()
                ),
            });
        }
        let detected_version = executable_version(&executable).await?;
        if detected_version != manifest.version {
            return Err(ProviderError::Unavailable {
                details: format!(
                    "versao do executavel ({detected_version}) difere do manifesto ({})",
                    manifest.version
                ),
            });
        }
        self.update_status(|status| {
            status.executable_path = Some(executable.display().to_string());
            status.installed_version = Some(manifest.version.clone());
        })
        .await;
        Ok(Some(executable))
    }

    async fn install_or_update(
        &self,
        system: Option<&SystemOllama>,
    ) -> Result<PathBuf, ProviderError> {
        let lock_path = self.cfg.root.join("install.lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|source| ProviderError::Io {
                context: format!("abrindo lock {}", lock_path.display()),
                source,
            })?;
        lock.try_lock_exclusive()
            .map_err(|_| ProviderError::Unavailable {
                details: "outra instalacao do runtime Ollama esta em andamento".to_string(),
            })?;

        match self.valid_active_runtime().await {
            Ok(Some(executable)) => {
                let _ = lock.unlock();
                return Ok(executable);
            }
            Ok(None) => {}
            Err(error) => {
                warn!(%error, "ignoring invalid active Ollama manifest while preparing replacement");
            }
        }

        let asset = archive::release_asset(std::env::consts::OS, std::env::consts::ARCH)?;
        let url = release_url(asset);
        let staging = self.cfg.root.join("staging").join(format!(
            "{}-{}",
            MANAGED_OLLAMA_VERSION,
            Uuid::new_v4()
        ));
        fs::create_dir_all(&staging).map_err(|source| ProviderError::Io {
            context: format!("criando staging {}", staging.display()),
            source,
        })?;
        let downloads = self.cfg.root.join("downloads");
        fs::create_dir_all(&downloads).map_err(|source| ProviderError::Io {
            context: format!("criando cache {}", downloads.display()),
            source,
        })?;
        let archive_path = downloads.join(format!("{:x}.part", Sha256::digest(url.as_bytes())));

        let download_message = system
            .and_then(|runtime| runtime.client_version.as_deref())
            .map(|version| {
                format!(
                    "Preparando Ollama {MANAGED_OLLAMA_VERSION}; instalacao do sistema {version} precisa ser substituida"
                )
            })
            .unwrap_or_else(|| "Baixando runtime isolado do Ollama".to_string());
        if let Err(error) = self
            .download_archive(&url, &archive_path, &download_message)
            .await
        {
            let _ = fs::remove_dir_all(&staging);
            let _ = lock.unlock();
            return Err(error);
        }
        self.ensure_not_cancelled()?;
        self.update_status(|status| {
            status.phase = RuntimePhase::Installing;
            status.step = "installing".to_string();
            status.message = "Preparando runtime isolado do Ollama".to_string();
            status.can_cancel = true;
            status.progress_percent = None;
        })
        .await;

        let extracted = staging.join("payload");
        let archive_for_extract = archive_path.clone();
        let extracted_for_task = extracted.clone();
        let extraction = tokio::task::spawn_blocking(move || {
            archive::extract(&archive_for_extract, &extracted_for_task)
        })
        .await
        .map_err(|error| ProviderError::Unavailable {
            details: format!("falha aguardando extracao do runtime Ollama: {error}"),
        })?;
        if let Err(error) = extraction {
            download::discard_cached_archive(&archive_path);
            let _ = fs::remove_dir_all(&staging);
            let _ = lock.unlock();
            return Err(error);
        }
        if let Err(error) = self.ensure_not_cancelled() {
            let _ = fs::remove_dir_all(&staging);
            let _ = lock.unlock();
            return Err(error);
        }
        let staged_executable = match find_file_recursive(&extracted, executable_name()) {
            Some(path) => path,
            None => {
                download::discard_cached_archive(&archive_path);
                let _ = fs::remove_dir_all(&staging);
                let _ = lock.unlock();
                return Err(ProviderError::Unavailable {
                    details: "pacote do Ollama nao contem o executavel esperado".to_string(),
                });
            }
        };
        if let Err(error) = validate_runtime_payload(&staged_executable) {
            download::discard_cached_archive(&archive_path);
            let _ = fs::remove_dir_all(&staging);
            let _ = lock.unlock();
            return Err(error);
        }

        let installed_version = match executable_version(&staged_executable).await {
            Ok(version) => version,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        if installed_version != MANAGED_OLLAMA_VERSION {
            download::discard_cached_archive(&archive_path);
            let _ = fs::remove_dir_all(&staging);
            let _ = lock.unlock();
            return Err(ProviderError::Unavailable {
                details: format!(
                    "pacote baixado possui Ollama {installed_version}; esperado {MANAGED_OLLAMA_VERSION}"
                ),
            });
        }

        let relative = staged_executable
            .strip_prefix(&extracted)
            .map_err(|_| ProviderError::Unavailable {
                details: "layout interno do pacote Ollama invalido".to_string(),
            })?
            .to_path_buf();
        let executable_hash = sha256_file(&staged_executable)?;
        let versions = self.cfg.root.join("versions");
        fs::create_dir_all(&versions).map_err(|source| ProviderError::Io {
            context: format!("criando {}", versions.display()),
            source,
        })?;
        let final_dir = versions.join(MANAGED_OLLAMA_VERSION);
        let activation = match self.ensure_not_cancelled() {
            Ok(()) => activate_runtime_dir(&extracted, &final_dir).await,
            Err(error) => Err(error),
        };
        if let Err(error) = activation {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }

        let manifest = ActiveRuntimeManifest {
            schema_version: 1,
            version: installed_version.clone(),
            executable_relative_path: relative.display().to_string(),
            executable_sha256: executable_hash,
            source_url: url,
            installed_at_epoch_ms: epoch_ms(),
            validated_at_epoch_ms: epoch_ms(),
        };
        write_json_atomic(&self.cfg.root.join("active.json"), &manifest)?;
        let _ = fs::remove_dir_all(&staging);
        download::discard_cached_archive(&archive_path);
        let _ = lock.unlock();

        let executable = final_dir.join(relative);
        self.update_status(|status| {
            status.executable_path = Some(executable.display().to_string());
            status.installed_version = Some(installed_version);
            status.can_cancel = false;
            status.progress_percent = Some(100.0);
        })
        .await;
        Ok(executable)
    }

    async fn start_and_validate(
        &self,
        executable: &Path,
        selected_model: Option<&str>,
        recovery: bool,
        process_origin: &'static str,
    ) -> Result<(), ProviderError> {
        self.ensure_not_cancelled()?;
        self.stop_owned_process().await;
        self.resolve_port_conflict(executable).await?;

        let log_path = self.cfg.root.join("logs").join("ollama.log");
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent).map_err(|source| ProviderError::Io {
                context: format!("criando {}", parent.display()),
                source,
            })?;
        }
        let stdout = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .map_err(|source| ProviderError::Io {
                context: format!("abrindo {}", log_path.display()),
                source,
            })?;
        let stderr = stdout.try_clone().map_err(|source| ProviderError::Io {
            context: format!("duplicando handle de {}", log_path.display()),
            source,
        })?;

        self.update_status(|status| {
            status.phase = RuntimePhase::Starting;
            status.step = "starting".to_string();
            status.message = "Iniciando o servidor".to_string();
            status.can_cancel = false;
            status.log_path = Some(log_path.display().to_string());
            status.recovery_attempted = recovery;
        })
        .await;

        let mut command = Command::new(executable);
        silence_console(&mut command);
        command
            .arg("serve")
            .current_dir(executable.parent().unwrap_or_else(|| Path::new(".")))
            .env("OLLAMA_HOST", host_without_scheme(&self.cfg.base_url))
            .env("OLLAMA_MODELS", &self.cfg.models_dir)
            .env("OLLAMA_DEBUG", "INFO")
            .env_remove("GPU_DEVICE_ORDINAL")
            .env_remove("HIP_VISIBLE_DEVICES")
            .env_remove("ROCR_VISIBLE_DEVICES")
            .env_remove("GGML_VK_VISIBLE_DEVICES")
            .env_remove("OLLAMA_LLM_LIBRARY")
            .env_remove("OLLAMA_VULKAN")
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .kill_on_drop(true);
        if recovery {
            command
                .env("CUDA_VISIBLE_DEVICES", "0")
                .env("OLLAMA_LLM_LIBRARY", "cuda_v13")
                .env("OLLAMA_VULKAN", "0");
        } else {
            command.env_remove("CUDA_VISIBLE_DEVICES");
        }

        let child = command.spawn().map_err(|source| ProviderError::Io {
            context: format!("iniciando Ollama em {}", executable.display()),
            source,
        })?;
        let pid = child.id().ok_or_else(|| ProviderError::Unavailable {
            details: "processo Ollama iniciou sem PID observavel".to_string(),
        })?;
        #[cfg(windows)]
        let job = match attach_kill_on_close_job(&child) {
            Ok(job) => Some(job),
            Err(error) => {
                warn!(%error, pid, "failed to attach Ollama to Windows kill-on-close job");
                None
            }
        };
        *self.process.lock().await = Some(ManagedProcess {
            child,
            executable: executable.to_path_buf(),
            #[cfg(windows)]
            _job: job,
        });
        let marker = ProcessMarker {
            pid,
            executable_path: executable.display().to_string(),
            base_url: self.cfg.base_url.clone(),
            owner_pid: std::process::id(),
            started_at_epoch_ms: epoch_ms(),
        };
        write_json_atomic(&self.cfg.root.join("process.json"), &marker)?;
        info!(
            executable = %executable.display(),
            pid,
            process_origin,
            base_url = %self.cfg.base_url,
            models_dir = %self.cfg.models_dir.display(),
            recovery,
            "started Ollama process"
        );
        self.update_status(|status| {
            status.pid = Some(pid);
            status.process_origin = process_origin.to_string();
            status.executable_path = Some(executable.display().to_string());
        })
        .await;

        self.wait_for_api().await?;
        self.update_status(|status| {
            status.phase = RuntimePhase::Validating;
            status.step = "validating_gpu".to_string();
            status.message = "Verificando a GPU".to_string();
        })
        .await;

        // GPU discovery can happen lazily when a model is first loaded. A healthy API
        // is sufficient for startup; the first chat validates model placement.
        if let Some((backend, name, vram)) =
            parse_compute_backend(&fs::read_to_string(&log_path).unwrap_or_default())
        {
            self.update_status(|status| {
                status.gpu.detected = is_accelerated_backend(&backend);
                status.gpu.backend = Some(backend);
                if status.gpu.name.is_none() {
                    status.gpu.name = name;
                }
                if status.gpu.vram_bytes.is_none() {
                    status.gpu.vram_bytes = vram;
                }
            })
            .await;
        }

        let version = api_version(&self.client, &self.cfg.base_url).await?;
        self.validate_serving_runtime(version, selected_model)
            .await?;
        self.persist_last_validation().await;
        Ok(())
    }

    async fn validate_serving_runtime(
        &self,
        version: String,
        selected_model: Option<&str>,
    ) -> Result<(), ProviderError> {
        self.ensure_not_cancelled()?;
        if let Err(error) = require_compatible_version(&version) {
            self.record_server_failure(Some(version), &error).await;
            return Err(error);
        }
        let selected_model = selected_model.filter(|value| !value.trim().is_empty());
        self.refresh_catalogue(&version, selected_model).await?;
        if let Some(model) = selected_model {
            let available = self.model_is_cached(model).await;
            self.update_status(|status| status.model_available = Some(available))
                .await;
        }
        self.ensure_not_cancelled()?;
        self.update_status(|status| {
            status.phase = RuntimePhase::Ready;
            status.step = "ready".to_string();
            status.message = "Pronto".to_string();
            status.provider_ready = true;
            // API/version and catalogue checks do not load a model.
            status.model_warmup_succeeded = false;
            status.can_cancel = false;
            status.error = None;
            status.installed_version = Some(version);
        })
        .await;
        Ok(())
    }

    async fn persist_last_validation(&self) {
        let path = self.cfg.root.join("active.json");
        let Some(mut manifest) = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ActiveRuntimeManifest>(&bytes).ok())
        else {
            return;
        };
        manifest.validated_at_epoch_ms = epoch_ms();
        if let Err(error) = write_json_atomic(&path, &manifest) {
            warn!(%error, "failed to persist Ollama validation timestamp");
        }
    }

    async fn model_is_available(&self, model: &str) -> Result<bool, ProviderError> {
        let version = self.status().await.installed_version.unwrap_or_default();
        if let Err(error) = self.refresh_catalogue(&version, Some(model)).await {
            self.catalogue.write().await.models.clear();
            return Err(error);
        }
        Ok(self.model_is_cached(model).await)
    }

    async fn model_is_cached(&self, model: &str) -> bool {
        self.catalogue
            .read()
            .await
            .models
            .iter()
            .any(|entry| entry.descriptor.id == model || entry.descriptor.name == model)
    }

    async fn refresh_catalogue(
        &self,
        version: &str,
        selected_model: Option<&str>,
    ) -> Result<(), ProviderError> {
        let tags_url = format!("{}/api/tags", self.cfg.base_url.trim_end_matches('/'));
        let tags: crate::OllamaTagsResponse = self
            .client
            .get(tags_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(network_error)?
            .json()
            .await
            .map_err(network_error)?;
        let mut models = tags.entries();
        {
            let previous = self.catalogue.read().await;
            if previous.version == version {
                let known: HashMap<_, _> = previous
                    .models
                    .iter()
                    .filter_map(|entry| {
                        Some((
                            (entry.descriptor.id.as_str(), entry.digest.as_deref()?),
                            (entry.reasoning.clone(), entry.modalities?),
                        ))
                    })
                    .collect();
                for entry in &mut models {
                    if let Some((reasoning, modalities)) = entry
                        .digest
                        .as_deref()
                        .and_then(|digest| known.get(&(entry.descriptor.id.as_str(), digest)))
                    {
                        entry.reasoning = reasoning.clone();
                        entry.modalities = Some(*modalities);
                    }
                }
            }
        }
        let pending: Vec<_> = models
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.digest.is_some()
                    && entry.modalities.is_none()
                    && selected_model.is_none_or(|model| {
                        entry.descriptor.id == model || entry.descriptor.name == model
                    })
            })
            .map(|(index, entry)| (index, entry.descriptor.id.clone()))
            .collect();
        if !pending.is_empty() {
            let mut shows = stream::iter(pending)
                .map(|(index, model): (usize, String)| async move {
                    (index, self.show_capabilities(&model).await)
                })
                .buffer_unordered(4);
            let deadline = tokio::time::Instant::now() + SHOW_CATALOGUE_BUDGET;
            while !self.cancel.load(Ordering::SeqCst) {
                let Ok(Some((index, reasoning))) =
                    tokio::time::timeout_at(deadline, shows.next()).await
                else {
                    break;
                };
                if let Some((reasoning, modalities)) = reasoning {
                    models[index].reasoning = reasoning;
                    models[index].modalities = Some(modalities);
                }
            }
        }
        self.ensure_not_cancelled()?;
        *self.catalogue.write().await = OllamaCatalogue {
            version: version.to_owned(),
            models,
        };
        Ok(())
    }

    async fn show_capabilities(
        &self,
        model: &str,
    ) -> Option<(Option<OllamaReasoning>, (bool, bool))> {
        let url = format!("{}/api/show", self.cfg.base_url.trim_end_matches('/'));
        let mut response = self
            .client
            .post(url)
            .timeout(SHOW_RESPONSE_TIMEOUT)
            .json(&serde_json::json!({"model": model}))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if chunk.len() > SHOW_RESPONSE_LIMIT - body.len() {
                return None;
            }
            body.extend_from_slice(&chunk);
        }
        let show = serde_json::from_slice::<OllamaShowResponse>(&body).ok()?;
        let has = |name: &str| {
            show.capabilities
                .as_ref()
                .is_some_and(|caps| caps.iter().any(|cap| cap == name))
        };
        let modalities = (has("vision"), has("tools"));
        Some((show.reasoning(), modalities))
    }

    async fn validate_model(&self, model: &str) -> Result<(), ProviderError> {
        let result = self.validate_model_inner(model).await;
        if let Err(error) = &result {
            self.update_status(|status| {
                status.model_warmup_succeeded = false;
                status.phase = if status.provider_ready {
                    RuntimePhase::Degraded
                } else {
                    RuntimePhase::Failed
                };
                status.step = "model_validation_failed".to_string();
                status.message = "Falha na validacao do modelo".to_string();
                status.error = Some(error.to_string());
            })
            .await;
        }
        result
    }

    async fn validate_model_inner(&self, model: &str) -> Result<(), ProviderError> {
        self.update_status(|status| {
            status.phase = RuntimePhase::Validating;
            status.step = "validating_model".to_string();
            status.message = "Validando o modelo".to_string();
            status.selected_model = Some(model.to_string());
            status.model_available = None;
            status.model_warmup_succeeded = false;
            status.error = None;
        })
        .await;
        let available = self.model_is_available(model).await?;
        self.update_status(|status| status.model_available = Some(available))
            .await;
        if !available {
            return Err(ProviderError::ModelNotFound {
                model_id: model.to_string(),
            });
        }

        let generate_url = format!("{}/api/generate", self.cfg.base_url.trim_end_matches('/'));
        for attempt in 0..2 {
            let response = self
                .client
                .post(&generate_url)
                .json(&serde_json::json!({
                    "model": model,
                    "prompt": "",
                    "stream": false,
                    "keep_alive": "5m",
                    "options": { "num_predict": 1 }
                }))
                .send()
                .await
                .map_err(network_error)?;
            if response.status().is_success() {
                // An empty prompt loads the model. A successful HTTP envelope
                // alone does not confirm that the runner finished loading it.
                let result: serde_json::Value = response.json().await.map_err(network_error)?;
                if result["done"] != true || !result["error"].is_null() {
                    return Err(ProviderError::Unavailable {
                        details: format!(
                            "warmup Ollama incompleto para '{model}': {}",
                            result["error"]
                                .as_str()
                                .unwrap_or("sem confirmacao de carga")
                        ),
                    });
                }
                break;
            }
            let status = response.status();
            let detail = response.text().await.unwrap_or_default();
            if attempt == 0
                && status == StatusCode::INTERNAL_SERVER_ERROR
                && self.recover_known_amx_failure(model, &detail).await?
            {
                continue;
            }
            return Err(ProviderError::Unavailable {
                details: format!(
                    "runner Ollama falhou ao validar '{model}' (HTTP {status}): {}",
                    detail.trim()
                ),
            });
        }

        let mut cpu_fallback = false;
        if self.status.read().await.gpu.expected {
            let ps_url = format!("{}/api/ps", self.cfg.base_url.trim_end_matches('/'));
            let ps: serde_json::Value = self
                .client
                .get(ps_url)
                .send()
                .await
                .map_err(network_error)?
                .json()
                .await
                .map_err(network_error)?;
            let size_vram = ps
                .get("models")
                .and_then(serde_json::Value::as_array)
                .and_then(|models| {
                    models.iter().find(|entry| {
                        entry
                            .get("name")
                            .or_else(|| entry.get("model"))
                            .and_then(serde_json::Value::as_str)
                            .map(|value| value == model)
                            .unwrap_or(false)
                    })
                })
                .and_then(|entry| entry.get("size_vram"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            cpu_fallback = size_vram == 0;
            self.update_status(|status| {
                status.gpu.detected = size_vram > 0;
                status.gpu.backend = Some(if size_vram > 0 { "gpu" } else { "cpu" }.to_string());
            })
            .await;
        }
        self.update_status(|status| {
            status.model_available = Some(true);
            status.model_warmup_succeeded = true;
            status.error = None;
            status.provider_ready = true;
            status.phase = if cpu_fallback {
                RuntimePhase::Degraded
            } else {
                RuntimePhase::Ready
            };
            status.step = "ready".to_string();
            status.message = if cpu_fallback {
                "Pronto em CPU; a GPU nao foi utilizada pelo modelo"
            } else {
                "Pronto"
            }
            .to_string();
        })
        .await;
        Ok(())
    }

    async fn recover_known_amx_failure(
        &self,
        model: &str,
        response: &str,
    ) -> Result<bool, ProviderError> {
        let status = self.status().await;
        let log_path = self.cfg.root.join("logs/ollama.log");
        let log = fs::read_to_string(&log_path).unwrap_or_default();
        if !amx::matches_known_failure(
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
            status.installed_version.as_deref(),
            &status.process_origin,
            response,
            &log,
        ) {
            return Ok(false);
        }
        // A status string alone must never authorize changes to a shared install.
        // Only the live process created by this runtime may be restarted here.
        let executable = {
            let mut process = self.process.lock().await;
            let Some(process) = process.as_mut() else {
                return Ok(false);
            };
            if process.child.id() != status.pid {
                return Ok(false);
            }
            if process
                .child
                .try_wait()
                .map_err(|source| ProviderError::Io {
                    context: "verificando propriedade do processo antes da recuperacao AMX".into(),
                    source,
                })?
                .is_some()
            {
                return Ok(false);
            }
            process.executable.clone()
        };
        let Some(plan) = amx::RecoveryPlan::checked(&self.cfg.root, &executable)? else {
            return Ok(false);
        };
        // Keep the failing backend's evidence before start_and_validate truncates
        // the current log. Model storage and the verified executable stay intact.
        fs::copy(&log_path, self.cfg.root.join("logs/ollama-amx-failure.log")).map_err(
            |source| ProviderError::Io {
                context: "preservando diagnostico da falha AMX".into(),
                source,
            },
        )?;
        self.update_status(|status| {
            status.provider_ready = false;
            status.recovery_attempted = true;
            status.message = "Recuperando compatibilidade do backend CPU".into();
        })
        .await;
        self.stop_owned_process().await;
        plan.apply()?;
        warn!(
            executable = %executable.display(),
            "isolated known-broken GCC 11 AMX backend; retrying with remaining CPU/GPU backends"
        );
        // Do not use the separate NVIDIA recovery flag: normal CUDA/Vulkan/CPU
        // discovery must still run after the defective CPU library is isolated.
        self.start_and_validate(&executable, Some(model), false, "managed")
            .await?;
        self.update_status(|status| status.recovery_attempted = true)
            .await;
        Ok(true)
    }

    async fn wait_for_api(&self) -> Result<(), ProviderError> {
        let started = Instant::now();
        let timeout = self.cfg.startup_timeout.max(Duration::from_secs(5));
        loop {
            self.ensure_not_cancelled()?;
            if let Some(process) = self.process.lock().await.as_mut() {
                if let Some(status) =
                    process
                        .child
                        .try_wait()
                        .map_err(|source| ProviderError::Io {
                            context: "verificando processo Ollama".to_string(),
                            source,
                        })?
                {
                    return Err(ProviderError::Unavailable {
                        details: format!("processo Ollama encerrou durante o startup: {status}"),
                    });
                }
            }
            if api_version(&self.client, &self.cfg.base_url).await.is_ok() {
                return Ok(());
            }
            if started.elapsed() >= timeout {
                return Err(ProviderError::Unavailable {
                    details: format!("API do Ollama nao ficou pronta em {}s", timeout.as_secs()),
                });
            }
            sleep(Duration::from_millis(350)).await;
        }
    }

    async fn resolve_port_conflict(&self, executable: &Path) -> Result<(), ProviderError> {
        if api_version(&self.client, &self.cfg.base_url).await.is_err() {
            return Ok(());
        }
        let marker_path = self.cfg.root.join("process.json");
        let marker = fs::read(&marker_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ProcessMarker>(&bytes).ok());
        if let Some(marker) = marker {
            if marker.base_url.trim_end_matches('/') == self.cfg.base_url.trim_end_matches('/')
                && !process_is_alive(marker.owner_pid).await
                && paths_equal(Path::new(&marker.executable_path), executable)
                && process_executable_matches(marker.pid, executable).await
            {
                warn!(
                    pid = marker.pid,
                    "encerrando processo Ollama obsoleto pertencente ao MLX Pilot"
                );
                terminate_pid(marker.pid).await?;
                for _ in 0..20 {
                    if api_version(&self.client, &self.cfg.base_url).await.is_err() {
                        let _ = fs::remove_file(&marker_path);
                        return Ok(());
                    }
                    sleep(Duration::from_millis(150)).await;
                }
            }
        }
        Err(ProviderError::Unavailable {
            details: format!(
                "a porta gerenciada {} ja esta ocupada por um servidor que nao pertence ao processo atual; nenhum processo externo foi encerrado",
                self.cfg.base_url
            ),
        })
    }

    async fn stop_owned_process(&self) {
        let mut process = self.process.lock().await;
        if let Some(mut managed) = process.take() {
            let owned_pid = managed.child.id();
            info!(
                executable = %managed.executable.display(),
                pid = managed.child.id().unwrap_or_default(),
                "encerrando processo Ollama pertencente ao MLX Pilot"
            );
            let _ = managed.child.kill().await;
            let _ = managed.child.wait().await;
            let marker_path = self.cfg.root.join("process.json");
            let marker = fs::read(&marker_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<ProcessMarker>(&bytes).ok());
            if marker.is_some_and(|m| Some(m.pid) == owned_pid && m.owner_pid == std::process::id())
            {
                let _ = fs::remove_file(marker_path);
            }
        }
    }

    fn ensure_not_cancelled(&self) -> Result<(), ProviderError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(ProviderError::Unavailable {
                details: "operacao cancelada pelo usuario".to_string(),
            });
        }
        Ok(())
    }
}

fn runtime_http_timeout(startup_timeout: Duration) -> Duration {
    startup_timeout.max(Duration::from_secs(180))
}

impl Drop for OllamaRuntime {
    fn drop(&mut self) {
        if Arc::strong_count(&self.cancel) == 1 {
            self.cancel.store(true, Ordering::SeqCst);
        }
    }
}

fn release_url(asset: &str) -> String {
    std::env::var("APP_OLLAMA_RUNTIME_URL")
        .ok().filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("https://github.com/ollama/ollama/releases/download/v{MANAGED_OLLAMA_VERSION}/{asset}"))
}

fn managed_endpoint(url: &str, explicit_start: bool) -> bool {
    let url = url.trim().trim_end_matches('/');
    if url.is_empty() || url == DEFAULT_MANAGED_URL {
        return true;
    }
    explicit_start
        && reqwest::Url::parse(url).is_ok_and(|parsed| {
            parsed.scheme() == "http"
                && parsed.host_str() == Some("127.0.0.1")
                && parsed.port().is_some()
                && parsed.path() == "/"
                && parsed.query().is_none()
                && parsed.fragment().is_none()
                && parsed.username().is_empty()
                && parsed.password().is_none()
        })
}

fn runtime_root() -> PathBuf {
    if let Ok(path) = std::env::var("APP_OLLAMA_RUNTIME_ROOT") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local)
                    .join("MLX Pilot")
                    .join("runtime")
                    .join("ollama");
            }
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("mlx-pilot")
        .join("runtime")
        .join("ollama")
}

fn executable_name() -> &'static str {
    if cfg!(windows) {
        "ollama.exe"
    } else {
        "ollama"
    }
}

pub(crate) fn require_compatible_version(version: &str) -> Result<(), ProviderError> {
    if version_is_compatible(version) {
        return Ok(());
    }
    Err(ProviderError::Unavailable {details:format!(
        "servidor Ollama iniciou na versao {version}, fora do intervalo compativel >={MIN_OLLAMA_VERSION}, <{MAX_OLLAMA_VERSION_EXCLUSIVE}; instale a versao aprovada {MANAGED_OLLAMA_VERSION}"
    )})
}

fn version_is_compatible(version: &str) -> bool {
    let Some(version) = parse_version(version) else {
        return false;
    };
    let min = parse_version(MIN_OLLAMA_VERSION).unwrap();
    let max = parse_version(MAX_OLLAMA_VERSION_EXCLUSIVE).unwrap();
    version >= min && version < max
}

fn parse_version(value: &str) -> Option<(u64, u64, u64)> {
    let normalized = value.trim().trim_start_matches('v');
    let mut parts = normalized.split('.');
    let parsed = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    if parts.next().is_some() {
        return None;
    }
    Some(parsed)
}

fn extract_version(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .map(|part| part.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.'))
        .find(|part| parse_version(part).is_some())
        .map(ToString::to_string)
}

async fn executable_version(executable: &Path) -> Result<String, ProviderError> {
    let mut command = Command::new(executable);
    silence_console(&mut command);
    let output = command
        // Ask the installed client, not an unrelated server's version on the default port.
        .env("OLLAMA_HOST", "http://127.0.0.1:1")
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|source| ProviderError::Io {
            context: format!("executando {} --version", executable.display()),
            source,
        })?;
    let combined = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    extract_version(&combined).ok_or_else(|| ProviderError::Unavailable {
        details: format!(
            "nao foi possivel identificar a versao de {}",
            executable.display()
        ),
    })
}

async fn activate_runtime_dir(extracted: &Path, final_dir: &Path) -> Result<(), ProviderError> {
    let previous = if final_dir.exists() {
        let quarantine = final_dir.with_file_name(format!(
            "{}.invalid-{}",
            MANAGED_OLLAMA_VERSION,
            Uuid::new_v4()
        ));
        rename_runtime_dir(final_dir, &quarantine)
            .await
            .map_err(|source| ProviderError::Io {
                context: format!("isolando runtime invalido {}", final_dir.display()),
                source,
            })?;
        Some(quarantine)
    } else {
        None
    };
    if let Err(source) = rename_runtime_dir(extracted, final_dir).await {
        if let Some(path) = previous.filter(|_| !final_dir.exists()) {
            if let Err(error) = rename_runtime_dir(&path, final_dir).await {
                warn!(%error, previous = %path.display(), "Failed to restore Ollama runtime directory");
            }
        }
        return Err(ProviderError::Io {
            context: format!("ativando runtime {}", final_dir.display()),
            source,
        });
    }
    Ok(())
}

async fn rename_runtime_dir(source: &Path, destination: &Path) -> std::io::Result<()> {
    // Windows can keep the validated executable open briefly after --version exits.
    #[cfg(windows)]
    for delay in [25, 50, 100, 200, 400, 800, 1200, 2000] {
        match fs::rename(source, destination) {
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32 | 33)) => {
                warn!(%error, delay, "Ollama runtime directory temporarily locked");
                sleep(Duration::from_millis(delay)).await;
            }
            result => return result,
        }
    }
    fs::rename(source, destination)
}

fn validate_runtime_payload(executable: &Path) -> Result<(), ProviderError> {
    if !executable.is_file() {
        return Err(ProviderError::Unavailable {
            details: format!("executavel Ollama ausente em {}", executable.display()),
        });
    }
    if cfg!(all(windows, target_arch = "x86_64")) {
        let root = executable.parent().unwrap_or_else(|| Path::new("."));
        let base = root.join("lib").join("ollama").join("ggml-base.dll");
        let cuda12 = root
            .join("lib")
            .join("ollama")
            .join("cuda_v12")
            .join("ggml-cuda.dll");
        let cuda13 = root
            .join("lib")
            .join("ollama")
            .join("cuda_v13")
            .join("ggml-cuda.dll");
        if !base.is_file() {
            return Err(ProviderError::Unavailable {
                details: format!("runtime Ollama incompleto: {} ausente", base.display()),
            });
        }
        if !cuda12.is_file() && !cuda13.is_file() {
            return Err(ProviderError::Unavailable {
                details: "runtime Ollama nao contem backend NVIDIA CUDA".to_string(),
            });
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, ProviderError> {
    let mut file = File::open(path).map_err(|source| ProviderError::Io {
        context: format!("abrindo {} para integridade", path.display()),
        source,
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|source| ProviderError::Io {
            context: format!("lendo {} para integridade", path.display()),
            source,
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn extract_zip(archive_path: &Path, destination: &Path) -> Result<(), ProviderError> {
    fs::create_dir_all(destination).map_err(|source| ProviderError::Io {
        context: format!("criando {}", destination.display()),
        source,
    })?;
    let file = File::open(archive_path).map_err(|source| ProviderError::Io {
        context: format!("abrindo {}", archive_path.display()),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| ProviderError::Unavailable {
        details: format!("arquivo do runtime Ollama invalido: {error}"),
    })?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| ProviderError::Unavailable {
                details: format!("falha lendo entrada {index} do runtime Ollama: {error}"),
            })?;
        // zip 9 strips absolute prefixes in enclosed_name(), so check the original name too.
        let relative_name = entry
            .name()
            .is_ok_and(|name| !name.starts_with(['/', '\\']) && !name.contains(':'));
        let Some(relative) = entry.enclosed_name().filter(|_| relative_name) else {
            return Err(ProviderError::Unavailable {
                details: "pacote Ollama contem caminho inseguro".to_string(),
            });
        };
        let output = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output).map_err(|source| ProviderError::Io {
                context: format!("criando {}", output.display()),
                source,
            })?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|source| ProviderError::Io {
                context: format!("criando {}", parent.display()),
                source,
            })?;
        }
        let mut file = File::create(&output).map_err(|source| ProviderError::Io {
            context: format!("criando {}", output.display()),
            source,
        })?;
        std::io::copy(&mut entry, &mut file).map_err(|source| ProviderError::Io {
            context: format!("extraindo {}", output.display()),
            source,
        })?;
    }
    Ok(())
}

fn find_file_recursive(root: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_name()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case(name))
                .unwrap_or(false)
        {
            return Some(path);
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, name) {
                return Some(found);
            }
        }
    }
    None
}

fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<(), ProviderError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| ProviderError::Io {
            context: format!("criando {}", parent.display()),
            source,
        })?;
    }
    let temporary = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| ProviderError::Unavailable {
        details: format!("serializando estado do runtime Ollama: {error}"),
    })?;
    let mut file = File::create_new(&temporary).map_err(|source| ProviderError::Io {
        context: format!("criando {}", temporary.display()),
        source,
    })?;
    let result = (|| {
        file.write_all(&bytes).map_err(|source| ProviderError::Io {
            context: format!("escrevendo {}", temporary.display()),
            source,
        })?;
        file.sync_all().map_err(|source| ProviderError::Io {
            context: format!("sincronizando {}", temporary.display()),
            source,
        })?;
        drop(file);
        replace_file(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn replace_file(source: &Path, destination: &Path) -> Result<(), ProviderError> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };

        let source_wide = source
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        let destination_wide = destination
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        let ok = unsafe {
            MoveFileExW(
                source_wide.as_ptr(),
                destination_wide.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        Err(ProviderError::Io {
            context: format!("ativando {}", destination.display()),
            source: std::io::Error::last_os_error(),
        })
    }
    #[cfg(not(windows))]
    {
        fs::rename(source, destination).map_err(|source| ProviderError::Io {
            context: format!("ativando {}", destination.display()),
            source,
        })
    }
}

#[derive(Debug, Default)]
struct ExternalOllama {
    detected: bool,
    version: Option<String>,
    pid: Option<u32>,
}

#[derive(Debug)]
struct SystemOllama {
    executable: PathBuf,
    client_version: Option<String>,
    payload_valid: bool,
}

async fn detect_system_ollama() -> Option<SystemOllama> {
    let mut fallback = None;
    for executable in system_ollama_candidates() {
        if !executable.is_file() {
            continue;
        }
        let client_version = executable_version(&executable).await.ok();
        let payload_valid = validate_runtime_payload(&executable).is_ok();
        let runtime = SystemOllama {
            executable,
            client_version,
            payload_valid,
        };
        if runtime.payload_valid {
            return Some(runtime);
        }
        if fallback.is_none() {
            fallback = Some(runtime);
        }
    }
    fallback
}

fn system_ollama_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(path) = std::env::var("APP_OLLAMA_SYSTEM_EXECUTABLE") {
        if !path.trim().is_empty() {
            candidates.push(PathBuf::from(path));
        }
    }
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                candidates.push(
                    PathBuf::from(local)
                        .join("Programs")
                        .join("Ollama")
                        .join("ollama.exe"),
                );
            }
        }
        if let Ok(program_files) = std::env::var("ProgramFiles") {
            if !program_files.trim().is_empty() {
                candidates.push(
                    PathBuf::from(program_files)
                        .join("Ollama")
                        .join("ollama.exe"),
                );
            }
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            candidates.push(directory.join(executable_name()));
        }
    }

    let mut unique = Vec::new();
    for candidate in candidates {
        if !unique
            .iter()
            .any(|existing: &PathBuf| existing == &candidate)
        {
            unique.push(candidate);
        }
    }
    unique
}

fn unavailable_system_runtime_message(system: Option<&SystemOllama>) -> String {
    match system {
        Some(runtime) => format!(
            "A instalacao do Ollama {} esta incompleta e a preparacao do runtime isolado esta desativada",
            runtime.client_version.as_deref().unwrap_or("sem versao detectavel")
        ),
        None => {
            "Ollama compativel nao encontrado e a preparacao do runtime isolado esta desativada"
                .to_string()
        }
    }
}

fn is_incompatible_server_version(error: &ProviderError) -> bool {
    matches!(
        error,
        ProviderError::Unavailable { details }
            if details.starts_with("servidor Ollama iniciou na versao")
    )
}

async fn detect_external_ollama(
    client: &reqwest::Client,
    managed_base_url: &str,
) -> ExternalOllama {
    let external_url = "http://127.0.0.1:11434";
    if managed_base_url.trim_end_matches('/') == external_url {
        return ExternalOllama::default();
    }
    let Ok(version) = api_version(client, external_url).await else {
        return ExternalOllama::default();
    };
    let pid = listening_pid(11434).await;
    info!(
        external_base_url = external_url,
        external_version = %version,
        external_pid = pid.unwrap_or_default(),
        "external Ollama server detected; it will not be terminated"
    );
    ExternalOllama {
        detected: true,
        version: Some(version),
        pid,
    }
}

async fn listening_pid(port: u16) -> Option<u32> {
    #[cfg(windows)]
    {
        let script = format!(
            "(Get-NetTCPConnection -State Listen -LocalPort {} -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess)",
            port
        );
        let mut command = Command::new("powershell.exe");
        silence_console(&mut command);
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .await
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .parse::<u32>()
                    .ok()
            })
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        None
    }
}

async fn discover_nvidia_gpu() -> GpuStatus {
    let candidates = if cfg!(windows) {
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        vec![
            PathBuf::from(system_root)
                .join("System32")
                .join("nvidia-smi.exe"),
            PathBuf::from("C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvidia-smi.exe"),
        ]
    } else {
        vec![PathBuf::from("nvidia-smi")]
    };
    for executable in candidates {
        if executable.is_absolute() && !executable.exists() {
            continue;
        }
        let mut command = Command::new(&executable);
        silence_console(&mut command);
        let output = command
            .args([
                "--query-gpu=name,memory.total,driver_version",
                "--format=csv,noheader,nounits",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .await;
        let Ok(output) = output else { continue };
        if !output.status.success() {
            continue;
        }
        let line = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let parts = line.split(',').map(str::trim).collect::<Vec<_>>();
        if parts.len() < 3 || parts[0].is_empty() {
            continue;
        }
        return GpuStatus {
            expected: true,
            detected: false,
            name: Some(parts[0].to_string()),
            vram_bytes: parts[1].parse::<u64>().ok().map(|mib| mib * 1024 * 1024),
            backend: None,
            driver_version: Some(parts[2].to_string()),
        };
    }
    GpuStatus::default()
}

fn parse_compute_backend(content: &str) -> Option<(String, Option<String>, Option<u64>)> {
    for line in content.lines().rev() {
        if !line.contains("inference compute") {
            continue;
        }
        let backend = extract_log_value(line, "library")
            .or_else(|| extract_log_value(line, "backend"))
            .unwrap_or_else(|| "unknown".to_string());
        let name = extract_log_value(line, "description");
        let vram = extract_log_value(line, "total")
            .or_else(|| extract_log_value(line, "total_vram"))
            .and_then(|value| parse_human_bytes(&value));
        return Some((backend, name, vram));
    }
    None
}

fn is_accelerated_backend(backend: &str) -> bool {
    matches!(
        backend.trim().to_ascii_lowercase().as_str(),
        "cuda" | "rocm" | "metal" | "vulkan"
    )
}

fn extract_log_value(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    if let Some(rest) = rest.strip_prefix('"') {
        return Some(rest.split('"').next()?.to_string());
    }
    Some(
        rest.split_whitespace()
            .next()?
            .trim_matches(',')
            .to_string(),
    )
}

fn parse_human_bytes(value: &str) -> Option<u64> {
    if let Some(bytes) = value.trim().strip_suffix(" B") {
        return bytes.trim().parse::<f64>().ok().map(|amount| amount as u64);
    }
    let normalized = value.trim().replace("GiB", "").replace("MiB", "");
    let amount = normalized.trim().parse::<f64>().ok()?;
    if value.contains("GiB") {
        Some((amount * 1024.0 * 1024.0 * 1024.0) as u64)
    } else if value.contains("MiB") {
        Some((amount * 1024.0 * 1024.0) as u64)
    } else {
        None
    }
}

async fn api_version(client: &reqwest::Client, base_url: &str) -> Result<String, ProviderError> {
    let response = client
        .get(format!("{}/api/version", base_url.trim_end_matches('/')))
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(ProviderError::Unavailable {
            details: format!("API Ollama respondeu HTTP {}", response.status()),
        });
    }
    let payload: serde_json::Value = response.json().await.map_err(network_error)?;
    payload
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| ProviderError::Unavailable {
            details: "API Ollama nao informou a versao".to_string(),
        })
}

fn network_error(error: reqwest::Error) -> ProviderError {
    ProviderError::Unavailable {
        details: format!("falha comunicando com a API Ollama: {error}"),
    }
}

fn host_without_scheme(base_url: &str) -> String {
    base_url
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .to_string()
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    let left = left.canonicalize().unwrap_or_else(|_| left.to_path_buf());
    let right = right.canonicalize().unwrap_or_else(|_| right.to_path_buf());
    left == right
}

async fn process_is_alive(pid: u32) -> bool {
    if pid == std::process::id() || pid == 0 {
        return true;
    }
    #[cfg(windows)]
    let mut command = {
        let mut cmd = Command::new("powershell.exe");
        silence_console(&mut cmd);
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &format!("if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}")]);
        cmd
    };
    #[cfg(unix)]
    let mut command = {
        let mut cmd = Command::new("ps");
        cmd.args(["-p", &pid.to_string(), "-o", "pid="]);
        cmd
    };
    #[cfg(any(windows, unix))]
    {
        command
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(true)
    }
    #[cfg(not(any(windows, unix)))]
    {
        true
    }
}

async fn process_executable_matches(pid: u32, expected: &Path) -> bool {
    #[cfg(windows)]
    {
        let script = format!(
            "(Get-CimInstance Win32_Process -Filter 'ProcessId={}').ExecutablePath",
            pid
        );
        let mut command = Command::new("powershell.exe");
        silence_console(&mut command);
        let output = command
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .await;
        output
            .ok()
            .filter(|output| output.status.success())
            .map(|output| {
                let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                !path.is_empty() && paths_equal(Path::new(&path), expected)
            })
            .unwrap_or(false)
    }
    #[cfg(target_os = "linux")]
    {
        fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|actual| paths_equal(&actual, expected))
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let result = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "comm="])
            .output()
            .await;
        result.ok().filter(|o| o.status.success()).is_some_and(|o| {
            let actual = String::from_utf8_lossy(&o.stdout);
            paths_equal(Path::new(actual.trim()), expected)
        })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (pid, expected);
        false
    }
}

async fn terminate_pid(pid: u32) -> Result<(), ProviderError> {
    #[cfg(windows)]
    {
        let mut command = Command::new("taskkill.exe");
        silence_console(&mut command);
        let output = command
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| ProviderError::Io {
                context: format!("encerrando processo Ollama obsoleto PID {pid}"),
                source,
            })?;
        if output.status.success() {
            return Ok(());
        }
        Err(ProviderError::CommandFailed {
            command: format!("taskkill /PID {pid} /T /F"),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
    #[cfg(unix)]
    {
        let result = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output()
            .await
            .map_err(|source| ProviderError::Io {
                context: format!("encerrando Ollama obsoleto PID {pid}"),
                source,
            })?;
        if result.status.success() {
            return Ok(());
        }
        Err(ProviderError::CommandFailed {
            command: format!("kill -TERM {pid}"),
            stderr: String::from_utf8_lossy(&result.stderr).trim().into(),
        })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = pid;
        Err(ProviderError::Unavailable {
            details: "recuperacao de processo indisponivel nesta plataforma".into(),
        })
    }
}

fn epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex as StdMutex, OnceLock};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn amx_recovery_http_peer() {
        let Ok(models) = std::env::var("OLLAMA_MODELS") else {
            return;
        };
        let root = Path::new(&models).parent().unwrap();
        if !root.join("controlled-amx-peer").exists() {
            return;
        }
        let address = std::env::var("OLLAMA_HOST").unwrap();
        let listener = std::net::TcpListener::bind(address).unwrap();
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut bytes = [0u8; 8192];
            let n = std::io::Read::read(&mut socket, &mut bytes).unwrap();
            let request = String::from_utf8_lossy(&bytes[..n]);
            let (status, body) = if request.starts_with("GET /api/version") {
                (200, serde_json::json!({"version":"0.30.7"}))
            } else if request.starts_with("GET /api/tags") {
                (200, serde_json::json!({"models":[{"name":"tiny"}]}))
            } else if request.starts_with("POST /api/generate") {
                let count_path = root.join("generate-count");
                let count = fs::read_to_string(&count_path)
                    .ok()
                    .and_then(|n| n.parse::<u32>().ok())
                    .unwrap_or(0);
                fs::write(count_path, (count + 1).to_string()).unwrap();
                let amx_exists = root
                    .join("versions/0.30.7/lib/ollama/libggml-cpu-sapphirerapids.so")
                    .exists();
                if amx_exists || root.join("always-fail").exists() {
                    eprintln!("AMX model buffer size = 414.51 MiB");
                    eprintln!("warming up the model with an empty run");
                    (
                        500,
                        serde_json::json!({"error":"llama-server process has terminated: signal: segmentation fault (core dumped)"}),
                    )
                } else {
                    (200, serde_json::json!({"done":true}))
                }
            } else {
                panic!("unexpected request: {request}");
            };
            let body = body.to_string();
            let response = format!(
                "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = std::io::Write::write_all(&mut socket, response.as_bytes());
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[tokio::test]
    async fn amx_crash_restarts_once_and_reopens_without_download_or_backend_rewrite() {
        use std::os::unix::fs::PermissionsExt;
        for always_fail in [false, true] {
            let root = std::env::temp_dir().join(format!("mlx-amx-restart-{}", Uuid::new_v4()));
            let version = root.join("versions/0.30.7");
            fs::create_dir_all(version.join("bin")).unwrap();
            fs::create_dir_all(version.join("lib/ollama/cuda_v13")).unwrap();
            fs::write(root.join("controlled-amx-peer"), b"fixture").unwrap();
            if always_fail {
                fs::write(root.join("always-fail"), b"fixture").unwrap();
            }
            let executable = version.join("bin/ollama");
            let test_binary = std::env::current_exe().unwrap();
            let quoted_binary = format!(
                "'{}'",
                test_binary.display().to_string().replace('\'', "'\"'\"'")
            );
            fs::write(&executable, format!("#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'ollama version is 0.30.7'; exit 0; fi\nexec {quoted_binary} --exact runtime::tests::amx_recovery_http_peer --nocapture\n")).unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
            fs::write(
                version.join("lib/ollama/libggml-cpu-sapphirerapids.so"),
                b"bad AMX",
            )
            .unwrap();
            let cuda = version.join("lib/ollama/cuda_v13/libggml-cuda.so");
            fs::write(&cuda, b"working CUDA").unwrap();
            let manifest = ActiveRuntimeManifest {
                schema_version: 1,
                version: "0.30.7".into(),
                executable_relative_path: "bin/ollama".into(),
                executable_sha256: sha256_file(&executable).unwrap(),
                source_url: "controlled fixture".into(),
                installed_at_epoch_ms: epoch_ms(),
                validated_at_epoch_ms: epoch_ms(),
            };
            write_json_atomic(&root.join("active.json"), &manifest).unwrap();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            drop(listener);
            let cfg = OllamaRuntimeConfig {
                root: root.clone(),
                models_dir: root.join("models"),
                base_url: format!("http://{address}"),
                startup_timeout: Duration::from_secs(2),
                auto_install: false,
                auto_start: true,
            };
            let runtime = OllamaRuntime::new(cfg.clone());
            runtime
                .start_and_validate(&executable, None, false, "managed")
                .await
                .unwrap();
            let first_pid = runtime.status().await.pid;
            let result = runtime.ensure_ready_for_model(Some("tiny")).await;
            assert_eq!(result.is_err(), always_fail);
            assert_eq!(
                fs::read_to_string(root.join("generate-count")).unwrap(),
                "2"
            );
            assert_ne!(runtime.status().await.pid, first_pid);
            assert!(runtime.status().await.recovery_attempted);
            assert_eq!(runtime.status().await.model_warmup_succeeded, !always_fail);
            assert!(root.join("logs/ollama-amx-failure.log").is_file());
            assert!(version.join("cpu-compatibility.json").is_file());
            assert_eq!(fs::read(&cuda).unwrap(), b"working CUDA");
            assert!(runtime.valid_active_runtime().await.unwrap().is_some());
            runtime.stop_owned_process().await;
            if !always_fail {
                let reopened = OllamaRuntime::new(cfg);
                assert!(reopened.valid_active_runtime().await.unwrap().is_some());
                reopened
                    .start_and_validate(&executable, None, false, "managed")
                    .await
                    .unwrap();
                reopened.ensure_ready_for_model(Some("tiny")).await.unwrap();
                assert!(reopened.status().await.model_warmup_succeeded);
                assert_eq!(
                    fs::read_to_string(root.join("generate-count")).unwrap(),
                    "3"
                );
                reopened.stop_owned_process().await;
            }
            assert!(!root.join("downloads").exists());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[tokio::test]
    async fn new_runtime_does_not_remove_another_instances_process_marker() {
        let root = std::env::temp_dir().join(format!("mlx-marker-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let marker = root.join("process.json");
        fs::write(&marker, b"other-instance-marker").unwrap();
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            models_dir: root.join("models"),
            base_url: DEFAULT_MANAGED_URL.into(),
            startup_timeout: Duration::from_secs(1),
            auto_install: false,
            auto_start: true,
        });
        runtime.stop_owned_process().await;
        assert_eq!(fs::read(&marker).unwrap(), b"other-instance-marker");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn orphan_recovery_http_peer() {
        let Ok(address) = std::env::var("MLX_OLLAMA_TEST_ORPHAN_ADDR") else {
            return;
        };
        let listener = std::net::TcpListener::bind(address).unwrap();
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut request = [0u8; 2048];
            let _ = std::io::Read::read(&mut socket, &mut request);
            let body = r#"{"version":"0.30.7"}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = std::io::Write::write_all(&mut socket, response.as_bytes());
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn orphan_recovery_requires_matching_endpoint_binary_and_dead_owner() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = port.local_addr().unwrap();
        drop(port);
        let executable = std::env::current_exe().unwrap();
        let mut peer = Command::new(&executable)
            .args(["--exact", "runtime::tests::orphan_recovery_http_peer"])
            .env("MLX_OLLAMA_TEST_ORPHAN_ADDR", address.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let root = std::env::temp_dir().join(format!("mlx-orphan-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            models_dir: root.join("models"),
            base_url: format!("http://{address}"),
            startup_timeout: Duration::from_secs(1),
            auto_install: false,
            auto_start: true,
        });
        for _ in 0..50 {
            if api_version(&runtime.client, &runtime.cfg.base_url)
                .await
                .is_ok()
            {
                break;
            }
            sleep(Duration::from_millis(30)).await;
        }
        assert!(api_version(&runtime.client, &runtime.cfg.base_url)
            .await
            .is_ok());
        let mut marker = ProcessMarker {
            pid: peer.id().unwrap(),
            executable_path: executable.display().to_string(),
            base_url: runtime.cfg.base_url.clone(),
            owner_pid: std::process::id(),
            started_at_epoch_ms: epoch_ms(),
        };
        let marker_path = root.join("process.json");
        write_json_atomic(&marker_path, &marker).unwrap();
        runtime.stop_owned_process().await;
        assert!(marker_path.exists());
        assert!(runtime.resolve_port_conflict(&executable).await.is_err());
        assert!(peer.try_wait().unwrap().is_none());
        marker.owner_pid = u32::MAX;
        marker.base_url = "http://127.0.0.1:1".into();
        write_json_atomic(&marker_path, &marker).unwrap();
        assert!(runtime.resolve_port_conflict(&executable).await.is_err());
        marker.base_url = runtime.cfg.base_url.clone();
        marker.executable_path = root.join("unrelated").display().to_string();
        write_json_atomic(&marker_path, &marker).unwrap();
        assert!(runtime.resolve_port_conflict(&executable).await.is_err());
        marker.executable_path = executable.display().to_string();
        write_json_atomic(&marker_path, &marker).unwrap();
        runtime.resolve_port_conflict(&executable).await.unwrap();
        tokio::time::timeout(Duration::from_secs(3), peer.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(!marker_path.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn chat_fails_fast_during_preparation_without_resetting_operation() {
        let root = std::env::temp_dir().join(format!("mlx-busy-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: DEFAULT_MANAGED_URL.into(),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: true,
            auto_start: true,
        });
        runtime
            .update_status(|s| {
                s.phase = RuntimePhase::Downloading;
                s.operation_id = Some("existing-operation".into());
                s.bytes_downloaded = 1024;
            })
            .await;
        let _held = runtime.operation_lock.lock().await;
        let result = tokio::time::timeout(
            Duration::from_millis(100),
            runtime.ensure_ready_for_model(Some("absent-model")),
        )
        .await
        .unwrap();
        assert!(result.unwrap_err().to_string().contains("em preparacao"));
        let state = runtime.status().await;
        assert_eq!(state.operation_id.as_deref(), Some("existing-operation"));
        assert_eq!(state.phase, RuntimePhase::Downloading);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn failed_reconnection_discards_cached_catalogue() {
        let root = std::env::temp_dir().join(format!("mlx-failed-refresh-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: DEFAULT_MANAGED_URL.into(),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: false,
            auto_start: false,
        });
        for route in ["/api/version", "/api/tags"] {
            let tags: crate::OllamaTagsResponse =
                serde_json::from_str(r#"{"models":[{"name":"tiny"}]}"#).unwrap();
            runtime.catalogue.write().await.models = tags.entries();
            assert_eq!(runtime.cached_models().await.len(), 1);
            let error = ProviderError::Unavailable {
                details: format!("{route} unavailable"),
            };
            runtime.finish_operation(Err(error)).await.unwrap_err();
            assert!(runtime.cached_models().await.is_empty());
            assert_eq!(runtime.status().await.phase, RuntimePhase::Failed);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn model_reasoning_is_cached_for_the_connected_version_and_digest() {
        use mlx_ollama_core::ReasoningEffort::{High, Low, Off, On};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let tags = r#"{"models":[{"name":"test:latest","digest":"a"}]}"#;
            let replacement = r#"{"models":[{"name":"test:latest","digest":"b"}]}"#;
            let replies = [
                ("GET /api/tags ", tags),
                ("POST /api/show ", r#"{"thinking":{"values":[false,true]}}"#),
                ("GET /api/tags ", tags),
                ("GET /api/tags ", replacement),
                (
                    "POST /api/show ",
                    r#"{"thinking":{"values":["low","high"]}}"#,
                ),
                ("GET /api/tags ", replacement),
                ("POST /api/show ", r#"{"capabilities":["completion"]}"#),
            ];
            for (route, body) in replies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut inbound = [0; 2048];
                let read = socket.read(&mut inbound).await.unwrap();
                assert!(String::from_utf8_lossy(&inbound[..read]).starts_with(route));
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
            }
        });
        let root = std::env::temp_dir().join(format!("mlx-reasoning-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: format!("http://{address}"),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(2),
            auto_install: false,
            auto_start: false,
        });
        assert!(runtime.cached_models().await.is_empty());
        assert_eq!(runtime.reasoning_capability("test:latest").await, None);
        for (version, selected, levels) in [
            ("0.30.7", Some("test:latest"), vec![Off, On]),
            ("0.30.7", None, vec![Off, On]),
            ("0.30.7", Some("test:latest"), vec![Low, High]),
            ("0.30.6", None, vec![]),
        ] {
            runtime
                .validate_serving_runtime(version.into(), selected)
                .await
                .unwrap();
            assert_eq!(
                runtime.reasoning_capability("test:latest").await,
                Some((levels, None))
            );
            assert!(!runtime.status().await.model_warmup_succeeded);
        }
        runtime.forget_model("test:latest").await;
        assert!(runtime.cached_models().await.is_empty());
        assert_eq!(runtime.reasoning_capability("test:latest").await, None);
        server.await.unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn cancelled_version_check_never_queries_the_catalogue() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = std::env::temp_dir().join(format!("mlx-cancel-version-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: false,
            auto_start: false,
        });
        runtime.cancel();
        let result = tokio::time::timeout(
            Duration::from_secs(1),
            runtime.validate_serving_runtime(MANAGED_OLLAMA_VERSION.into(), None),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        assert!(!root.exists());
    }

    #[tokio::test]
    async fn boot_checks_missing_model_without_loading_or_downloading_it() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 2048];
                let n = socket.read(&mut request).await.unwrap();
                assert!(String::from_utf8_lossy(&request[..n]).starts_with("GET /api/tags"));
                let body = r#"{"models":[]}"#;
                socket
                    .write_all(
                        format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
            }
        });
        let root = std::env::temp_dir().join(format!("mlx-model-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: format!("http://{address}"),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: false,
            auto_start: false,
        });
        runtime
            .validate_serving_runtime(MANAGED_OLLAMA_VERSION.into(), Some("qwen3.5:9b"))
            .await
            .unwrap();
        let state = runtime.status().await;
        assert!(state.provider_ready);
        assert_eq!(state.model_available, Some(false));
        assert!(matches!(
            runtime.validate_model("qwen3.5:9b").await,
            Err(ProviderError::ModelNotFound { .. })
        ));
        server.await.unwrap();
        // Both requests only list tags. Neither loads nor downloads the model.
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn custom_endpoints_must_never_bootstrap_a_local_runtime_implicitly() {
        assert!(managed_endpoint(DEFAULT_MANAGED_URL, false));
        assert!(!managed_endpoint("http://127.0.0.1:11434", false));
        assert!(!managed_endpoint("https://server.example.org", true));
        assert!(!managed_endpoint(
            "http://127.0.0.1:11438/reverse-proxy",
            true
        ));
        assert!(managed_endpoint("http://127.0.0.1:39113", true));
    }

    #[test]
    fn compatible_version_range_is_pinned() {
        assert!(version_is_compatible("0.30.0"));
        assert!(version_is_compatible("0.30.7"));
        assert!(!version_is_compatible("0.21.0"));
        assert!(!version_is_compatible("0.31.0"));
        for version in ["0.30.7-rc1", "0.30.7.1", "0.30", "unknown"] {
            assert!(!version_is_compatible(version));
        }
        assert!(require_compatible_version(MANAGED_OLLAMA_VERSION).is_ok());
    }

    // Catalogue presence must never bypass a failed or not-yet-attempted warmup.
    #[tokio::test]
    async fn cached_catalogue_presence_does_not_skip_model_warmup() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let version = r#"{"version":"0.30.7"}"#;
            let tags = r#"{"models":[{"name":"tiny"}]}"#;
            let failure = r#"{"error":"permanent runner failure"}"#;
            let ok = r#"{"done":true,"response":""}"#;
            // One generate per failed call, including incomplete HTTP 200 replies.
            let replies = [
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("POST /api/generate ", "500 Internal Server Error", failure),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("POST /api/generate ", "500 Internal Server Error", failure),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("POST /api/generate ", "200 OK", r#"{"done":false}"#),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                (
                    "POST /api/generate ",
                    "200 OK",
                    r#"{"done":true,"error":"runner failed"}"#,
                ),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("POST /api/generate ", "200 OK", ok),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "503 Service Unavailable", failure),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/tags ", "200 OK", tags),
                ("POST /api/generate ", "200 OK", ok),
                ("GET /api/version ", "200 OK", version),
                ("POST /api/chat ", "200 OK", ok),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/version ", "200 OK", version),
                ("POST /api/chat ", "200 OK", ok),
                ("GET /api/version ", "200 OK", version),
                ("GET /api/version ", "200 OK", version),
                ("POST /api/chat ", "503 Service Unavailable", failure),
            ];
            let mut chats = [
                (true, None),
                (true, Some(serde_json::json!("low"))),
                (false, None),
            ]
            .into_iter();
            for (route, status, body) in replies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let n = socket.read(&mut buffer).await.unwrap();
                    assert!(n > 0, "incomplete HTTP request");
                    request.extend_from_slice(&buffer[..n]);
                    if let Some(end) = request.windows(4).position(|part| part == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&request[..end]);
                        let length = headers
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                if name.eq_ignore_ascii_case("content-length") {
                                    value.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            if route == "POST /api/chat " {
                                let payload: serde_json::Value =
                                    serde_json::from_slice(&request[end + 4..]).unwrap();
                                let (stream, think) = chats.next().unwrap();
                                assert_eq!(payload["stream"], stream);
                                assert_eq!(payload.get("think"), think.as_ref());
                            }
                            break;
                        }
                    }
                }
                assert!(String::from_utf8_lossy(&request).starts_with(route));
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let root = std::env::temp_dir().join(format!("mlx-warmup-test-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            models_dir: root.join("models"),
            base_url: format!("http://{address}"),
            startup_timeout: Duration::from_secs(2),
            auto_install: false,
            auto_start: false,
        });
        runtime.prepare(Some("tiny".into())).await.unwrap();
        assert_eq!(runtime.status().await.model_available, Some(true));
        assert!(!runtime.status().await.model_warmup_succeeded);
        for reason in [
            "permanent runner failure",
            "permanent runner failure",
            "sem confirmacao",
            "runner failed",
        ] {
            let error = runtime
                .ensure_ready_for_model(Some("tiny"))
                .await
                .unwrap_err();
            assert!(error.to_string().contains(reason), "{error}");
            let state: OllamaRuntimeStatus =
                serde_json::from_slice(&fs::read(root.join("runtime-state.json")).unwrap())
                    .unwrap();
            assert!(state.provider_ready);
            assert_eq!(state.model_available, Some(true));
            assert!(!state.model_warmup_succeeded);
            assert_eq!(state.phase, RuntimePhase::Degraded);
            assert_eq!(state.step, "model_validation_failed");
            assert!(state.error.unwrap().contains(reason));
        }
        runtime.ensure_ready_for_model(Some("tiny")).await.unwrap();
        assert!(runtime.status().await.model_warmup_succeeded);
        assert!(runtime.status().await.error.is_none());
        // The successful cache avoids a redundant warmup, but still checks version.
        runtime.ensure_ready_for_model(Some("tiny")).await.unwrap();
        runtime
            .record_chat_failure("other", StatusCode::INTERNAL_SERVER_ERROR)
            .await;
        assert!(runtime.status().await.model_warmup_succeeded);
        runtime
            .record_chat_failure("tiny", StatusCode::INTERNAL_SERVER_ERROR)
            .await;
        let state = runtime.status().await;
        assert!(!state.model_warmup_succeeded);
        assert!(state.provider_ready);
        assert_eq!(state.phase, RuntimePhase::Degraded);
        assert_eq!(state.step, "model_inference_failed");
        assert!(state.error.unwrap().contains("HTTP 500"));
        assert_eq!(runtime.cached_models().await.len(), 1);
        runtime
            .ensure_ready_for_model(Some("other"))
            .await
            .unwrap_err();
        assert!(runtime.cached_models().await.is_empty());
        assert_eq!(runtime.status().await.model_available, None);

        // Headers alone still use the local runtime, including warmup and 5xx invalidation.
        let provider = crate::OllamaProvider {
            cfg: crate::OllamaProviderConfig {
                base_url: format!("http://{address}"),
                ..Default::default()
            },
            client: runtime.client.clone(),
            runtime: std::sync::Arc::new(runtime),
        };
        let profile = crate::RuntimeProviderConfig {
            api_key: Some("test".into()),
            ..Default::default()
        };
        let message = crate::ChatMessage::text(crate::MessageRole::User, "Hello");
        // Switching effort must not rewarm the same model or force an omitted think value.
        for reasoning_effort in [None, Some(crate::ReasoningEffort::Low)] {
            let options = crate::GenerationOptions {
                reasoning_effort,
                ..Default::default()
            };
            provider
                .begin_chat_stream("tiny", std::slice::from_ref(&message), &options)
                .await
                .unwrap();
        }
        provider
            .do_chat(
                "tiny",
                &[message],
                &Default::default(),
                None,
                Some(&profile),
            )
            .await
            .unwrap_err();
        let state = provider.runtime_status().await;
        assert!(!state.model_warmup_succeeded);
        assert_eq!(state.step, "model_inference_failed");
        assert!(state.error.unwrap().contains("HTTP 503"));
        tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .unwrap()
            .unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn cached_ready_rechecks_server_version_before_using_model() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut b = [0u8; 2048];
            let n = socket.read(&mut b).await.unwrap();
            assert!(String::from_utf8_lossy(&b[..n]).starts_with("GET /api/version"));
            let body = r#"{"version":"0.16.2"}"#;
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        });
        let root = std::env::temp_dir().join(format!("mlx-version-test-{}", Uuid::new_v4()));
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            models_dir: root.join("models"),
            base_url: format!("http://{address}"),
            startup_timeout: Duration::from_secs(2),
            auto_install: false,
            auto_start: false,
        });
        runtime
            .update_status(|s| {
                s.provider_ready = true;
                s.model_warmup_succeeded = true;
            })
            .await;
        let error = runtime
            .ensure_ready_for_model(Some("unavailable-model"))
            .await
            .unwrap_err();
        assert!(is_incompatible_server_version(&error));
        let state = runtime.status().await;
        assert!(!state.provider_ready);
        assert!(!state.model_warmup_succeeded);
        assert_eq!(state.phase, RuntimePhase::Failed);
        assert_eq!(state.installed_version.as_deref(), Some("0.16.2"));
        assert!(state.error.unwrap().contains("0.16.2"));
        server.await.unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn external_endpoint_checks_version_and_tags_without_loading_model_or_bootstrapping_locally(
    ) {
        for version in [MANAGED_OLLAMA_VERSION, "0.16.2"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let compatible = version == MANAGED_OLLAMA_VERSION;
            let server = tokio::spawn(async move {
                let mut replies =
                    vec![("GET /api/version ", serde_json::json!({"version":version}))];
                if compatible {
                    replies.push((
                        "GET /api/tags ",
                        serde_json::json!({"models":[{"name":"tiny"}]}),
                    ));
                }
                for (route, payload) in replies {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut buf = [0u8; 2048];
                    let n = socket.read(&mut buf).await.unwrap();
                    assert!(String::from_utf8_lossy(&buf[..n]).starts_with(route));
                    let body = payload.to_string();
                    let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    socket.write_all(reply.as_bytes()).await.unwrap();
                }
            });
            let root = std::env::temp_dir().join(format!("mlx-external-ollama-{}", Uuid::new_v4()));
            let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
                root: root.clone(),
                models_dir: root.join("models"),
                base_url: format!("http://{address}"),
                startup_timeout: Duration::from_secs(2),
                auto_install: true,
                auto_start: false,
            });
            let result = runtime.prepare(Some("tiny".into())).await;
            let state = runtime.status().await;
            if compatible {
                result.unwrap();
                assert_eq!(state.phase, RuntimePhase::Ready);
                assert_eq!(state.model_available, Some(true));
                assert_eq!(runtime.cached_models().await[0].id, "tiny");
                assert_eq!(runtime.cached_models().await.len(), 1);
                runtime.forget_model("tiny").await;
                assert!(runtime.cached_models().await.is_empty());
            } else {
                assert!(is_incompatible_server_version(&result.unwrap_err()));
                assert_eq!(state.phase, RuntimePhase::Failed);
            }
            assert_eq!(state.provider_ready, compatible);
            assert_eq!(state.external_server_version.as_deref(), Some(version));
            assert!(state.external_server_detected);
            assert_eq!(state.process_origin, "external");
            assert!(state.executable_path.is_none() && state.pid.is_none());
            for file in ["install.lock", "process.json", "active.json", "models"] {
                assert!(!root.join(file).exists());
            }
            tokio::time::timeout(Duration::from_secs(2), server)
                .await
                .unwrap()
                .unwrap();
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn isolated_runtime_fallback_only_matches_server_version_errors() {
        let incompatible = ProviderError::Unavailable {
            details: "servidor Ollama iniciou na versao 0.21.0, fora do intervalo compativel"
                .to_string(),
        };
        let network = ProviderError::Unavailable {
            details: "servidor Ollama nao respondeu".to_string(),
        };
        assert!(is_incompatible_server_version(&incompatible));
        assert!(!is_incompatible_server_version(&network));
    }

    #[test]
    fn parses_gpu_and_cpu_discovery_lines() {
        let gpu = parse_compute_backend(
            r#"time=... level=INFO msg="inference compute" id=GPU-1 library=CUDA compute=12.0 description="NVIDIA GeForce RTX 5070" total="11.9 GiB""#,
        )
        .unwrap();
        assert_eq!(gpu.0, "CUDA");
        assert_eq!(gpu.1.as_deref(), Some("NVIDIA GeForce RTX 5070"));
        assert!(gpu.2.unwrap() > 11_000_000_000);

        let cpu = parse_compute_backend(
            r#"time=... level=INFO msg="inference compute" id=cpu library=cpu total="0 B""#,
        )
        .unwrap();
        assert_eq!(cpu.0, "cpu");
        assert_eq!(cpu.2, Some(0));
        assert!(is_accelerated_backend(&gpu.0));
        assert!(!is_accelerated_backend(&cpu.0));
        assert!(!is_accelerated_backend("unknown"));
    }

    #[test]
    fn rejects_zip_path_traversal() {
        let root = std::env::temp_dir().join(format!("mlx-ollama-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("bad.zip");
        for name in ["../escape.txt", "/absolute.txt", "C:/absolute.txt"] {
            let file = File::create(&archive).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"bad").unwrap();
            writer.finish().unwrap();
            assert!(extract_zip(&archive, &root.join("out")).is_err(), "{name}");
        }
        assert!(!root.join("escape.txt").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn failed_activation_restores_the_previous_directory() {
        let root = std::env::temp_dir().join(format!("mlx-rollback-{}", Uuid::new_v4()));
        let installed = root.join(MANAGED_OLLAMA_VERSION);
        fs::create_dir_all(&installed).unwrap();
        fs::write(installed.join("probe"), b"previous").unwrap();
        activate_runtime_dir(&root.join("missing"), &installed)
            .await
            .unwrap_err();
        assert_eq!(fs::read(installed.join("probe")).unwrap(), b"previous");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn runtime_activation_waits_for_windows_to_release_the_payload() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

        let root = std::env::temp_dir().join(format!("mlx-activation-{}", Uuid::new_v4()));
        let payload = root.join("payload");
        let destination = root.join("0.30.7");
        fs::create_dir_all(&payload).unwrap();
        fs::write(payload.join("probe"), b"verified").unwrap();
        let handle = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&payload)
            .unwrap();
        assert!(fs::rename(&payload, &destination).is_err());
        let unlock = tokio::spawn(async move {
            sleep(Duration::from_millis(90)).await;
            drop(handle);
        });
        rename_runtime_dir(&payload, &destination).await.unwrap();
        unlock.await.unwrap();
        assert_eq!(fs::read(destination.join("probe")).unwrap(), b"verified");
        let missing = rename_runtime_dir(&payload, &destination)
            .await
            .unwrap_err();
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn atomic_state_replace_overwrites_previous_manifest() {
        let root = std::env::temp_dir().join(format!("mlx-ollama-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("runtime-state.json");
        write_json_atomic(&path, &serde_json::json!({"phase": "ready"})).unwrap();
        write_json_atomic(&path, &serde_json::json!({"phase": "failed"})).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(value["phase"], "failed");
        let blocked = root.join("directory.json");
        fs::create_dir(&blocked).unwrap();
        assert!(write_json_atomic(&blocked, &value).is_err());
        assert!(blocked.is_dir());
        assert!(fs::read_dir(&root)
            .unwrap()
            .flatten()
            .all(|entry| !entry.file_name().to_string_lossy().contains(".tmp-")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn runtime_http_timeout_allows_slow_initial_model_loads() {
        assert_eq!(
            runtime_http_timeout(Duration::from_secs(15)),
            Duration::from_secs(180)
        );
        assert_eq!(
            runtime_http_timeout(Duration::from_secs(240)),
            Duration::from_secs(240)
        );
    }

    #[test]
    fn cancellation_does_not_remove_previous_active_runtime() {
        let root = std::env::temp_dir().join(format!("mlx-ollama-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let active = root.join("active.json");
        fs::write(&active, b"previous-valid-runtime").unwrap();
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: DEFAULT_MANAGED_URL.to_string(),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: true,
            auto_start: true,
        });
        runtime.cancel();
        assert!(runtime.ensure_not_cancelled().is_err());
        assert_eq!(fs::read(&active).unwrap(), b"previous-valid-runtime");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn interrupted_download_cleans_staging_and_preserves_active_manifest() {
        static ENV_LOCK: OnceLock<StdMutex<()>> = OnceLock::new();
        let _guard = ENV_LOCK.get_or_init(|| StdMutex::new(())).lock().unwrap();
        let root = std::env::temp_dir().join(format!("mlx-ollama-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let active = root.join("active.json");
        fs::write(&active, b"previous-valid-runtime").unwrap();
        drop(_guard);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 2048];
            let _ = stream.read(&mut request).await;
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 10485760\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let chunk = vec![7_u8; 64 * 1024];
            for _ in 0..160 {
                if stream.write_all(&chunk).await.is_err() {
                    break;
                }
                sleep(Duration::from_millis(5)).await;
            }
        });

        std::env::set_var(
            "APP_OLLAMA_RUNTIME_URL",
            format!("http://{address}/ollama.zip"),
        );
        let runtime = OllamaRuntime::new(OllamaRuntimeConfig {
            root: root.clone(),
            base_url: DEFAULT_MANAGED_URL.to_string(),
            models_dir: root.join("models"),
            startup_timeout: Duration::from_secs(1),
            auto_install: true,
            auto_start: true,
        });
        let operation = {
            let runtime = runtime.clone();
            tokio::spawn(async move { runtime.install_or_update(None).await })
        };
        sleep(Duration::from_millis(35)).await;
        runtime.cancel();
        let result = operation.await.unwrap();
        std::env::remove_var("APP_OLLAMA_RUNTIME_URL");
        let _ = server.await;

        assert!(result.is_err());
        assert_eq!(fs::read(&active).unwrap(), b"previous-valid-runtime");
        let staging = root.join("staging");
        assert!(!staging.exists() || fs::read_dir(staging).unwrap().flatten().next().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_job_object_terminates_owned_child_on_close() {
        let mut independent = Command::new("ping.exe");
        silence_console(&mut independent);
        let mut other = independent
            .args(["127.0.0.1", "-n", "30"])
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut command = Command::new("cmd.exe");
        silence_console(&mut command);
        command
            .args(["/C", "ping 127.0.0.1 -n 30 >NUL"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = command.spawn().unwrap();
        let job = attach_kill_on_close_job(&child).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let _status = tokio::time::timeout(Duration::from_secs(3), child.wait())
            .await
            .expect("child must terminate when the job handle closes")
            .unwrap();
        assert!(other.try_wait().unwrap().is_none());
        other.kill().await.unwrap();
    }
}
