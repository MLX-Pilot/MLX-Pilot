use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use mlx_ollama_core::{
    ChatMessage, ChatRequest, ChatResponse, MessageRole, ModelDescriptor, ModelProvider,
    ProviderError, TokenUsage,
};
use reqwest::Url;
use serde_json::{json, Value};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, MutexGuard, OnceCell};
use tokio::task;
use tokio::time::sleep;
use tracing::{debug, info, warn};

mod metadata;
mod provision;
pub use metadata::is_sidecar as is_gguf_sidecar;
use provision::EngineVariant;

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11439";

#[derive(Debug, Clone)]
pub struct LlamaCppProviderConfig {
    pub models_dir: PathBuf,
    pub server_binary: String,
    pub base_url: String,
    pub timeout: Duration,
    pub startup_timeout: Duration,
    pub auto_start: bool,
    pub auto_install: bool,
    pub context_size: u32,
    pub gpu_layers: i32,
    pub extra_args: Vec<String>,
}

impl Default for LlamaCppProviderConfig {
    fn default() -> Self {
        Self {
            models_dir: default_models_dir(),
            server_binary: "llama-server".to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(900),
            startup_timeout: Duration::from_secs(45),
            auto_start: true,
            auto_install: true,
            context_size: 16384,
            gpu_layers: 999,
            extra_args: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct ServerState {
    child: Option<Child>,
    #[cfg(windows)]
    _job: Option<std::os::windows::io::OwnedHandle>,
    model_path: Option<PathBuf>,
    projector: Option<(PathBuf, u64, Option<std::time::SystemTime>)>,
    model_name: Option<String>,
    context_size: u32,
}

#[derive(Debug, Clone)]
pub struct LlamaCppProvider {
    cfg: LlamaCppProviderConfig,
    client: reqwest::Client,
    state: Arc<Mutex<ServerState>>,
    binary: Arc<OnceCell<String>>,
    reasoning_templates: Arc<metadata::TemplateCache>,
}

/// Keep exclusive ownership of the server until the HTTP body closes.
pub struct LlamaCppChat<'a> {
    response: reqwest::Response,
    _server: MutexGuard<'a, ServerState>,
    model_path: PathBuf,
    started: Instant,
}

impl LlamaCppChat<'_> {
    pub fn response_mut(&mut self) -> &mut reqwest::Response {
        &mut self.response
    }
}

impl LlamaCppProvider {
    pub fn new(cfg: LlamaCppProviderConfig) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(cfg.timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            cfg,
            client,
            state: Arc::new(Mutex::new(ServerState::default())),
            binary: Arc::new(OnceCell::new()),
            reasoning_templates: Arc::default(),
        }
    }

    pub fn config(&self) -> &LlamaCppProviderConfig {
        &self.cfg
    }

    /// Prepare and validate the engine binary without starting a model server.
    /// A llama.cpp server is started lazily only after the user selects a GGUF model.
    pub async fn prepare_runtime(&self) -> Result<String, ProviderError> {
        if !self.cfg.auto_start {
            let endpoint = Url::parse(self.cfg.base_url.trim()).map_err(|err| {
                ProviderError::InvalidRequest {
                    details: format!("APP_LLAMACPP_BASE_URL invalido: {err}"),
                }
            })?;
            if !matches!(endpoint.scheme(), "http" | "https")
                || !endpoint.username().is_empty()
                || endpoint.password().is_some()
                || endpoint.query().is_some()
                || endpoint.fragment().is_some()
                || endpoint.origin().ascii_serialization() == DEFAULT_BASE_URL
            {
                return Err(ProviderError::Unavailable {
                    details: "auto_start=false requires an explicit non-default llama.cpp endpoint"
                        .into(),
                });
            }
            if !self.ping_server().await {
                return Err(ProviderError::Unavailable {
                    details: "External llama.cpp endpoint did not respond".into(),
                });
            }
            return Ok(endpoint.origin().ascii_serialization());
        }
        self.binary
            .get_or_try_init(|| async {
                tokio::time::timeout(self.cfg.startup_timeout, self.ensure_server_binary())
                    .await
                    .map_err(|_| ProviderError::Timeout {
                        seconds: self.cfg.startup_timeout.as_secs(),
                    })?
            })
            .await
            .cloned()
    }

    pub fn prepared_binary(&self) -> Option<String> {
        self.binary.get().cloned()
    }

