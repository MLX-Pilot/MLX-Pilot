use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::extract::{Query, State};
use axum::Json;
use bytes::BytesMut;
use http_llm_provider::{HttpLlmProvider, HttpLlmProviderConfig};
use mlx_ollama_core::{
    ChatRequest, ChatResponse, ChatToolsRequest, ModelDescriptor, ModelProvider, ProviderError,
    RuntimeProviderConfig,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, Mutex, Semaphore};

use crate::chat_stream::ChatStreamEvent;
use crate::strata_runtime::{Drafting, StrataRuntime, StrataStatus};
use crate::{AppError, AppState};

pub struct StrataProvider {
    runtime: StrataRuntime,
    models_dir: PathBuf,
    downloads_dir: PathBuf,
    preferences_file: PathBuf,
    preferences: Mutex<BTreeMap<String, String>>,
    turn: Mutex<()>,
    requests: Semaphore,
    http: HttpLlmProvider,
    telemetry: reqwest::Client,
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

    fn artifact(&self, model_id: &str) -> Result<PathBuf, ProviderError> {
        let id = artifact_id(model_id);
        let relative = Path::new(id);
        if relative
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("Qwen4-35B-A3B-MTP.strata"))
        {
            return Err(invalid("The Qwen4 MTP sidecar is not a standalone model"));
        }
        if relative.as_os_str().is_empty()
            || id.contains(':')
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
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
                if file.starts_with(&root) && file.is_file() {
                    return Ok(file);
                }
            }
        }
        Err(ProviderError::ModelNotFound {
            model_id: model_id.into(),
        })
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

    async fn prepare(
        &self,
        request: &mut ChatToolsRequest,
    ) -> Result<RuntimeProviderConfig, ProviderError> {
        let artifact = self.artifact(&request.model_id)?;
        let (model, base, key) = self.runtime.connection_for(&artifact).await?;
        request.model_id = model;
        Ok(RuntimeProviderConfig {
            base_url: Some(format!("{base}/v1")),
            api_key: key,
            ..Default::default()
        })
    }

    async fn observe(&self, path: &str) -> Result<Value, ProviderError> {
        let (base, key) = self.runtime.connection().await?;
        let mut req = self.telemetry.get(format!("{base}{path}"));
        if let Some(key) = key {
            req = req.bearer_auth(key);
        }
        let response = req
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| unavailable(error.to_string()))?;
        response
            .json()
            .await
            .map_err(|error| unavailable(error.to_string()))
    }

    pub async fn supports_tools(&self) -> bool {
        self.observe("/props")
            .await
            .ok()
            .and_then(|props| {
                props
                    .pointer("/chat_template_caps/supports_tools")
                    .and_then(Value::as_bool)
            })
            .unwrap_or(false)
    }

    pub async fn is_ready(&self) -> bool {
        self.runtime.status().await.phase == "ready"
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
        let mut pending = BytesMut::new();
        let mut event_data = Vec::new();
        let mut done = ChatStreamEvent::status("completed");
        done.event = "done".to_string();
        while let Some(chunk) = incoming
            .chunk()
            .await
            .map_err(|error| unavailable(error.to_string()))?
        {
            pending.extend_from_slice(&chunk);
            while let Some(newline) = pending.iter().position(|&byte| byte == b'\n') {
                let line = pending.split_to(newline + 1);
                let line = line.strip_suffix(b"\r\n").unwrap_or(&line[..newline]);
                if let Some(data) = line.strip_prefix(b"data:") {
                    if !event_data.is_empty() {
                        event_data.push(b'\n');
                    }
                    event_data.extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
                } else if line.is_empty() && !event_data.is_empty() {
                    if event_data == b"[DONE]" {
                        let elapsed = started.elapsed();
                        done.latency_ms = Some(elapsed.as_millis() as u64);
                        done.timings
                            .record_elapsed(done.completion_tokens, elapsed.as_secs_f64());
                        let _ = tx.send(done).await;
                        return Ok(());
                    }
                    let payload: Value = serde_json::from_slice(&event_data)
                        .map_err(|_| unavailable("Invalid Strata SSE payload"))?;
                    event_data.clear();
                    for delta in translate_delta(payload, &mut done)? {
                        done.timings
                            .time_to_first_token_ms
                            .get_or_insert_with(|| started.elapsed().as_secs_f64() * 1_000.0);
                        if tx.send(delta).await.is_err() {
                            return Ok(());
                        }
                    }
                }
                if event_data.len() > 1024 * 1024 {
                    return Err(unavailable("Strata SSE event exceeds 1 MiB"));
                }
            }
            if pending.len() > 1024 * 1024 {
                return Err(unavailable("Strata SSE line exceeds 1 MiB"));
            }
        }
        Err(unavailable("Strata stream ended before its final event"))
    }
}

