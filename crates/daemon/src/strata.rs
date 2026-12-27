use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::extract::{Query, State};
use axum::Json;
use http_llm_provider::{HttpLlmProvider, HttpLlmProviderConfig};
use mlx_ollama_core::{
    ChatDeltaCallback, ChatRequest, ChatResponse, ChatToolsRequest, GenerationOptions,
    ModelDescriptor, ModelProvider, ProviderError, ReasoningEffort, RuntimeProviderConfig,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, Mutex, Semaphore};

use crate::chat_stream::ChatStreamEvent;
use crate::strata_runtime::{
    confirmed_visual_input, model_properties, Drafting, StrataRuntime, StrataStatus,
};
use crate::{AppError, AppState};

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct StrataVisionStatus {
    pub vision_status: &'static str,
    pub vision_tools: bool,
    pub download_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub reload_required: bool,
}

pub struct StrataProvider {
    pub(crate) runtime: StrataRuntime,
    pub(crate) models_dir: PathBuf,
    pub(crate) downloads_dir: PathBuf,
    preferences_file: PathBuf,
    preferences: Mutex<BTreeMap<String, String>>,
    turn: Mutex<()>,
    requests: Semaphore,
    http: HttpLlmProvider,
    telemetry: reqwest::Client,
    tools_key: Mutex<Option<String>>,
}