    pub fn is_local_endpoint(&self) -> bool {
        Url::parse(&self.cfg.base_url)
            .ok()
            .is_some_and(|url| matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    }

    fn explicit_projector(&self) -> Option<PathBuf> {
        self.cfg.extra_args.iter().enumerate().find_map(|(i, arg)| {
            if arg == "--mmproj" {
                self.cfg.extra_args.get(i + 1).map(PathBuf::from)
            } else {
                arg.strip_prefix("--mmproj=").map(PathBuf::from)
            }
        })
    }

    pub async fn may_use_vision(&self, model: &str) -> bool {
        if !self.is_local_endpoint() {
            return false;
        }
        if !self.cfg.auto_start {
            return self.server_accepts_images().await;
        }
        let Ok(path) = self.resolve_model_path(model).await else {
            return false;
        };
        self.explicit_projector()
            .or_else(|| companion_projector(&path))
            .is_some_and(|path| metadata::is_vision_projector(&path))
    }

    async fn server_accepts_images(&self) -> bool {
        let url = format!("{}/props", self.cfg.base_url.trim_end_matches('/'));
        let Ok(response) = self
            .client
            .get(url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        else {
            return false;
        };
        if !response.status().is_success() {
            return false;
        }
        response.json::<Value>().await.ok().is_some_and(|props| {
            props.pointer("/modalities/vision").and_then(Value::as_bool) == Some(true)
        })
    }

    async fn ensure_ready_for_model(
        &self,
        state: &mut ServerState,
        model_path: &Path,
        context_size: u32,
    ) -> Result<String, ProviderError> {
        self.refresh_child_state_locked(state).await?;

        let expected_model = model_path
            .file_name()
            .and_then(|value| value.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| model_path.display().to_string());

        if !self.cfg.auto_start {
            self.prepare_runtime().await?;
            return Ok(expected_model);
        }

        let explicit = self.explicit_projector();
        let projector = explicit.clone().or_else(|| companion_projector(model_path));
        let identity = projector.as_ref().and_then(|path| {
            let metadata = path.metadata().ok()?;
            Some((path.clone(), metadata.len(), metadata.modified().ok()))
        });
        if state.model_path.as_deref() == Some(model_path)
            && state.projector == identity
            && state.context_size == context_size
            && self.managed_server_ready(state).await?
        {
            return Ok(state
                .model_name
                .clone()
                .unwrap_or_else(|| expected_model.clone()));
        }

        if state.child.is_some() {
            self.stop_child_locked(state).await?;
        }

        let (host, port) = extract_host_port(&self.cfg.base_url)?;
        let reserved = tokio::net::TcpListener::bind((host.as_str(), port))
            .await
            .map_err(|error| ProviderError::Unavailable {
                details: format!("Cannot reserve llama.cpp port {port}: {error}"),
            })?;
        let server_binary = self.prepare_runtime().await?;
        // A cancelled or failed cold start drops the provisional child and its Windows job.
        let mut pending = ServerState::default();
        self.spawn_server_locked(
            &mut pending,
            &server_binary,
            model_path,
            &expected_model,
            context_size,
            reserved,
        )
        .await?;
        pending.projector = identity;

        self.wait_for_server(&mut pending).await?;
        *state = pending;
        Ok(expected_model)
    }

    /// Resolve an already installed engine without downloading or starting a model.
    /// The doctor and startup use the same candidates, including the per-user GPU cache.
    pub async fn installed_runtime_binary(&self) -> Option<String> {
        let configured = self.cfg.server_binary.trim();
        let bundled;
        let selected = if matches!(configured, "" | "llama-server" | "llama-server.exe") {
            bundled = default_llama_server_binary();
            &bundled
        } else {
            configured
        };
        find_installed_runtime_binary(
            selected,
            &provision::engine_cache_dir(),
            provision::detect_variant(),
        )
        .await
    }

    async fn ensure_server_binary(&self) -> Result<String, ProviderError> {
        if let Some(binary) = self.installed_runtime_binary().await {
            return Ok(binary);
        }
        let configured = self.cfg.server_binary.trim();
        if !configured.is_empty() && !matches!(configured, "llama-server" | "llama-server.exe") {
            return Err(ProviderError::Unavailable {
                details: format!("llama-server configurado nao esta executavel: {configured}"),
            });
        }
        let variant = provision::detect_variant();
        if variant != EngineVariant::Cpu && self.cfg.auto_install {
            match provision::provision_variant(variant).await {
                Ok(path) => {
                    let candidate = path.display().to_string();
                    if command_available(&candidate).await {
                        info!(
                            "engine acelerado '{}' provisionado em {candidate}",
                            variant.slug()
                        );
                        return Ok(candidate);
                    }
                    warn!(
                        "engine '{}' provisionado mas nao executavel; caindo para CPU",
                        variant.slug()
                    );
                }
                Err(error @ ProviderError::InvalidRequest { .. }) => return Err(error),
                Err(error) => warn!(
                    "provisionamento do engine '{}' falhou ({error}); caindo para CPU",
                    variant.slug()
                ),
            }
        }

        if !self.cfg.auto_install {
            return Err(ProviderError::Unavailable {
                details: format!(
                    "llama-server nao encontrado em '{}' e auto_install=false",
                    self.cfg.server_binary
                ),
            });
        }

        match provision::provision_variant(EngineVariant::Cpu).await {
            Ok(path) => {
                let candidate = path.display().to_string();
                if command_available(&candidate).await {
                    info!("engine CPU provisionado em {candidate}");
                    return Ok(candidate);
                }
            }
            Err(error @ ProviderError::InvalidRequest { .. }) => return Err(error),
            Err(error) => warn!("provisionamento do engine CPU falhou ({error})"),
        }

        // Last resort for platforms without prebuilt auto-provisioning (e.g. brew on macOS).
        self.install_llamacpp().await?;
        if command_available("llama-server").await {
            return Ok("llama-server".to_string());
        }

        Err(ProviderError::Unavailable {
            details: "nao foi possivel obter um binario llama-server (CPU ou GPU)".to_string(),
        })
    }

    async fn install_llamacpp(&self) -> Result<(), ProviderError> {
        if cfg!(target_os = "macos") && tool_available("brew").await {
            run_command("brew", &["install", "llama.cpp"], Duration::from_secs(1800)).await?;
            return Ok(());
        }

        if cfg!(target_os = "windows") && tool_available("winget").await {
            let _ = run_command(
                "winget",
                &[
                    "install",
                    "--id",
                    "ggml.llama.cpp",
                    "-e",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--silent",
                ],
                Duration::from_secs(1800),
            )
            .await;

            if command_available(self.cfg.server_binary.trim()).await
                || command_available("llama-server").await
            {
                return Ok(());
            }
        }

        Err(ProviderError::Unavailable {
            details:
                "nao foi possivel instalar llama.cpp automaticamente neste sistema. Configure APP_LLAMACPP_SERVER_BINARY com um binario existente."
                    .to_string(),
        })
    }

    async fn spawn_server_locked(
        &self,
        state: &mut ServerState,
        binary: &str,
        model_path: &Path,
        model_name: &str,
        context_size: u32,
        reserved: tokio::net::TcpListener,
    ) -> Result<(), ProviderError> {
        let (host, port) = extract_host_port(&self.cfg.base_url)?;
        let log_path = std::env::temp_dir().join("mlx-pilot-llamacpp.log");
        let stdout_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .ok();
        let stderr_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .ok();

        let mut command = Command::new(binary);
        silence_console(&mut command);
        command
            .arg("--host")
            .arg(&host)
            .arg("--port")
            .arg(port.to_string())
            .arg("-m")
            .arg(model_path)
            .arg("-c")
            .arg(context_size.to_string())
            .arg("-ngl")
            .arg(self.cfg.gpu_layers.to_string())
            .kill_on_drop(true);

        #[cfg(windows)]
        if [
            "LLAMA_ARG_BATCH",
            "LLAMA_ARG_UBATCH",
            "LLAMA_ARG_DEVICE",
            "LLAMA_ARG_N_GPU_LAYERS",
        ]
        .iter()
        .all(|key| std::env::var_os(key).is_none())
        {
            configure_vulkan_prefill(&mut command, binary, &self.cfg).await;
        }
        if let Some(projector) = self
            .explicit_projector()
            .is_none()
            .then(|| companion_projector(model_path))
            .flatten()
        {
            command.arg("--mmproj").arg(projector);
        }
        command.args(&self.cfg.extra_args);

        match stdout_file {
            Some(file) => {
                command.stdout(Stdio::from(file));
            }
            None => {
                command.stdout(Stdio::null());
            }
        }

        match stderr_file {
            Some(file) => {
                command.stderr(Stdio::from(file));
            }
            None => {
                command.stderr(Stdio::null());
            }
        }

        debug!(
            "starting llama.cpp server: binary={} model={} host={} port={}",
            binary,
            model_path.display(),
            host,
            port
        );

        drop(reserved);
        let child = command.spawn().map_err(|source| ProviderError::Io {
            context: format!("falha iniciando '{binary}' para {}", model_path.display()),
            source,
        })?;

        #[cfg(windows)]
        {
            state._job = Some(mlx_ollama_core::windows_job::attach_kill_on_close_job(
                &child,
            )?);
        }
        state.child = Some(child);
        state.model_path = Some(model_path.to_path_buf());
        state.model_name = Some(model_name.to_string());
        state.context_size = context_size;

        Ok(())
    }

    async fn stop_child_locked(&self, state: &mut ServerState) -> Result<(), ProviderError> {
        if let Some(child) = state.child.as_mut() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }

        *state = ServerState::default();
        Ok(())
    }

    async fn refresh_child_state_locked(
        &self,
        state: &mut ServerState,
    ) -> Result<(), ProviderError> {
        let mut exited = false;
        if let Some(child) = state.child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    warn!("llama.cpp server process exited with status: {status}");
                    exited = true;
                }
                Ok(None) => {}
                Err(source) => {
                    return Err(ProviderError::Io {
                        context: "falha verificando processo llama.cpp".to_string(),
                        source,
                    });
                }
            }
        }

        if exited {
            *state = ServerState::default();
        }

        Ok(())
    }

    async fn managed_server_ready(&self, state: &mut ServerState) -> Result<bool, ProviderError> {
        let healthy = self.ping_server().await;
        self.refresh_child_state_locked(state).await?;
        if state.child.is_none() {
            return Err(ProviderError::Unavailable {
                details: "Managed llama.cpp process exited before readiness".into(),
            });
        }
        Ok(healthy)
    }

    async fn wait_for_server(&self, state: &mut ServerState) -> Result<(), ProviderError> {
        let timeout = self.cfg.startup_timeout.max(Duration::from_secs(2));
        tokio::time::timeout(timeout, async {
            while !self.managed_server_ready(state).await? {
                sleep(Duration::from_millis(450)).await;
            }
            Ok(())
        })
        .await
        .map_err(|_| ProviderError::Unavailable {
            details: format!("llama.cpp server nao respondeu em {}s", timeout.as_secs()),
        })?
    }

    async fn ping_server(&self) -> bool {
        let client = match reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()
        {
            Ok(client) => client,
            Err(_) => return false,
        };

        let health_url = format!("{}/health", self.cfg.base_url.trim_end_matches('/'));
        if let Ok(response) = client.get(&health_url).send().await {
            if response.status().is_success() {
                return true;
            }
        }

        let models_url = format!("{}/v1/models", self.cfg.base_url.trim_end_matches('/'));
        client
            .get(models_url)
            .send()
            .await
            .map(|response| response.status().is_success())
            .unwrap_or(false)
    }

    /// The GGUF name and embedded template, without loading weights or contacting the server.
    pub async fn reasoning_template(
        &self,
        model_id: &str,
    ) -> Option<(Option<String>, Option<String>)> {
        if !self.cfg.auto_start {
            return None;
        }
        if self.cfg.extra_args.iter().any(|arg| {
            matches!(
                arg.split('=').next(),
                Some(
                    "-m" | "--model"
                        | "--hf-repo"
                        | "-hf"
                        | "-hfr"
                        | "--hf-file"
                        | "-hff"
                        | "--model-url"
                        | "-mu"
                        | "--chat-template"
                        | "--chat-template-file"
                        | "--chat-template-kwargs"
                        | "--override-kv"
                        | "--no-jinja"
                        | "--reasoning"
                        | "-rea"
                        | "--reasoning-format"
                        | "--reasoning-budget"
                        | "--skip-chat-parsing"
                )
            )
        }) || [
            "LLAMA_ARG_MODEL",
            "LLAMA_ARG_HF_REPO",
            "LLAMA_ARG_HF_FILE",
            "LLAMA_ARG_MODEL_URL",
            "LLAMA_ARG_CHAT_TEMPLATE",
            "LLAMA_ARG_CHAT_TEMPLATE_FILE",
            "LLAMA_ARG_CHAT_TEMPLATE_KWARGS",
            "LLAMA_ARG_JINJA",
            "LLAMA_ARG_REASONING",
            "LLAMA_ARG_THINK",
            "LLAMA_ARG_THINK_BUDGET",
            "LLAMA_ARG_SKIP_CHAT_PARSING",
        ]
        .iter()
        .any(|variable| std::env::var_os(variable).is_some())
        {
            return Some((None, None));
        }
        let path = self.resolve_model_path(model_id).await.ok()?;
        if metadata::is_sidecar(&path) {
            return Some((None, None));
        }
        let cache = self.reasoning_templates.clone();
        Some(
            task::spawn_blocking(move || cache.read(path))
                .await
                .ok()?
                .unwrap_or_default(),
        )
    }

    async fn resolve_model_path(&self, model_id: &str) -> Result<PathBuf, ProviderError> {
        let trimmed = model_id.trim();
        if trimmed.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "model_id cannot be empty".to_string(),
            });
        }

        let candidate = PathBuf::from(trimmed);
        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            self.cfg.models_dir.join(candidate)
        };

        if !resolved.exists() || !resolved.is_file() {
            return Err(ProviderError::ModelNotFound {
                model_id: trimmed.to_string(),
            });
        }

        if !resolved
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case("gguf"))
            .unwrap_or(false)
        {
            return Err(ProviderError::InvalidRequest {
                details: format!(
                    "modelo '{}' nao e GGUF (llama.cpp requer .gguf)",
                    resolved.display()
                ),
            });
        }

        Ok(resolved)
    }

    async fn send_chat(
        &self,
        request: ChatRequest,
        stream: bool,
    ) -> Result<LlamaCppChat<'_>, ProviderError> {
        if request.messages.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "messages cannot be empty".to_string(),
            });
        }

        if !self.is_local_endpoint()
            && request
                .messages
                .iter()
                .any(|m| !m.attachments.is_empty() || !m.images.is_empty())
        {
            return Err(ProviderError::InvalidRequest {
                details: "Attachments require loopback llama.cpp".into(),
            });
        }
        let model_path = self.resolve_model_path(&request.model_id).await?;
        let context_size = request
            .options
            .context_window
            .unwrap_or(self.cfg.context_size);
        if !(512..=self.cfg.context_size.max(32768)).contains(&context_size) {
            return Err(ProviderError::InvalidRequest {
                details: format!("unsupported llama.cpp context window: {context_size}"),
            });
        }
        let mut server = self.state.lock().await;
        let model_name = self
            .ensure_ready_for_model(&mut server, &model_path, context_size)
            .await?;
        if request
            .messages
            .iter()
            .any(|message| !message.images.is_empty())
            && (!self.is_local_endpoint() || !self.server_accepts_images().await)
        {
            return Err(ProviderError::InvalidRequest {
                details: "llama.cpp did not confirm a visual model and projector".into(),
            });
        }
        let started = Instant::now();

        let endpoint = format!(
            "{}/v1/chat/completions",
            self.cfg.base_url.trim_end_matches('/')
        );

        let mut payload = json!({
            "model": model_name,
            "messages": request.messages.iter().map(|entry| json!({
                "role": match entry.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "tool",
                },
                "content": entry.openai_content(),
            })).collect::<Vec<_>>(),
            "temperature": request.options.temperature,
            "max_tokens": request.options.max_tokens,
            "top_p": request.options.top_p,
            "stream": stream,
        });
        if stream {
            payload["stream_options"] = json!({"include_usage": true});
            if self.cfg.auto_start {
                // Writes between prompt batches let llama-server notice a dropped stream before decode.
                payload["return_progress"] = json!(true);
            }
        }
        if !request.options.stop.is_empty() {
            payload["stop"] = json!(request.options.stop);
        }
        if let Some(kwargs) = request.options.chat_template_kwargs() {
            payload["chat_template_kwargs"] = kwargs;
        }
        if request.options.json_mode == Some(true) {
            payload["response_format"] = json!({"type": "json_object"});
        }

        let response = self
            .client
            .post(&endpoint)
            .json(&payload)
            .send()
            .await
            .map_err(|source| ProviderError::Io {
                context: "falha consultando llama.cpp /v1/chat/completions".to_string(),
                source: io::Error::other(source.to_string()),
            })?;

        let status = response.status();
        if !status.is_success() {
            let raw = read_response(response).await?;
            return Err(ProviderError::Unavailable {
                details: format!("llama.cpp retornou HTTP {status}: {}", raw.trim()),
            });
        }
        Ok(LlamaCppChat {
            response,
            _server: server,
            model_path,
            started,
        })
    }

    pub async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> Result<LlamaCppChat<'_>, ProviderError> {
        self.send_chat(request, true).await
    }
}