fn translate_delta(
    payload: Value,
    done: &mut ChatStreamEvent,
) -> Result<Vec<ChatStreamEvent>, ProviderError> {
    if let Some(error) = payload.get("error") {
        return Err(unavailable(
            error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Strata stream failed"),
        ));
    }
    if let Some(usage) = payload.get("usage") {
        done.prompt_tokens = usage
            .get("prompt_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.prompt_tokens);
        done.completion_tokens = usage
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.completion_tokens);
        done.total_tokens = usage
            .get("total_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.total_tokens);
    }
    done.timings.record_native(&payload);
    if let Some(reason) = payload
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str)
    {
        done.message = Some(reason.to_owned());
    }
    let delta = |path| {
        payload
            .pointer(path)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Ok([
        delta("/choices/0/delta/reasoning_content").map(ChatStreamEvent::thinking_delta),
        delta("/choices/0/delta/content").map(ChatStreamEvent::answer_delta),
    ]
    .into_iter()
    .flatten()
    .collect())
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
}

fn chat_with_no_tools(request: ChatRequest) -> ChatToolsRequest {
    ChatToolsRequest {
        model_id: request.model_id,
        messages: request.messages,
        options: request.options,
        tools: Vec::new(),
    }
}

fn artifact_id(value: &str) -> &str {
    let id = value.trim();
    id.strip_prefix("strata::")
        .or_else(|| id.strip_prefix("llama::"))
        .unwrap_or(id)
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
        Ok(file) => match provider.runtime.plan(&file).await {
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
        .start(&artifact, selection.context_size, selection.drafting)
        .await?;
    Ok(Json(result))
}

pub(crate) async fn stop(State(state): State<AppState>) -> Result<Json<StrataStatus>, AppError> {
    Ok(Json(state.strata_provider.runtime.stop().await?))
}

pub(crate) async fn metrics(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    Ok(Json(state.strata_provider.observe("/v1/telemetry").await?))
}

pub(crate) async fn capabilities(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let strata = &state.strata_provider;
    let (models, props) = tokio::try_join!(strata.observe("/v1/models"), strata.observe("/props"))?;
    Ok(Json(serde_json::json!({
        "models": models.get("data"),
        "chat_template_caps": props.get("chat_template_caps"),
        "engine_version": props.get("engine_version"),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        for name in ["Qwen4-35B-A3B-MTP.strata", "Qwen4-35B-A3B-Vision.strata"] {
            std::fs::write(models.join(name), "sidecar").unwrap();
        }
        let catalog = provider.local_entries().await;
        assert_eq!(catalog.len(), 1);
        assert_eq!(catalog[0].id, format!("strata::{model}"));
        assert!(provider
            .artifact("strata::Qwen4-35B-A3B-MTP.strata")
            .is_err());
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
        let mut done = ChatStreamEvent::status("done");
        let deltas = translate_delta(json!({"choices":[{"delta":{"reasoning_content":"think", "content":"answer"},"finish_reason":"stop"}], "usage":{"total_tokens":4,"completion_tokens":3,"completion_tokens_details":{"reasoning_tokens":1}}, "timings":{"predicted_per_second":42.5,"prompt_per_second":500.0,"prompt_ms":2.0,"predicted_ms":70.6,"draft_n":5,"draft_n_accepted":3}}), &mut done).unwrap();
        assert_eq!(
            deltas
                .iter()
                .map(|event| event.event.as_str())
                .collect::<Vec<_>>(),
            ["thinking_delta", "answer_delta"]
        );
        assert_eq!(done.total_tokens, Some(4));
        done.timings.record_elapsed(done.completion_tokens, 0.5);
        translate_delta(json!({"choices":[]}), &mut done).unwrap();
        assert_eq!(done.timings.generation_tps, Some(42.5));
        assert_eq!(done.timings.end_to_end_tps, Some(6.0));
        assert_eq!(done.timings.prefill_duration_ms, Some(2.0));
        assert_eq!(done.timings.decode_duration_ms, Some(70.6));
        assert_eq!(done.timings.reasoning_tokens, Some(1));
        assert_eq!(done.timings.accepted_draft_tokens, Some(3));
        assert_eq!(done.message.as_deref(), Some("stop"));
        assert!(translate_delta(json!({"error":{"message":"overloaded"}}), &mut done).is_err());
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