impl StrataProvider {
    pub fn new(root: PathBuf, models_dir: PathBuf, downloads_dir: PathBuf) -> anyhow::Result<Self> {
        let preferences_file = root.join("model-backends.json");
        let preferences = match std::fs::read(&preferences_file) {
            Ok(content) => serde_json::from_slice(&content).unwrap_or_else(|error| {
                tracing::warn!(%error, "could not load Strata model preferences");
                BTreeMap::new()
            }),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "could not read Strata model preferences");
                }
                BTreeMap::new()
            }
        };
        Ok(Self {
            runtime: StrataRuntime::new(root),
            models_dir,
            downloads_dir,
            preferences_file,
            preferences: Mutex::new(preferences),
            turn: Mutex::new(()),
            requests: Semaphore::new(5),
            http: HttpLlmProvider::new_local(HttpLlmProviderConfig {
                provider_name: "strata".into(),
                base_url: "http://127.0.0.1:1/v1".into(),
                timeout: Duration::from_secs(900),
                default_models: Vec::new(),
                ..Default::default()
            })?,
            tools_key: Mutex::default(),
            telemetry: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(5))
                .build()?,
        })
    }

    pub async fn prefers_strata(&self, model_id: &str) -> bool {
        self.preferences
            .lock()
            .await
            .get(artifact_id(model_id))
            .is_some_and(|backend| backend == "strata")
    }

    pub async fn configured_model_ids(&self) -> Vec<String> {
        self.preferences
            .lock()
            .await
            .iter()
            .filter(|(id, backend)| *backend == "strata" && self.artifact(id).is_ok())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(crate) fn artifact(&self, model_id: &str) -> Result<PathBuf, ProviderError> {
        let id = artifact_id(model_id);
        let relative = Path::new(id);
        let sidecar = |path: &Path| {
            llamacpp_provider::is_gguf_sidecar(path)
                || path.file_name().is_some_and(|name| {
                    name.eq_ignore_ascii_case("Qwen4-35B-A3B-MTP.strata")
                        || name.eq_ignore_ascii_case("Qwen4-35B-A3B-Vision.strata")
                })
        };
        if sidecar(relative) {
            return Err(invalid("Sidecars are not standalone models"));
        }
        if relative.as_os_str().is_empty()
            || id.contains(':')
            || relative.components().any(|part| match part {
                Component::Normal(name) => name
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .starts_with(".download-"),
                _ => true,
            })
            || !relative.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("gguf") || ext.eq_ignore_ascii_case("strata")
            })
        {
            return Err(invalid(
                "Strata needs a GGUF or native pack from the installed model catalog",
            ));
        }

        for directory in [&self.models_dir, &self.downloads_dir] {
            if let (Ok(root), Ok(file)) = (
                directory.canonicalize(),
                directory.join(relative).canonicalize(),
            ) {
                if file.starts_with(&root) && file.is_file() && !sidecar(&file) {
                    return Ok(file);
                }
            }
        }
        Err(ProviderError::ModelNotFound {
            model_id: model_id.into(),
        })
    }

    pub(crate) fn reasoning_template_path(
        &self,
        model_id: &str,
    ) -> Option<(PathBuf, PathBuf, &'static str)> {
        let artifact = self.artifact(model_id).ok()?;
        let template = self.runtime.qwen4_template_path(&artifact)?;
        Some((artifact, template, "qwen4-35b-a3b"))
    }

    pub(crate) async fn active_reasoning_template(
        &self,
        model_id: &str,
    ) -> Option<(String, String)> {
        let artifact = self.artifact(model_id).ok()?;
        self.runtime.active_reasoning_template(&artifact).await
    }

    pub async fn local_entries(&self) -> Vec<ModelDescriptor> {
        let mut catalog = self.configured_model_ids().await;
        let roots = [self.models_dir.clone(), self.downloads_dir.clone()];
        let packs = tokio::task::spawn_blocking(move || {
            roots
                .iter()
                .flat_map(|root| {
                    llamacpp_provider::discover_model_files(root, "strata")
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(move |file| {
                            file.strip_prefix(root)
                                .ok()
                                .map(|id| id.to_string_lossy().into_owned())
                        })
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        catalog.extend(packs);
        catalog.sort_unstable();
        catalog.dedup();
        catalog
            .into_iter()
            .filter_map(|id| {
                let path = self.artifact(&id).ok()?;
                let file_name = path.file_name()?.to_string_lossy();
                Some(ModelDescriptor {
                    id: format!("strata::{id}"),
                    name: format!("{file_name} [Strata]"),
                    provider: "strata".to_string(),
                    path: path.to_string_lossy().into_owned(),
                    is_available: true,
                    agent_tool_mode: Some("unknown".into()),
                    agent_tool_reason: Some(
                        "Tool support depends on the loaded Strata model".into(),
                    ),
                    agent_recommended: false,
                })
            })
            .collect()
    }

    pub(crate) async fn agent_prompt_limit(&self) -> Option<usize> {
        self.runtime.status().await.context.map(agent_prompt_limit)
    }

    pub(crate) async fn vision_status(&self, model_id: &str) -> StrataVisionStatus {
        let unsupported = StrataVisionStatus {
            vision_status: "unsupported",
            ..Default::default()
        };
        let Ok(artifact) = self.artifact(model_id) else {
            return unsupported;
        };
        let active = self.runtime.connection_for(&artifact).await.ok();
        if let Some((_, base, key)) = &active {
            if let Ok(props) = self.observe_at(base, key.as_deref(), "/props").await {
                let (_, tools) = visual_capabilities(&props);
                if confirmed_visual_input(
                    &self.telemetry,
                    base,
                    key.as_deref(),
                    &props,
                    self.runtime.status().await.vision,
                )
                .await
                .unwrap_or(false)
                {
                    return StrataVisionStatus {
                        vision_status: "ready",
                        vision_tools: tools,
                        download_bytes: Some(0),
                        ..Default::default()
                    };
                }
            }
        }
        if let Some((download_bytes, available_bytes)) = self.runtime.vision_install_info(&artifact)
        {
            StrataVisionStatus {
                vision_status: "setup",
                vision_tools: false,
                download_bytes: Some(download_bytes),
                available_bytes,
                reload_required: active.is_some(),
            }
        } else {
            unsupported
        }
    }

    async fn prepare(
        &self,
        request: &mut ChatToolsRequest,
    ) -> Result<RuntimeProviderConfig, ProviderError> {
        let artifact = self.artifact(&request.model_id)?;
        let (model, base, key) = self.runtime.connection_for(&artifact).await?;
        if request
            .messages
            .iter()
            .any(|message| !message.images.is_empty())
        {
            let props = self.observe_at(&base, key.as_deref(), "/props").await?;
            let (_, tools) = visual_capabilities(&props);
            let vision = confirmed_visual_input(
                &self.telemetry,
                &base,
                key.as_deref(),
                &props,
                self.runtime.status().await.vision,
            )
            .await?;
            if !vision || (!request.tools.is_empty() && !tools) {
                return Err(invalid(
                    "The running Strata model cannot accept images with these options",
                ));
            }
        }
        apply_reasoning_default(&request.model_id, &mut request.options);
        request.model_id = model;
        Ok(RuntimeProviderConfig {
            base_url: Some(format!("{base}/v1")),
            api_key: key,
            ..Default::default()
        })
    }

    async fn observe(&self, path: &str) -> Result<Value, ProviderError> {
        let (base, key) = self.runtime.connection().await?;
        self.observe_at(&base, key.as_deref(), path).await
    }

    async fn observe_at(
        &self,
        base: &str,
        key: Option<&str>,
        path: &str,
    ) -> Result<Value, ProviderError> {
        let data = model_properties(&self.telemetry, base, key, path).await?;
        if path == "/props" {
            let (_, supports_tools) = visual_capabilities(&data);
            *self.tools_key.lock().await = key.filter(|_| supports_tools).map(str::to_owned);
        }
        Ok(data)
    }

    pub async fn supports_tools(&self) -> bool {
        // Only reuse capabilities observed on this exact managed server.
        let Ok((_, Some(key))) = self.runtime.connection().await else {
            return false;
        };
        self.tools_key.lock().await.as_ref() == Some(&key)
    }

    pub async fn is_ready(&self) -> bool {
        self.runtime.connection().await.is_ok()
    }

    pub fn stream(self: &Arc<Self>, request: ChatRequest) -> mpsc::Receiver<ChatStreamEvent> {
        let (tx, rx) = mpsc::channel(16);
        let provider = self.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = tx.closed() => {}
                outcome = provider.forward_stream(&tx, request) => {
                    if let Err(error) = outcome {
                        let _ = tx.send(ChatStreamEvent::error(error.to_string())).await;
                    }
                }
            }
        });
        rx
    }

    async fn forward_stream(
        &self,
        tx: &mpsc::Sender<ChatStreamEvent>,
        request: ChatRequest,
    ) -> Result<(), ProviderError> {
        let started = Instant::now();
        if tx.send(ChatStreamEvent::status("waiting")).await.is_err() {
            return Ok(());
        }
        let _request = self
            .requests
            .try_acquire()
            .map_err(|_| unavailable("The Strata request queue is full"))?;
        let _turn = self.turn.lock().await;
        let mut request = chat_with_no_tools(request);
        let runtime = self.prepare(&mut request).await?;
        let mut incoming = self.http.openai_chat_stream(&request, runtime).await?;
        crate::openai_stream::forward(&mut incoming, tx, started, false).await
    }
}