async fn read_response(response: reqwest::Response) -> Result<String, ProviderError> {
    response.text().await.map_err(|source| ProviderError::Io {
        context: "falha lendo resposta llama.cpp".to_string(),
        source: io::Error::other(source.to_string()),
    })
}

impl LlamaCppProvider {
    pub async fn list_models_in(&self, root: &Path) -> Result<Vec<ModelDescriptor>, ProviderError> {
        if !root.exists() {
            std::fs::create_dir_all(root).map_err(|source| ProviderError::Io {
                context: format!("creating models directory {}", root.display()),
                source,
            })?;
            return Ok(Vec::new());
        }

        let root = root.to_owned();
        let files = task::spawn_blocking(move || discover_model_files(&root, "gguf"))
            .await
            .map_err(|error| ProviderError::Io {
                context: "joining llama.cpp model discovery task".to_string(),
                source: io::Error::other(error.to_string()),
            })?
            .map_err(|source| ProviderError::Io {
                context: format!("reading models directory {}", self.cfg.models_dir.display()),
                source,
            })?;

        let mut models = files
            .into_iter()
            .map(|path| {
                let id = path
                    .strip_prefix(&self.cfg.models_dir)
                    .map(|value| value.display().to_string())
                    .unwrap_or_else(|_| {
                        path.canonicalize()
                            .unwrap_or_else(|_| path.clone())
                            .display()
                            .to_string()
                    });

                let name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| id.clone());

                ModelDescriptor {
                    id,
                    name,
                    provider: self.provider_id().to_string(),
                    path: path.display().to_string(),
                    is_available: true,
                    agent_tool_mode: None,
                    agent_tool_reason: None,
                    agent_recommended: false,
                }
            })
            .collect::<Vec<_>>();

        models.sort_by_key(|left| left.name.to_lowercase());
        Ok(models)
    }
}

#[async_trait]
impl ModelProvider for LlamaCppProvider {
    fn provider_id(&self) -> &'static str {
        "llamacpp"
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        self.list_models_in(&self.cfg.models_dir).await
    }

    async fn chat_with_deltas(
        &self,
        request: mlx_ollama_core::ChatToolsRequest,
        _runtime: Option<mlx_ollama_core::RuntimeProviderConfig>,
        on_delta: mlx_ollama_core::ChatDeltaCallback<'_>,
    ) -> Result<ChatResponse, ProviderError> {
        if !request.tools.is_empty() {
            return Err(ProviderError::Unavailable {
                details: "This llama.cpp route does not support tool-calling".into(),
            });
        }
        let LlamaCppChat {
            response,
            _server,
            model_path,
            started,
        } = self
            .chat_stream(ChatRequest {
                model_id: request.model_id,
                messages: request.messages,
                options: request.options,
            })
            .await?;
        http_llm_provider::collect_openai_stream(
            response,
            model_path.display().to_string(),
            self.provider_id().into(),
            started,
            on_delta,
        )
        .await
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let LlamaCppChat {
            response,
            _server,
            model_path,
            started,
        } = self.send_chat(request, false).await?;
        let raw = read_response(response).await?;
        let body = serde_json::from_str::<Value>(&raw).map_err(|source| ProviderError::Io {
            context: "falha parseando JSON de resposta llama.cpp".to_string(),
            source: io::Error::other(source.to_string()),
        })?;

        let message = extract_chat_message(&body);
        let prompt_tokens = body
            .pointer("/usage/prompt_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let completion_tokens = body
            .pointer("/usage/completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_else(|| message.content.split_whitespace().count() as u64)
            as usize;
        let total_tokens =
            body.pointer("/usage/total_tokens")
                .and_then(Value::as_u64)
                .unwrap_or((prompt_tokens + completion_tokens) as u64) as usize;

        Ok(ChatResponse {
            model_id: model_path.display().to_string(),
            provider: self.provider_id().to_string(),
            message,
            usage: TokenUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens,
            },
            latency_ms: started.elapsed().as_millis() as u64,
            raw_output: Some(raw),
        })
    }
}