#[async_trait]
impl ModelProvider for StrataProvider {
    fn provider_id(&self) -> &'static str {
        "strata"
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        Ok(self.local_entries().await)
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.chat_with_tools(chat_with_no_tools(request)).await
    }

    async fn chat_with_tools(
        &self,
        mut request: ChatToolsRequest,
    ) -> Result<ChatResponse, ProviderError> {
        let _request = self
            .requests
            .try_acquire()
            .map_err(|_| unavailable("The Strata request queue is full"))?;
        let _turn = self.turn.lock().await;
        let model_id = request.model_id.clone();
        let runtime = self.prepare(&mut request).await?;
        let mut answer = self
            .http
            .chat_with_tools_with_runtime(request, Some(runtime))
            .await?;
        answer.model_id = model_id;
        Ok(answer)
    }

    async fn chat_with_deltas(
        &self,
        mut request: ChatToolsRequest,
        _runtime: Option<RuntimeProviderConfig>,
        on_delta: ChatDeltaCallback<'_>,
    ) -> Result<ChatResponse, ProviderError> {
        let _request = self
            .requests
            .try_acquire()
            .map_err(|_| unavailable("The Strata request queue is full"))?;
        let _turn = self.turn.lock().await;
        let model_id = request.model_id.clone();
        let runtime = self.prepare(&mut request).await?;
        let mut answer = self
            .http
            .chat_with_deltas(request, Some(runtime), on_delta)
            .await?;
        answer.model_id = model_id;
        Ok(answer)
    }
}

fn agent_prompt_limit(context: u32) -> usize {
    // Strata Control fit_floor and CTX_SLACK reserve room for generation.
    let usable = context.saturating_sub(8) as usize;
    usable.saturating_sub((usable / 4).min(1024))
}