fn extract_chat_message(body: &Value) -> ChatMessage {
    let mut message = ChatMessage::text(MessageRole::Assistant, extract_chat_content(body));
    message.reasoning = ["reasoning_content", "reasoning"]
        .into_iter()
        .find_map(|key| {
            body["choices"][0]["message"][key]
                .as_str()
                .filter(|text| !text.trim().is_empty())
                .map(str::to_owned)
        });
    message
}

fn extract_chat_content(body: &Value) -> String {
    if let Some(content) = body
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return content.to_string();
    }

    if let Some(items) = body
        .pointer("/choices/0/message/content")
        .and_then(Value::as_array)
    {
        let mut combined = Vec::new();
        for item in items {
            if let Some(text) = item.get("text").and_then(Value::as_str) {
                let normalized = text.trim();
                if !normalized.is_empty() {
                    combined.push(normalized.to_string());
                }
            }
        }
        if !combined.is_empty() {
            return combined.join("\n");
        }
    }

    String::new()
}

fn companion_projector(model: &Path) -> Option<PathBuf> {
    let name = model.file_stem()?.to_str()?.to_ascii_lowercase();
    let mut candidates = Vec::new();
    let mut model_count = 0;
    for entry in std::fs::read_dir(model.parent()?).ok()?.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
        {
            continue;
        }
        let Some(stem) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
        else {
            continue;
        };
        if stem.starts_with("mmproj") || stem.ends_with("-mmproj") {
            if !metadata::is_vision_projector(&path) {
                continue;
            }
            if stem == format!("mmproj-{name}") || stem == format!("{name}-mmproj") {
                return Some(path);
            }
            candidates.push(path);
        } else if !metadata::is_sidecar(&path) {
            model_count += 1;
        }
    }
    if candidates.len() == 1 && model_count == 1 {
        candidates.pop()
    } else {
        None
    }
}

pub fn discover_model_files(root: &Path, extension: &str) -> Result<Vec<PathBuf>, io::Error> {
    let mut out = Vec::new();
    collect_model_files(root, extension, 0, &mut out)?;
    Ok(out)
}

fn collect_model_files(
    path: &Path,
    extension: &str,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> Result<(), io::Error> {
    if depth > 8 || !path.exists() {
        return Ok(());
    }

    if path.is_file() {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let companion = match extension {
            "gguf" => metadata::is_sidecar(path),
            "strata" => name.contains("vision") || name.contains("engram"),
            _ => false,
        };
        if !companion
            && path
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case(extension))
                .unwrap_or(false)
        {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }

    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let candidate = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if should_skip_model_dir(&name) {
            continue;
        }

        collect_model_files(&candidate, extension, depth + 1, out)?;
    }

    Ok(())
}

fn should_skip_model_dir(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }

    matches!(
        name.to_ascii_lowercase().as_str(),
        "blobs"
            | "manifests"
            | "xet"
            | "node_modules"
            | "target"
            | "dist"
            | "tts-venv"
            | ".venv"
            | "venv"
    )
}