fn visual_capabilities(props: &Value) -> (bool, bool) {
    let enabled = |p| props.pointer(p).and_then(Value::as_bool) == Some(true);
    (
        enabled("/modalities/vision"),
        enabled("/chat_template_caps/supports_tools"),
    )
}

fn chat_with_no_tools(request: ChatRequest) -> ChatToolsRequest {
    ChatToolsRequest {
        model_id: request.model_id,
        messages: request.messages,
        options: request.options,
        tools: Vec::new(),
        require_tool: false,
    }
}

fn artifact_id(value: &str) -> &str {
    let id = value.trim();
    id.strip_prefix("strata::")
        .or_else(|| id.strip_prefix("llama::"))
        .unwrap_or(id)
}

pub(super) fn reasoning_default(model_id: &str) -> Option<ReasoningEffort> {
    artifact_id(model_id)
        .rsplit(['/', '\\'])
        .next()?
        .eq_ignore_ascii_case(mlx_engine_builder::inventory::Q3_FILE)
        .then_some(ReasoningEffort::Low)
}

fn apply_reasoning_default(model_id: &str, options: &mut GenerationOptions) {
    if options.reasoning_effort.is_none() && options.thinking.is_none() {
        options.reasoning_effort = reasoning_default(model_id);
    }
}

fn invalid(details: impl Into<String>) -> ProviderError {
    ProviderError::InvalidRequest {
        details: details.into(),
    }
}

fn unavailable(details: impl Into<String>) -> ProviderError {
    ProviderError::Unavailable {
        details: details.into(),
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
enum Compatibility {
    Compatible,
    CompatibleWithWarnings,
    RequiresConversion,
    RequiresAdditionalArtifacts,
    InsufficientMemory,
    UnsupportedArchitecture,
    UnsupportedQuantization,
    BackendUnavailable,
    Unknown,
}

#[derive(Serialize)]
struct BackendChoice {
    backend: &'static str,
    state: Compatibility,
    reason: String,
}

#[derive(Serialize)]
pub(crate) struct ModelBackends {
    selected: String,
    choices: Vec<BackendChoice>,
}

fn classify_plan(plan: &Value) -> (Compatibility, String) {
    if plan
        .pointer("/candidate_selection/launch_only")
        .and_then(Value::as_bool)
        == Some(true)
    {
        return (
            Compatibility::BackendUnavailable,
            "The pinned Strata setup cannot provision this launch-only artifact.".into(),
        );
    }
    if plan.get("file_set_status").and_then(Value::as_str) == Some("plausible")
        && plan
            .get("candidate_selection")
            .is_some_and(Value::is_object)
    {
        return (
            Compatibility::CompatibleWithWarnings,
            "Strata recognizes the GGUF set. Engine startup still verifies runtime requirements."
                .into(),
        );
    }
    let issues = plan
        .get("issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let state = if issues.iter().any(|issue| issue.contains("memory")) {
        Compatibility::InsufficientMemory
    } else if issues.iter().any(|issue| issue.contains("architecture")) {
        Compatibility::UnsupportedArchitecture
    } else if issues
        .iter()
        .any(|issue| issue.contains("quantization") || issue.contains("encoding"))
    {
        Compatibility::UnsupportedQuantization
    } else if issues
        .iter()
        .any(|issue| issue.contains("missing") || issue.contains("incomplete"))
    {
        Compatibility::RequiresAdditionalArtifacts
    } else {
        Compatibility::Unknown
    };
    let reason = plan
        .get("plain_issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    (
        state,
        if reason.is_empty() {
            "The Strata planner did not recognize this artifact set.".into()
        } else {
            reason
        },
    )
}

async fn choices(provider: &StrataProvider, id: &str) -> ModelBackends {
    let selected = provider
        .preferences
        .lock()
        .await
        .get(artifact_id(id))
        .cloned()
        .unwrap_or_else(|| "auto".into());
    let (state, reason) = match provider.artifact(id) {
        Ok(file) => match provider.runtime.plan(&file, false).await {
            Ok(plan) => classify_plan(&plan),
            Err(error) => (Compatibility::BackendUnavailable, error.to_string()),
        },
        Err(_) => (
            Compatibility::RequiresConversion,
            "Strata requires an installed compatible GGUF set or native pack.".into(),
        ),
    };
    let native = match id.split_once("::").map(|(prefix, _)| prefix) {
        Some("ollama") => "ollama",
        Some("mlx") => "mlx",
        _ if Path::new(artifact_id(id))
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"))
            && provider.artifact(id).is_ok() =>
        {
            "llamacpp"
        }
        _ => "",
    };
    let mut choices = vec![BackendChoice {
        backend: "strata",
        state,
        reason,
    }];
    for backend in ["mlx", "llamacpp", "ollama"] {
        let (state, reason) = if backend == native {
            (
                Compatibility::Compatible,
                "The installed catalog entry uses this backend.",
            )
        } else {
            (
                Compatibility::Unknown,
                "The installed artifact has no verified binding to this backend.",
            )
        };
        choices.push(BackendChoice {
            backend,
            state,
            reason: reason.into(),
        });
    }
    ModelBackends { selected, choices }
}

#[derive(Deserialize)]
pub(crate) struct ModelSelection {
    model_id: String,
    context_size: Option<u32>,
    drafting: Option<Drafting>,
}

#[derive(Deserialize)]
pub(crate) struct BackendSelection {
    model_id: String,
    backend: String,
}

pub(crate) async fn model_backends(
    State(state): State<AppState>,
    Query(selection): Query<ModelSelection>,
) -> Json<ModelBackends> {
    Json(choices(&state.strata_provider, &selection.model_id).await)
}

pub(crate) async fn set_model_backend(
    State(state): State<AppState>,
    Json(request): Json<BackendSelection>,
) -> Result<Json<ModelBackends>, AppError> {
    crate::chat_input::validate_model_id(&request.model_id).map_err(invalid)?;
    let mut result = choices(&state.strata_provider, &request.model_id).await;
    if request.backend != "auto"
        && !result.choices.iter().any(|choice| {
            choice.backend == request.backend
                && matches!(
                    choice.state,
                    Compatibility::Compatible | Compatibility::CompatibleWithWarnings
                )
        })
    {
        return Err(invalid("The requested backend has no verified binding to this model").into());
    }
    let provider = &state.strata_provider;
    let mut preferences = provider.preferences.lock().await;
    let mut updated = preferences.clone();
    let id = artifact_id(&request.model_id);
    if request.backend == "auto" {
        updated.remove(id);
    } else {
        updated.insert(id.to_owned(), request.backend.clone());
    }
    let parent = provider
        .preferences_file
        .parent()
        .expect("Strata settings directory");
    let failure = |error: &dyn std::fmt::Display| {
        unavailable(format!("Saving Strata model preference: {error}"))
    };
    std::fs::create_dir_all(parent).map_err(|error| failure(&error))?;
    let mut pending = tempfile::NamedTempFile::new_in(parent).map_err(|error| failure(&error))?;
    let json = serde_json::to_vec(&updated).map_err(|error| failure(&error))?;
    pending.write_all(&json).map_err(|error| failure(&error))?;
    pending
        .persist(&provider.preferences_file)
        .map_err(|error| failure(&error))?;
    *preferences = updated;
    result.selected = request.backend;
    Ok(Json(result))
}

#[derive(Deserialize)]
pub(crate) struct StatusQuery {
    #[serde(default)]
    verify_drafting: bool,
}

pub(crate) async fn status(
    State(state): State<AppState>,
    Query(query): Query<StatusQuery>,
) -> Json<StrataStatus> {
    let runtime = &state.strata_provider.runtime;
    Json(if query.verify_drafting {
        runtime.verified_status().await
    } else {
        runtime.status().await
    })
}

pub(crate) async fn install(State(state): State<AppState>) -> Result<Json<StrataStatus>, AppError> {
    Ok(Json(state.strata_provider.runtime.install().await?))
}

pub(crate) async fn start(
    State(state): State<AppState>,
    Json(selection): Json<ModelSelection>,
) -> Result<Json<StrataStatus>, AppError> {
    let strata = &state.strata_provider;
    let artifact = strata.artifact(&selection.model_id)?;
    let _turn = strata.turn.lock().await;
    let result = strata
        .runtime
        .start(&artifact, selection.context_size, selection.drafting, false)
        .await?;
    Ok(Json(result))
}

pub(crate) async fn vision_status(
    State(state): State<AppState>,
    Query(selection): Query<ModelSelection>,
) -> Result<Json<StrataVisionStatus>, AppError> {
    crate::chat_input::validate_model_id(&selection.model_id).map_err(invalid)?;
    Ok(Json(
        state
            .strata_provider
            .vision_status(&selection.model_id)
            .await,
    ))
}

pub(crate) async fn enable_vision(
    State(state): State<AppState>,
    Json(selection): Json<ModelSelection>,
) -> Result<Json<StrataVisionStatus>, AppError> {
    crate::chat_input::validate_model_id(&selection.model_id).map_err(invalid)?;
    let strata = &state.strata_provider;
    let artifact = strata.artifact(&selection.model_id)?;
    let _turn = strata.turn.lock().await;
    strata
        .runtime
        .start(&artifact, selection.context_size, selection.drafting, true)
        .await?;
    let status = strata.vision_status(&selection.model_id).await;
    if status.vision_status != "ready" {
        return Err(
            unavailable("The loaded Strata engine did not confirm visual input support").into(),
        );
    }
    Ok(Json(status))
}

pub(crate) async fn stop(State(state): State<AppState>) -> Result<Json<StrataStatus>, AppError> {
    Ok(Json(state.strata_provider.runtime.stop().await?))
}

pub(crate) async fn metrics(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    Ok(Json(state.strata_provider.observe("/v1/telemetry").await?))
}

pub(crate) async fn capabilities(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let strata = &state.strata_provider;
    let (base, key) = strata.runtime.connection().await?;
    let (models, props) = tokio::try_join!(
        strata.observe_at(&base, key.as_deref(), "/v1/models"),
        strata.observe_at(&base, key.as_deref(), "/props")
    )?;
    let vision = confirmed_visual_input(
        &strata.telemetry,
        &base,
        key.as_deref(),
        &props,
        strata.runtime.status().await.vision,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "models": models.get("data"),
        "chat_template_caps": props.get("chat_template_caps"),
        "modalities": {"vision": vision},
        "engine_version": props.get("engine_version").or_else(|| props.get("build_info")),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn qwen4_q3_defaults_to_low_without_overriding_user_choices() {
        use ReasoningEffort::{High, Low, Off};

        let id = format!(
            r"strata::qwen4-35b-a3b-q3_k\{}",
            mlx_engine_builder::inventory::Q3_FILE
        );
        for (effort, thinking, expected) in [
            (None, None, Some(Low)),
            (Some(Off), None, Some(Off)),
            (Some(High), None, Some(High)),
            (None, Some(false), None),
            (None, Some(true), None),
        ] {
            let mut options = GenerationOptions {
                reasoning_effort: effort,
                thinking,
                ..Default::default()
            };
            apply_reasoning_default(&id, &mut options);
            assert_eq!(options.reasoning_effort, expected);
            assert_eq!(options.thinking, thinking);
        }
        assert_eq!(reasoning_default(&id.replace("Q3_K-", "Q3_K_XXS-")), None);
    }

    #[test]
    fn agent_leaves_generation_room_at_actual_context_size() {
        assert_eq!(agent_prompt_limit(8192), 7160);
        assert_eq!(agent_prompt_limit(4096), 3066);
    }

    #[test]
    fn visual_input_and_tools_are_independent_capabilities() {
        assert_eq!(visual_capabilities(&json!({})), (false, false));
        assert_eq!(
            visual_capabilities(&json!({"modalities":{"vision":true}})),
            (true, false)
        );
        assert_eq!(
            visual_capabilities(&json!({"chat_template_caps":{"supports_tools":true}})),
            (false, true)
        );
        assert_eq!(
            visual_capabilities(&json!({
                "modalities":{"vision":true},
                "chat_template_caps":{"supports_tools":true}
            })),
            (true, true)
        );
    }

    #[tokio::test]
    async fn qwen4_sidecars_are_not_chat_models() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let models = dir.join("models");
        std::fs::create_dir(&models).unwrap();
        let provider =
            StrataProvider::new(dir.into(), models.clone(), dir.join("downloads")).unwrap();
        let model = "Qwen4-35B-A3B-Compact.strata";
        std::fs::write(models.join(model), "model").unwrap();
        let first = "Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf";
        std::fs::write(models.join(first), "model").unwrap();
        assert!(provider.artifact(first).is_ok());
        for name in [
            "Qwen4-35B-A3B-MTP.strata",
            "Qwen4-35B-A3B-Vision.strata",
            "Qwen4-35B-A3B-PLE-Q4.gguf",
            "Qwen4-35B-A3B-PLE-Q8_0.gguf",
            "Qwen4-35B-A3B-ngram-BF16.gguf",
            "Qwen4-35B-A3B-ngram-Q8_0.gguf",
            "Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00002-of-00002.gguf",
            "Qwen4-35B-A3B-UD-Q6_K_XL-00002-of-00002.gguf",
            "mmproj-Qwen4-35B-A3B-BF16.gguf",
            "mmproj-BF16.gguf",
        ] {
            std::fs::write(models.join(name), "sidecar").unwrap();
            assert!(provider.artifact(name).is_err());
        }
        assert_eq!(
            llamacpp_provider::discover_model_files(&models, "gguf").unwrap(),
            [models.join(first)]
        );
        let catalog = provider.local_entries().await;
        assert_eq!(catalog.len(), 1);
        assert_eq!(catalog[0].id, format!("strata::{model}"));
        std::fs::write(models.join("other-MTP.strata"), "model").unwrap();
        assert!(provider.artifact("strata::other-MTP.strata").is_ok());
    }

    #[test]
    fn incomplete_and_unknown_plans_do_not_enable_strata() {
        assert_eq!(
            classify_plan(&json!({"file_set_status":"plausible"})).0,
            Compatibility::Unknown
        );
        assert_eq!(
            classify_plan(&json!({"issues":["incomplete_or_invalid_shard_set"]})).0,
            Compatibility::RequiresAdditionalArtifacts
        );
        assert_eq!(
            classify_plan(
                &json!({"file_set_status":"plausible", "candidate_selection":{"family":"qwen4"}})
            )
            .0,
            Compatibility::CompatibleWithWarnings
        );
    }

    #[test]
    fn upstream_sse_separates_reasoning_and_counts_only_upstream_usage() {
        use crate::openai_stream::translate_delta;
        let mut done = ChatStreamEvent::status("done");
        let deltas = translate_delta(json!({"choices":[{"delta":{"reasoning_content":"think", "content":"answer"},"finish_reason":"stop"}], "usage":{"total_tokens":4,"completion_tokens":3,"completion_tokens_details":{"reasoning_tokens":1}}, "timings":{"predicted_per_second":42.5,"prompt_per_second":500.0,"prompt_ms":2.0,"predicted_ms":70.6,"draft_n":5,"draft_n_accepted":3}}), &mut done, None).unwrap();
        assert_eq!(
            deltas
                .iter()
                .map(|event| event.event.as_str())
                .collect::<Vec<_>>(),
            ["thinking_delta", "answer_delta"]
        );
        assert_eq!(done.total_tokens, Some(4));
        done.timings.record_elapsed(done.completion_tokens, 0.5);
        translate_delta(json!({"choices":[]}), &mut done, None).unwrap();
        assert_eq!(done.timings.generation_tps, Some(42.5));
        assert_eq!(done.timings.end_to_end_tps, Some(6.0));
        assert_eq!(done.timings.prefill_duration_ms, Some(2.0));
        assert_eq!(done.timings.decode_duration_ms, Some(70.6));
        assert_eq!(done.timings.reasoning_tokens, Some(1));
        assert_eq!(done.timings.accepted_draft_tokens, Some(3));
        assert_eq!(done.message.as_deref(), Some("stop"));
        assert!(
            translate_delta(json!({"error":{"message":"overloaded"}}), &mut done, None).is_err()
        );
    }

    #[test]
    fn model_paths_stay_inside_the_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path().join("models");
        std::fs::create_dir(&models).unwrap();
        std::fs::write(models.join("model.gguf"), b"GGUF").unwrap();
        std::fs::write(dir.path().join("other.gguf"), b"GGUF").unwrap();
        let provider =
            StrataProvider::new(dir.path().join("strata"), models.clone(), models).unwrap();
        assert!(provider.artifact("strata::model.gguf").is_ok());
        assert!(provider.artifact("strata::../other.gguf").is_err());
    }
}