#[cfg(windows)]
async fn configure_vulkan_prefill(cmd: &mut Command, binary: &str, cfg: &LlamaCppProviderConfig) {
    if cfg.gpu_layers == 0
        || cfg.extra_args.iter().any(|arg| {
            matches!(
                arg.split_once('=')
                    .map_or(arg.as_str(), |(key, _)| key)
                    .replace('_', "-")
                    .as_str(),
                "-b" | "--batch-size"
                    | "-ub"
                    | "--ubatch-size"
                    | "-dev"
                    | "--device"
                    | "-ngl"
                    | "--gpu-layers"
                    | "--n-gpu-layers"
            )
        })
        || (!matches!(binary, "llama-server" | "llama-server.exe")
            && !Path::new(binary)
                .with_file_name("ggml-vulkan.dll")
                .is_file())
    {
        return;
    }

    let mut probe = Command::new(binary);
    silence_console(&mut probe);
    probe.arg("--list-devices").kill_on_drop(true);
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(2), probe.output()).await else {
        return;
    };
    let listing = String::from_utf8_lossy(&output.stdout);
    let mut devices = listing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    if output.status.success()
        && devices.next() == Some("Available devices:")
        && devices
            .next()
            .is_some_and(|line| line.starts_with("Vulkan0: NVIDIA "))
        && devices.next().is_none()
    {
        // b9601 drains cancellations between logical batches. The first large
        // coopmat2 batch can occupy the slot for tens of seconds on NVIDIA.
        cmd.args(["--batch-size", "64"]);
        if std::env::var_os("GGML_VK_DISABLE_COOPMAT2").is_none() {
            cmd.env("GGML_VK_DISABLE_COOPMAT2", "1");
        }
    }
}

fn extract_host_port(base_url: &str) -> Result<(String, u16), ProviderError> {
    let parsed = Url::parse(base_url.trim()).map_err(|source| ProviderError::InvalidRequest {
        details: format!("APP_LLAMACPP_BASE_URL invalido: {source}"),
    })?;

    let host = parsed
        .host_str()
        .map(ToString::to_string)
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let port = parsed.port_or_known_default().unwrap_or(11439);
    Ok((host, port))
}

async fn find_installed_runtime_binary(
    configured: &str,
    cache: &Path,
    variant: EngineVariant,
) -> Option<String> {
    let cache = cache.to_owned();
    let configured = configured.to_owned();
    let candidates =
        task::spawn_blocking(move || runtime_binary_candidates(&configured, &cache, variant))
            .await
            .ok()?;
    for candidate in candidates {
        if command_available(&candidate).await {
            return Some(candidate);
        }
    }
    None
}

fn runtime_binary_candidates(
    configured: &str,
    cache: &Path,
    variant: EngineVariant,
) -> Vec<String> {
    // A path or custom command is an explicit selection. A missing override must be
    // diagnosed as configured, rather than silently substituted or auto-installed.
    if !configured.is_empty() && !matches!(configured, "llama-server" | "llama-server.exe") {
        return vec![configured.to_string()];
    }
    let mut candidates = Vec::new();
    let name = if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    let cached = |kind: EngineVariant| {
        provision::verified_binary(cache, kind)
            .unwrap_or_else(|| cache.join(kind.slug()).join(name))
            .display()
            .to_string()
    };
    if variant != EngineVariant::Cpu {
        candidates.push(cached(variant));
    }
    candidates.push(if configured.is_empty() {
        name.to_string()
    } else {
        configured.to_string()
    });
    candidates.push(cached(EngineVariant::Cpu));
    candidates
}

fn default_llama_server_binary() -> String {
    let mut candidates = Vec::new();

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("llama-server"));
            candidates.push(exe_dir.join("llama-server.exe"));
            candidates.push(exe_dir.join("bin").join("llama-server"));
            candidates.push(exe_dir.join("bin").join("llama-server.exe"));
            candidates.push(exe_dir.join("../Resources").join("llama-server"));
            candidates.push(exe_dir.join("../Resources").join("llama-server.exe"));
        }
    }

    candidates.push(PathBuf::from("bin").join("llama-server"));
    candidates.push(PathBuf::from("bin").join("llama-server.exe"));

    for candidate in candidates {
        if candidate.exists() {
            return candidate.display().to_string();
        }
    }

    "llama-server".to_string()
}

fn default_models_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .map(PathBuf::from)
        .map(|home| home.join("mlx-pilot-models"))
        .unwrap_or_else(|| PathBuf::from(".").join("models"))
}

/// On Windows, stop spawned console child processes (llama-server, winget, ...) from
/// flashing a black terminal window. No-op on other platforms.
pub(crate) fn silence_console(command: &mut Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

async fn command_available(command: &str) -> bool {
    probe_command(command, if cfg!(windows) { 45 } else { 4 }).await
}

async fn tool_available(command: &str) -> bool {
    probe_command(command, 4).await
}

async fn probe_command(command: &str, seconds: u64) -> bool {
    if command.trim().is_empty() {
        return false;
    }

    let mut cmd = Command::new(command);
    cmd.arg("--help")
        .kill_on_drop(true)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    silence_console(&mut cmd);
    matches!(tokio::time::timeout(Duration::from_secs(seconds), cmd.output()).await, Ok(Ok(output)) if output.status.success())
}

async fn run_command(program: &str, args: &[&str], timeout: Duration) -> Result<(), ProviderError> {
    let mut cmd = Command::new(program);
    cmd.args(args).kill_on_drop(true);
    silence_console(&mut cmd);
    let output = tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| ProviderError::Timeout {
            seconds: timeout.as_secs().max(1),
        })?
        .map_err(|source| ProviderError::Io {
            context: format!("falha executando '{program}'"),
            source,
        })?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(ProviderError::CommandFailed {
        command: format!("{} {}", program, args.join(" ")),
        stderr: if stderr.is_empty() {
            "sem stderr".to_string()
        } else {
            stderr
        },
    })
}

#[cfg(test)]
mod runtime_discovery_tests {
    use super::*;
    use mlx_ollama_core::{GenerationOptions, ReasoningEffort};

    #[test]
    fn reasoning_uses_template_kwargs_and_leaves_the_native_default_unset() {
        let mut options = GenerationOptions::default();
        assert_eq!(options.chat_template_kwargs(), None);
        for (effort, expected) in [
            (ReasoningEffort::Off, json!({"enable_thinking": false})),
            (ReasoningEffort::On, json!({"enable_thinking": true})),
            (
                ReasoningEffort::Low,
                json!({"enable_thinking": true, "reasoning_effort": "low"}),
            ),
            (
                ReasoningEffort::Xhigh,
                json!({"enable_thinking": true, "reasoning_effort": "xhigh"}),
            ),
        ] {
            options.reasoning_effort = Some(effort);
            assert_eq!(options.chat_template_kwargs(), Some(expected));
        }
    }

    #[test]
    fn nonstream_reasoning_stays_separate_from_the_answer() {
        for key in ["reasoning_content", "reasoning"] {
            let body = json!({"choices":[{"message":{"content":"answer", (key):"thought"}}]});
            let message = extract_chat_message(&body);
            assert_eq!(message.content, "answer");
            assert_eq!(message.reasoning.as_deref(), Some("thought"));
        }
    }

    fn stalled_launcher(root: &Path) -> PathBuf {
        let file = root.join("probe.cmd");
        #[cfg(windows)]
        std::fs::write(&file, "@echo off\r\n:spin\r\ngoto spin\r\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&file, "#!/bin/sh\nwhile :; do :; done\n").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        file
    }

    #[tokio::test]
    async fn occupied_port_never_receives_managed_requests_or_authorizes_an_exited_child() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let provider = LlamaCppProvider::new(LlamaCppProviderConfig {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            auto_install: false,
            ..Default::default()
        });
        let mut state = ServerState::default();
        let err = provider
            .ensure_ready_for_model(&mut state, Path::new("private.gguf"), 4096)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Cannot reserve"), "{err}");
        assert!(
            tokio::time::timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        assert!(provider.prepared_binary().is_none());

        let fixture = tokio::spawn(async move {
            let mut conn = listener.accept().await.unwrap().0;
            let mut buf = [0u8; 1024];
            let n = conn.read(&mut buf).await.unwrap();
            assert!(buf[..n].starts_with(b"GET /health"));
            conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
        });
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        silence_console(&mut cmd);
        let mut child = cmd.arg("--list").stdout(Stdio::null()).spawn().unwrap();
        child.wait().await.unwrap();
        state.child = Some(child);
        let err = provider.managed_server_ready(&mut state).await.unwrap_err();
        assert!(err.to_string().contains("process exited"), "{err}");
        fixture.await.unwrap();
    }

    #[tokio::test]
    async fn default_endpoint_stays_disconnected_when_auto_start_is_off() {
        let provider = LlamaCppProvider::new(LlamaCppProviderConfig {
            base_url: format!("{DEFAULT_BASE_URL}/"),
            auto_start: false,
            ..Default::default()
        });
        assert!(provider
            .prepare_runtime()
            .await
            .unwrap_err()
            .to_string()
            .contains("non-default"));
        assert!(provider.prepared_binary().is_none());
    }

    #[tokio::test]
    async fn cold_start_cancellation_and_timeout_discard_the_unhealthy_child() {
        let root = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let provider = LlamaCppProvider::new(LlamaCppProviderConfig {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            auto_install: false,
            startup_timeout: Duration::from_secs(2),
            ..Default::default()
        });
        provider
            .binary
            .set(stalled_launcher(root.path()).display().to_string())
            .unwrap();
        let mut state = ServerState::default();
        let model = Path::new("pending.gguf");
        drop(listener);
        assert!(tokio::time::timeout(
            Duration::from_millis(150),
            provider.ensure_ready_for_model(&mut state, model, 4096)
        )
        .await
        .is_err());
        assert!(state.child.is_none() && state.model_path.is_none());
        let err = provider
            .ensure_ready_for_model(&mut state, model, 4096)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("nao respondeu"), "{err}");
        assert!(state.child.is_none() && state.model_path.is_none());
        #[cfg(windows)]
        assert!(state._job.is_none());
    }

    #[tokio::test]
    async fn stalled_binary_probe_has_one_deadline_and_does_not_cache_failure() {
        let root = tempfile::tempdir().unwrap();
        let file = stalled_launcher(root.path());
        let provider = LlamaCppProvider::new(LlamaCppProviderConfig {
            server_binary: file.display().to_string(),
            startup_timeout: Duration::from_millis(100),
            auto_install: false,
            ..Default::default()
        });
        assert!(matches!(
            provider.prepare_runtime().await,
            Err(ProviderError::Timeout { .. })
        ));
        assert!(provider.prepared_binary().is_none());
    }

    #[tokio::test]
    async fn stream_owns_server_until_drop_and_cancels_upstream_connection() {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;
        use tokio::time::timeout;

        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("stream.gguf");
        std::fs::write(&path, b"GGUF").unwrap();
        let provider = LlamaCppProvider::new(LlamaCppProviderConfig {
            base_url: format!("http://{}", server.local_addr().unwrap()),
            auto_start: false,
            auto_install: false,
            ..Default::default()
        });
        let fixture = tokio::spawn(async move {
            for is_chat in [false, true] {
                let mut conn = BufReader::new(server.accept().await.unwrap().0);
                let mut line = String::new();
                let mut length = 0;
                loop {
                    line.clear();
                    assert!(conn.read_line(&mut line).await.unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(size) = line.to_lowercase().strip_prefix("content-length:") {
                        length = size.trim().parse().unwrap();
                    }
                }
                if !is_chat {
                    conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await
                    .unwrap();
                    continue;
                }
                let mut body = vec![0; length];
                conn.read_exact(&mut body).await.unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(request["stream"], true);
                assert_eq!(request["stream_options"]["include_usage"], true);
                assert!(request.get("return_progress").is_none());
                assert_eq!(request["chat_template_kwargs"]["enable_thinking"], false);
                assert_eq!(request["max_tokens"], 64);
                conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {}\n\n").await.unwrap();
                assert_eq!(conn.read(&mut [0; 1]).await.unwrap(), 0);
            }
        });
        let mut request: ChatRequest = serde_json::from_value(json!({
            "model_id":path, "messages":[{"role":"user","content":"hello"}],
            "options":{"context_window":8192,"max_tokens":64,"thinking":false}
        }))
        .unwrap();
        let mut stream = timeout(
            Duration::from_secs(5),
            provider.chat_stream(request.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(stream.response_mut().chunk().await.unwrap().is_some());
        assert!(provider.prepared_binary().is_none());
        request.options.context_window = Some(4096);
        assert!(
            timeout(Duration::from_millis(50), provider.chat(request.clone()))
                .await
                .is_err()
        );
        drop(stream);
        timeout(Duration::from_secs(5), fixture)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            provider.chat(request).await,
            Err(ProviderError::Unavailable { .. })
        ));
    }

    #[test]
    fn custom_engine_path_has_priority_over_cached_acceleration() {
        let explicit = "custom-engine/llama-server.exe";
        assert_eq!(
            runtime_binary_candidates(explicit, Path::new("cache"), EngineVariant::Vulkan),
            [explicit]
        );
    }

    #[test]
    fn installed_gpu_engine_is_a_default_runtime_candidate() {
        let candidates =
            runtime_binary_candidates("llama-server", Path::new("cache"), EngineVariant::Vulkan);
        let filename = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };
        assert_eq!(
            candidates[0],
            Path::new("cache")
                .join("vulkan")
                .join(filename)
                .display()
                .to_string()
        );
        assert_eq!(candidates[1], "llama-server");
        assert!(candidates[2].contains("cpu"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn vulkan_prefill_preserves_manual_settings_and_other_devices() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("devices.cmd");
        std::fs::write(root.path().join("ggml-vulkan.dll"), []).unwrap();
        let nvidia = "Vulkan0: NVIDIA GeForce RTX 5070";
        for (listing, layers, args, tune) in [
            (nvidia, 999, "-np 1 --slots", true),
            (nvidia, 0, "", false),
            (nvidia, 999, "-b 512", false),
            (nvidia, 999, "--batch-size=256", false),
            (nvidia, 999, "--ubatch-size 128", false),
            (nvidia, 999, "--ubatch_size 128", false),
            (nvidia, 999, "--n_gpu_layers=0", false),
            (nvidia, 999, "-ub 128", false),
            (nvidia, 999, "--device none", false),
            (nvidia, 999, "-ngl 0", false),
            ("Vulkan0: AMD Radeon", 999, "", false),
            ("CUDA0: NVIDIA GeForce RTX 5070", 999, "", false),
            ("Vulkan0: NVIDIA GPU\r\necho Vulkan1: Other", 999, "", false),
        ] {
            std::fs::write(
                &file,
                format!("@echo off\r\necho Available devices:\r\necho {listing}\r\n"),
            )
            .unwrap();
            let cfg = LlamaCppProviderConfig {
                gpu_layers: layers,
                extra_args: args.split_whitespace().map(String::from).collect(),
                ..Default::default()
            };
            let mut cmd = Command::new(&file);
            configure_vulkan_prefill(&mut cmd, file.to_str().unwrap(), &cfg).await;
            let cmd = cmd.as_std();
            if tune {
                assert!(cmd.get_args().eq(["--batch-size", "64"]));
                if std::env::var_os("GGML_VK_DISABLE_COOPMAT2").is_none() {
                    assert!(cmd
                        .get_envs()
                        .any(|(name, value)| name == "GGML_VK_DISABLE_COOPMAT2"
                            && value == Some("1".as_ref())));
                }
            } else {
                assert_eq!(cmd.get_args().count(), 0);
                assert_eq!(cmd.get_envs().count(), 0);
            }
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_launcher_reports_availability() {
        let file = std::env::temp_dir().join(format!("mlx-help-{}.cmd", std::process::id()));
        std::fs::write(&file, "@exit /b 0\r\n").unwrap();
        let available = command_available(file.to_str().unwrap()).await;
        std::fs::remove_file(&file).unwrap();
        assert!(available);
        assert!(!command_available(file.to_str().unwrap()).await);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn installed_runtime_is_reused_and_invalid_override_never_installs() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!(
            "mlx-engine-discovery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let gpu_cache = root.join("vulkan");
        std::fs::create_dir_all(&gpu_cache).unwrap();
        let binary = gpu_cache.join("llama-server");
        std::fs::write(&binary, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        let config = LlamaCppProviderConfig {
            server_binary: binary.display().to_string(),
            auto_install: true,
            ..Default::default()
        };
        for _ in 0..2 {
            assert_eq!(
                find_installed_runtime_binary("llama-server", &root, EngineVariant::Vulkan)
                    .await
                    .as_deref(),
                Some(config.server_binary.as_str())
            );
            let provider = LlamaCppProvider::new(config.clone());
            assert_eq!(
                provider.installed_runtime_binary().await.as_deref(),
                Some(config.server_binary.as_str())
            );
            assert_eq!(
                provider.prepare_runtime().await.unwrap(),
                config.server_binary
            );
        }
        std::fs::remove_file(&binary).unwrap();
        let provider = LlamaCppProvider::new(config);
        assert!(provider.installed_runtime_binary().await.is_none());
        assert!(provider
            .prepare_runtime()
            .await
            .unwrap_err()
            .to_string()
            .contains("configurado"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
