use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use mlx_ollama_core::{
    ChatMessage, ChatRequest, ChatResponse, ChatToolsRequest, GenerationOptions, MessageRole,
    ModelDescriptor, ModelProvider, ProviderError, ReasoningEffort, RuntimeProviderConfig,
    TokenUsage,
};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::process::Command;

mod runtime;
pub use runtime::{GpuStatus, OllamaRuntimeStatus, RuntimePhase, MANAGED_OLLAMA_VERSION};
use runtime::{OllamaRuntime, OllamaRuntimeConfig};

#[derive(Debug, Clone)]
pub struct OllamaProviderConfig {
    pub base_url: String,
    pub timeout: Duration,
    pub startup_timeout: Duration,
    pub auto_start: bool,
    pub auto_install: bool,
}

impl Default for OllamaProviderConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:11434".to_string(),
            timeout: Duration::from_secs(900),
            startup_timeout: Duration::from_secs(30),
            auto_start: true,
            auto_install: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OllamaProvider {
    cfg: OllamaProviderConfig,
    client: reqwest::Client,
    runtime: Arc<OllamaRuntime>,
}

impl OllamaProvider {
    pub fn new(cfg: OllamaProviderConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let runtime = Arc::new(OllamaRuntime::new(OllamaRuntimeConfig::from_provider(
            cfg.base_url.clone(),
            cfg.startup_timeout,
            cfg.auto_install,
            cfg.auto_start,
        )));
        Self {
            cfg,
            client,
            runtime,
        }
    }

    pub fn is_local_endpoint(&self) -> bool {
        reqwest::Url::parse(&self.cfg.base_url)
            .ok()
            .is_some_and(|url| matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    }

    pub fn config(&self) -> &OllamaProviderConfig {
        &self.cfg
    }

    pub async fn prepare_runtime(
        &self,
        selected_model: Option<String>,
    ) -> Result<(), ProviderError> {
        self.runtime.prepare(selected_model).await
    }

    /// A targeted UI action. Installation consent is scoped to this operation.
    pub async fn connect_runtime(&self, install: bool) {
        self.runtime.connect(install).await;
    }

    pub async fn cached_models(&self) -> Vec<ModelDescriptor> {
        self.runtime.cached_models().await
    }

    /// Reads capabilities discovered from the connected server's model catalogue.
    pub async fn reasoning_capability(&self, model_id: &str) -> Option<OllamaReasoning> {
        self.runtime.reasoning_capability(model_id).await
    }

    pub async fn model_modalities(&self, model_id: &str) -> Option<(bool, bool)> {
        self.runtime.model_modalities(model_id).await
    }

    pub async fn runtime_status(&self) -> OllamaRuntimeStatus {
        self.runtime.status().await
    }

    pub fn cancel_runtime_operation(&self) {
        self.runtime.cancel();
    }

    /// Check compatibility before daemon operations that call Ollama directly.
    pub async fn validate_server_version(&self) -> Result<(), ProviderError> {
        self.check_server_version(None).await
    }

    pub async fn delete_model(&self, model_id: &str) -> Result<(), ProviderError> {
        let model = model_id.trim();
        if model.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "model_id nao pode ser vazio".to_string(),
            });
        }

        self.check_server_version(None).await?;

        let endpoint = self.endpoint("/api/delete")?;
        let response = self
            .client
            .delete(endpoint)
            .json(&OllamaDeleteRequestBody {
                model: model.to_string(),
            })
            .send()
            .await
            .map_err(Self::map_network_error)?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(Self::http_error(status, body));
        }

        self.runtime.forget_model(model).await;
        Ok(())
    }

    async fn runner_failure(&self, detail: &str) -> ProviderError {
        ProviderError::Unavailable {
            details: self.runtime.diagnostic_detail(detail).await,
        }
    }

    fn endpoint(&self, path: &str) -> Result<String, ProviderError> {
        self.endpoint_with_runtime(path, None)
    }

    fn endpoint_with_runtime(
        &self,
        path: &str,
        runtime: Option<&RuntimeProviderConfig>,
    ) -> Result<String, ProviderError> {
        let base = runtime
            .and_then(|cfg| cfg.base_url.as_deref())
            .unwrap_or(self.cfg.base_url.as_str())
            .trim();
        if base.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "APP_OLLAMA_BASE_URL nao pode ser vazio".to_string(),
            });
        }

        Ok(format!(
            "{}/{}",
            base.trim_end_matches('/'),
            path.trim_start_matches('/')
        ))
    }

    fn http_error(status: StatusCode, body: String) -> ProviderError {
        let detail = body.trim();
        if status == StatusCode::NOT_FOUND {
            return ProviderError::ModelNotFound {
                model_id: if detail.is_empty() {
                    "modelo nao encontrado".to_string()
                } else {
                    detail.to_string()
                },
            };
        }

        ProviderError::Unavailable {
            details: format!("ollama respondeu HTTP {status}: {detail}"),
        }
    }

    fn map_network_error(error: reqwest::Error) -> ProviderError {
        if error.is_timeout() {
            return ProviderError::Timeout { seconds: 900 };
        }

        ProviderError::Io {
            context: "falha de rede com Ollama".to_string(),
            source: io::Error::other(error.to_string()),
        }
    }

    async fn ensure_ready_for_model(&self, model_id: &str) -> Result<(), ProviderError> {
        self.runtime.ensure_ready_for_model(Some(model_id)).await?;
        self.check_server_version(None).await
    }

    async fn check_server_version(
        &self,
        runtime: Option<&RuntimeProviderConfig>,
    ) -> Result<(), ProviderError> {
        let endpoint = self.endpoint_with_runtime("/api/version", runtime)?;
        let response = self
            .apply_runtime_headers(self.client.get(endpoint), runtime)
            .timeout(Duration::from_secs(2))
            .send()
            .await
            .map_err(Self::map_network_error)?;
        if !response.status().is_success() {
            return Err(Self::http_error(
                response.status(),
                response.text().await.unwrap_or_default(),
            ));
        }
        let payload: serde_json::Value = response.json().await.map_err(Self::map_network_error)?;
        let version = payload["version"]
            .as_str()
            .ok_or_else(|| ProviderError::Unavailable {
                details: "API Ollama nao informou a versao".into(),
            })?;
        runtime::require_compatible_version(version)
    }

    async fn ping_server_with_timeout(
        &self,
        timeout: Duration,
        runtime: Option<&RuntimeProviderConfig>,
    ) -> bool {
        let endpoint = match self.endpoint_with_runtime("/api/version", runtime) {
            Ok(value) => value,
            Err(_) => return false,
        };

        let client = match reqwest::Client::builder().timeout(timeout).build() {
            Ok(client) => client,
            Err(_) => return false,
        };

        client
            .get(endpoint)
            .send()
            .await
            .map(|response| response.status().is_success())
            .unwrap_or(false)
    }

    fn apply_runtime_headers(
        &self,
        builder: reqwest::RequestBuilder,
        runtime: Option<&RuntimeProviderConfig>,
    ) -> reqwest::RequestBuilder {
        let mut out = builder;
        if let Some(runtime) = runtime {
            for (key, value) in &runtime.headers {
                out = out.header(key, value);
            }
            if let Some(api_key) = runtime
                .api_key
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                out = out.bearer_auth(api_key);
            }
        }
        out
    }
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    #[serde(default)]
    models: Vec<OllamaTagEntry>,
}

impl OllamaTagsResponse {
    fn descriptors(self) -> Vec<ModelDescriptor> {
        self.entries()
            .into_iter()
            .map(|entry| entry.descriptor)
            .collect()
    }

    fn entries(self) -> Vec<OllamaModel> {
        let mut models = self
            .models
            .into_iter()
            .filter_map(|entry| {
                let id = if !entry.model.trim().is_empty() {
                    entry.model.trim().to_string()
                } else {
                    entry.name.trim().to_string()
                };

                if id.is_empty() {
                    return None;
                }

                let name = if !entry.name.trim().is_empty() {
                    entry.name.trim().to_string()
                } else {
                    id.clone()
                };

                Some(OllamaModel {
                    digest: entry.digest.filter(|digest| !digest.is_empty()),
                    reasoning: None,
                    modalities: None,
                    descriptor: ModelDescriptor {
                        id: id.clone(),
                        name,
                        provider: "ollama".to_string(),
                        path: id,
                        is_available: true,
                        agent_tool_mode: None,
                        agent_tool_reason: None,
                        agent_recommended: false,
                    },
                })
            })
            .collect::<Vec<_>>();

        models.sort_by_key(|a| a.descriptor.name.to_lowercase());
        models
    }
}

#[derive(Debug, Serialize)]
struct OllamaDeleteRequestBody {
    model: String,
}

#[derive(Debug, Deserialize)]
struct OllamaTagEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    digest: Option<String>,
}

pub type OllamaReasoning = (Vec<ReasoningEffort>, Option<ReasoningEffort>);

#[derive(Debug, Clone)]
struct OllamaModel {
    descriptor: ModelDescriptor,
    digest: Option<String>,
    reasoning: Option<OllamaReasoning>,
    modalities: Option<(bool, bool)>,
}

#[derive(Debug, Deserialize)]
struct OllamaShowResponse {
    capabilities: Option<Vec<String>>,
    template: Option<String>,
    details: Option<OllamaShowDetails>,
    thinking: Option<OllamaShowThinking>,
}

#[derive(Debug, Deserialize)]
struct OllamaShowDetails {
    family: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaShowThinking {
    values: Vec<serde_json::Value>,
    default: Option<serde_json::Value>,
}

impl OllamaShowResponse {
    fn reasoning(self) -> Option<OllamaReasoning> {
        use ReasoningEffort::*;
        if let Some(thinking) = self.thinking {
            let mut levels = Vec::new();
            for value in &thinking.values {
                if let Some(level) = ollama_effort(value) {
                    if !levels.contains(&level) {
                        levels.push(level);
                    }
                }
            }
            if levels.len() < 2 {
                return Some((Vec::new(), None));
            }
            let default = thinking
                .default
                .as_ref()
                .and_then(ollama_effort)
                .filter(|level| levels.contains(level));
            return Some((levels, default));
        }

        let capabilities = self.capabilities?;
        if !capabilities.iter().any(|value| value == "thinking") {
            return Some((Vec::new(), None));
        }
        let family = self
            .details
            .as_ref()
            .and_then(|details| details.family.as_deref());
        if matches!(family, Some("gptoss" | "gpt-oss")) {
            return Some((vec![Low, Medium, High], Some(Medium)));
        }
        // A parser can expose thinking without allowing the user to disable it.
        if matches!(
            family,
            Some("qwen3" | "qwen3moe" | "qwen35" | "qwen35moe" | "qwen3.5" | "qwen3.6")
        ) && self.template.as_deref().is_some_and(|template| {
            template.contains("$.IsThinkSet")
                && template.contains("$.Think")
                && template.contains("/no_think")
        }) {
            return Some((vec![Off, On], Some(On)));
        }
        None
    }
}

fn ollama_effort(value: &serde_json::Value) -> Option<ReasoningEffort> {
    use ReasoningEffort::*;
    match value {
        serde_json::Value::Bool(false) => Some(Off),
        serde_json::Value::Bool(true) => Some(On),
        serde_json::Value::String(value) => match value.as_str() {
            "low" => Some(Low),
            "medium" => Some(Medium),
            "high" => Some(High),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Debug, Serialize)]
struct OllamaChatRequestBody {
    model: String,
    messages: Vec<OllamaChatMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    think: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<OllamaOptions>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    tools: Vec<OllamaTool>,
}

#[derive(Debug, Serialize)]
struct OllamaTool {
    #[serde(rename = "type")]
    tool_type: String,
    function: OllamaFunction,
}

#[derive(Debug, Serialize)]
struct OllamaFunction {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct OllamaChatMessage {
    role: String,
    content: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    tool_calls: Vec<OllamaToolCall>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    images: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OllamaToolCall {
    function: OllamaToolCallFunction,
}

#[derive(Debug, Serialize, Deserialize)]
struct OllamaToolCallFunction {
    name: String,
    arguments: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct OllamaOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "num_predict")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_ctx: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
struct OllamaChatResponseBody {
    #[serde(default)]
    model: String,
    #[serde(default)]
    message: Option<OllamaChatResponseMessage>,
    #[serde(default)]
    prompt_eval_count: Option<usize>,
    #[serde(default)]
    eval_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    eval_duration: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prompt_eval_duration: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    load_duration: Option<u64>,
    #[serde(default)]
    total_duration: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize)]
struct OllamaChatResponseMessage {
    #[serde(default)]
    content: String,
    /// Raciocinio separado, emitido por modelos como a familia Qwen3.
    ///
    /// Sem ler este campo, um turno em que o modelo so raciocinou chega ao agente como
    /// conteudo vazio, e o usuario recebe "" como resposta.
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<OllamaToolCall>>,
}

#[derive(Debug, Deserialize)]
struct OllamaErrorBody {
    #[serde(default)]
    error: String,
}

#[async_trait]
impl ModelProvider for OllamaProvider {
    fn provider_id(&self) -> &'static str {
        "ollama"
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        self.list_models_with_runtime(None).await
    }

    async fn list_models_with_runtime(
        &self,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<Vec<ModelDescriptor>, ProviderError> {
        if !self
            .ping_server_with_timeout(Duration::from_millis(400), runtime.as_ref())
            .await
        {
            return Ok(Vec::new());
        }

        self.check_server_version(runtime.as_ref()).await?;
        let endpoint = self.endpoint_with_runtime("/api/tags", runtime.as_ref())?;
        let response = self
            .apply_runtime_headers(self.client.get(&endpoint), runtime.as_ref())
            .send()
            .await
            .map_err(Self::map_network_error)?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(Self::http_error(status, body));
        }

        let payload: OllamaTagsResponse =
            response.json().await.map_err(|error| ProviderError::Io {
                context: "falha parseando /api/tags".to_string(),
                source: io::Error::other(error.to_string()),
            })?;

        Ok(payload.descriptors())
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.do_chat(
            &request.model_id,
            &request.messages,
            &request.options,
            None,
            None,
        )
        .await
    }

    async fn chat_with_runtime(
        &self,
        request: ChatRequest,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<ChatResponse, ProviderError> {
        self.do_chat(
            &request.model_id,
            &request.messages,
            &request.options,
            None,
            runtime.as_ref(),
        )
        .await
    }

    async fn chat_with_tools(
        &self,
        request: ChatToolsRequest,
    ) -> Result<ChatResponse, ProviderError> {
        self.do_chat(
            &request.model_id,
            &request.messages,
            &request.options,
            Some(request.tools),
            None,
        )
        .await
    }

    async fn chat_with_deltas(
        &self,
        request: ChatToolsRequest,
        runtime: Option<RuntimeProviderConfig>,
        on_delta: mlx_ollama_core::ChatDeltaCallback<'_>,
    ) -> Result<ChatResponse, ProviderError> {
        self.do_chat_inner(
            &request.model_id,
            &request.messages,
            &request.options,
            Some(request.tools),
            runtime.as_ref(),
            Some(on_delta),
        )
        .await
    }

    async fn chat_with_tools_with_runtime(
        &self,
        request: ChatToolsRequest,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<ChatResponse, ProviderError> {
        self.do_chat(
            &request.model_id,
            &request.messages,
            &request.options,
            Some(request.tools),
            runtime.as_ref(),
        )
        .await
    }
}

impl OllamaProvider {
    async fn validate_model_effort(
        &self,
        model: &str,
        effort: Option<ReasoningEffort>,
    ) -> Result<(), ProviderError> {
        let Some(level) = effort else {
            return Ok(());
        };
        if self
            .reasoning_capability(model)
            .await
            .is_some_and(|(levels, _)| !levels.contains(&level))
        {
            return Err(ProviderError::InvalidRequest {
                details: format!(
                    "reasoning_effort '{}' não é suportado pelo modelo '{model}' no Ollama",
                    level.as_str(),
                ),
            });
        }
        Ok(())
    }

    pub async fn begin_chat_stream(
        &self,
        model_id: &str,
        messages: &[ChatMessage],
        options: &GenerationOptions,
    ) -> Result<reqwest::Response, ProviderError> {
        let mut body = self.build_chat_request(model_id, messages, options, None)?;
        body.stream = true;
        self.ensure_ready_for_model(model_id).await?;
        self.validate_model_effort(model_id, options.reasoning_effort)
            .await?;

        let endpoint = self.endpoint("/api/chat")?;
        let response = self
            .client
            .post(&endpoint)
            .json(&body)
            .send()
            .await
            .map_err(Self::map_network_error)?;
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let detail = serde_json::from_str::<OllamaErrorBody>(&text)
                .ok()
                .map(|value| value.error)
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(text);
            if status.is_server_error() {
                self.runtime.record_chat_failure(model_id, status).await;
                return Err(self.runner_failure(&detail).await);
            }
            return Err(Self::http_error(status, detail));
        }
        Ok(response)
    }

    async fn do_chat(
        &self,
        model_id: &str,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        tools: Option<Vec<mlx_ollama_core::FunctionDef>>,
        runtime: Option<&RuntimeProviderConfig>,
    ) -> Result<ChatResponse, ProviderError> {
        self.do_chat_inner(model_id, messages, options, tools, runtime, None)
            .await
    }

    async fn do_chat_inner(
        &self,
        model_id: &str,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        tools: Option<Vec<mlx_ollama_core::FunctionDef>>,
        runtime: Option<&RuntimeProviderConfig>,
        on_delta: Option<mlx_ollama_core::ChatDeltaCallback<'_>>,
    ) -> Result<ChatResponse, ProviderError> {
        if messages.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "messages cannot be empty".to_string(),
            });
        }

        if runtime.and_then(|cfg| cfg.base_url.as_ref()).is_some()
            && messages
                .iter()
                .any(|message| !message.attachments.is_empty() || !message.images.is_empty())
        {
            return Err(ProviderError::InvalidRequest {
                details: "Attachments require the local Ollama profile".into(),
            });
        }
        let mut body = self.build_chat_request(model_id, messages, options, tools)?;
        body.stream = on_delta.is_some();
        let custom_endpoint = runtime.and_then(|cfg| cfg.base_url.as_ref()).is_some();
        if custom_endpoint {
            self.check_server_version(runtime).await?;
        } else {
            self.ensure_ready_for_model(model_id).await?;
            self.validate_model_effort(model_id, options.reasoning_effort)
                .await?;
        }

        let endpoint = self.endpoint_with_runtime("/api/chat", runtime)?;
        let started = Instant::now();

        let response = self
            .apply_runtime_headers(self.client.post(&endpoint), runtime)
            .json(&body)
            .send()
            .await
            .map_err(Self::map_network_error)?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let detail = serde_json::from_str::<OllamaErrorBody>(&text)
                .ok()
                .map(|value| value.error)
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(text);
            if status.is_server_error() {
                if !custom_endpoint {
                    self.runtime.record_chat_failure(model_id, status).await;
                }
                return Err(self.runner_failure(&detail).await);
            }
            return Err(Self::http_error(status, detail));
        }

        let payload: OllamaChatResponseBody = if let Some(on_delta) = on_delta {
            Self::collect_chat_stream(response, on_delta).await?
        } else {
            response.json().await.map_err(|error| ProviderError::Io {
                context: "falha parseando /api/chat".to_string(),
                source: io::Error::other(error.to_string()),
            })?
        };

        let content = payload
            .message
            .as_ref()
            .map(|message| message.content.trim().to_string())
            .unwrap_or_default();

        let mut tool_calls = Vec::new();
        if let Some(msg) = &payload.message {
            if let Some(calls) = &msg.tool_calls {
                for call in calls {
                    tool_calls.push(mlx_ollama_core::ToolCallRequest {
                        id: uuid::Uuid::new_v4().to_string(),
                        name: call.function.name.clone(),
                        arguments: serde_json::to_string(&call.function.arguments)
                            .unwrap_or_default(),
                    });
                }
            }
        }

        let prompt_tokens = payload.prompt_eval_count.unwrap_or(0);
        let completion_tokens = payload
            .eval_count
            .unwrap_or_else(|| content.split_whitespace().count());
        let usage = TokenUsage {
            prompt_tokens,
            completion_tokens,
            total_tokens: prompt_tokens + completion_tokens,
        };

        let latency_ms = payload
            .total_duration
            .map(|nanos| nanos / 1_000_000)
            .unwrap_or_else(|| started.elapsed().as_millis() as u64);

        let raw_output = serde_json::to_string(&payload).ok();

        let reasoning = payload
            .message
            .as_ref()
            .and_then(|message| message.thinking.as_ref())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let chat_message = ChatMessage {
            role: MessageRole::Assistant,
            content,
            tool_calls,
            tool_call_id: None,
            attachments: Vec::new(),
            attachment_scope: None,
            images: Vec::new(),
            reasoning,
        };

        Ok(ChatResponse {
            model_id: if payload.model.trim().is_empty() {
                model_id.to_string()
            } else {
                payload.model
            },
            provider: self.provider_id().to_string(),
            message: chat_message,
            usage,
            latency_ms,
            raw_output,
        })
    }

    async fn collect_chat_stream(
        mut response: reqwest::Response,
        on_delta: mlx_ollama_core::ChatDeltaCallback<'_>,
    ) -> Result<OllamaChatResponseBody, ProviderError> {
        use mlx_ollama_core::ChatDelta;
        let fail = |details: String| ProviderError::Unavailable { details };
        let mut message = OllamaChatResponseMessage {
            content: String::new(),
            thinking: None,
            tool_calls: None,
        };
        let mut buf = Vec::new();
        loop {
            let chunk = response.chunk().await.map_err(Self::map_network_error)?;
            let done = chunk.is_none();
            if let Some(chunk) = chunk {
                buf.extend_from_slice(&chunk);
            }
            let mut consumed = 0;
            while consumed < buf.len() {
                let tail = &buf[consumed..];
                let end = match tail.iter().position(|&c| c == b'\n') {
                    Some(at) => at + 1,
                    None if done => tail.len(),
                    None => break,
                };
                let line = &tail[..end];
                consumed += end;
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                let value: serde_json::Value = serde_json::from_slice(line)
                    .map_err(|e| fail(format!("Invalid Ollama stream event: {e}")))?;
                if let Some(error) = value["error"].as_str() {
                    return Err(fail(error.to_owned()));
                }
                let complete = value["done"].as_bool().unwrap_or_default();
                let mut event: OllamaChatResponseBody = serde_json::from_value(value)
                    .map_err(|e| fail(format!("Invalid Ollama stream payload: {e}")))?;
                if let Some(delta) = event.message.take() {
                    if let Some(thinking) = delta.thinking.filter(|s| !s.is_empty()) {
                        message
                            .thinking
                            .get_or_insert_with(String::new)
                            .push_str(&thinking);
                        on_delta(ChatDelta::Reasoning(thinking));
                    }
                    if !delta.content.is_empty() {
                        message.content.push_str(&delta.content);
                        on_delta(ChatDelta::Text(delta.content));
                    }
                    if let Some(calls) = delta.tool_calls {
                        message
                            .tool_calls
                            .get_or_insert_with(Vec::new)
                            .extend(calls);
                    }
                }
                if complete {
                    event.message = Some(message);
                    return Ok(event);
                }
            }
            buf.drain(..consumed);
            if buf.len() > 1024 * 1024 {
                return Err(fail("Ollama stream event is too large".into()));
            }
            if done {
                return Err(fail("Ollama stream closed before completion".into()));
            }
        }
    }

    fn build_chat_request(
        &self,
        model_id: &str,
        messages: &[ChatMessage],
        options: &GenerationOptions,
        tools: Option<Vec<mlx_ollama_core::FunctionDef>>,
    ) -> Result<OllamaChatRequestBody, ProviderError> {
        if messages.is_empty() {
            return Err(ProviderError::InvalidRequest {
                details: "messages cannot be empty".to_string(),
            });
        }

        if messages
            .iter()
            .any(|m| !m.attachments.is_empty() || !m.images.is_empty())
            && !self.is_local_endpoint()
        {
            return Err(ProviderError::InvalidRequest {
                details: "Images require loopback Ollama".into(),
            });
        }
        let mut mapped_messages = Vec::with_capacity(messages.len());
        for message in messages {
            let role = match message.role {
                MessageRole::System => "system".to_string(),
                MessageRole::User => "user".to_string(),
                MessageRole::Assistant => "assistant".to_string(),
                MessageRole::Tool => "tool".to_string(),
            };

            let tool_calls = message
                .tool_calls
                .iter()
                .map(|tc| OllamaToolCall {
                    function: OllamaToolCallFunction {
                        name: tc.name.clone(),
                        arguments: serde_json::from_str(&tc.arguments).unwrap_or_default(),
                    },
                })
                .collect();

            mapped_messages.push(OllamaChatMessage {
                role,
                content: message.content.clone(),
                images: message
                    .images
                    .iter()
                    .map(|image| image.data.clone())
                    .collect(),
                tool_calls,
            });
        }

        let mapped_tools = tools
            .unwrap_or_default()
            .into_iter()
            .map(|f| OllamaTool {
                tool_type: "function".to_string(),
                function: OllamaFunction {
                    name: f.name,
                    description: f.description,
                    parameters: f.parameters,
                },
            })
            .collect();

        let think = match options.reasoning_effort {
            Some(ReasoningEffort::Off) => Some(false.into()),
            Some(ReasoningEffort::On) => Some(true.into()),
            Some(ReasoningEffort::Minimal | ReasoningEffort::Xhigh | ReasoningEffort::Max) => {
                return Err(ProviderError::InvalidRequest {
                    details: format!(
                        "reasoning_effort incompatível com Ollama {MANAGED_OLLAMA_VERSION}"
                    ),
                });
            }
            Some(level) => Some(level.as_str().into()),
            // Ollama enables thinking by default only when the model supports it.
            None => options.thinking.map(Into::into),
        };

        Ok(OllamaChatRequestBody {
            model: model_id.to_string(),
            messages: mapped_messages,
            stream: false,
            think,
            format: (options.json_mode == Some(true)).then_some("json"),
            options: Some(OllamaOptions {
                temperature: options.temperature,
                max_tokens: options.max_tokens,
                top_p: options.top_p,
                num_ctx: options.context_window.map(|n| n.clamp(512, 32768)),
            }),
            tools: mapped_tools,
        })
    }
}

/// On Windows, stop spawned console child processes (ollama, winget, ...) from flashing
/// a black terminal window. No-op on other platforms.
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

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn show_reasoning_distinguishes_adjustable_fixed_and_unknown_models() {
        use ReasoningEffort::*;
        let detect = |json| {
            serde_json::from_str::<OllamaShowResponse>(json)
                .unwrap()
                .reasoning()
        };
        assert_eq!(
            detect(r#"{"thinking":{"values":["low","medium","high","xhigh"],"default":"medium"}}"#),
            Some((vec![Low, Medium, High], Some(Medium)))
        );
        assert_eq!(
            detect(r#"{"thinking":{"values":[true,false,true],"default":true}}"#),
            Some((vec![On, Off], Some(On)))
        );
        assert_eq!(
            detect(r#"{"thinking":{"values":[false]},"capabilities":["thinking"]}"#),
            Some((vec![], None))
        );
        assert_eq!(
            detect(r#"{"thinking":{"values":["high","max"]}}"#),
            Some((vec![], None))
        );
        assert_eq!(
            detect(r#"{"thinking":{"values":["low","high","off"],"default":"off"}}"#),
            Some((vec![Low, High], None))
        );
        assert_eq!(
            detect(r#"{"capabilities":["completion"],"details":{"family":"qwen3"}}"#),
            Some((vec![], None))
        );
        assert_eq!(
            detect(r#"{"capabilities":["thinking"],"template":"<think>"}"#),
            None
        );
        assert_eq!(
            detect(r#"{"capabilities":["thinking"],"details":{"family":"gptoss"}}"#),
            Some((vec![Low, Medium, High], Some(Medium)))
        );
        assert_eq!(
            detect(
                r#"{"capabilities":["thinking"],"details":{"family":"qwen3"},"template":"{{if $.IsThinkSet}}{{if $.Think}}/think{{else}}/no_think{{end}}{{end}}"}"#
            ),
            Some((vec![Off, On], Some(On)))
        );
    }

    #[test]
    fn chat_maps_reasoning_to_ollama_booleans_or_named_levels() {
        use serde_json::json;
        use ReasoningEffort::*;
        let provider = OllamaProvider::new(OllamaProviderConfig::default());
        let messages = [ChatMessage::text(MessageRole::User, "Hello")];
        let build = |model, effort| {
            let options = GenerationOptions {
                reasoning_effort: Some(effort),
                ..Default::default()
            };
            provider.build_chat_request(model, &messages, &options, None)
        };
        for (model, effort, expected) in [
            ("qwen3", Off, json!(false)),
            ("qwen3", On, json!(true)),
            ("gpt-oss", Low, json!("low")),
            ("gpt-oss", Medium, json!("medium")),
            ("gpt-oss", High, json!("high")),
        ] {
            let payload = serde_json::to_value(build(model, effort).unwrap()).unwrap();
            assert_eq!(payload["think"], expected);
        }
        for effort in [Xhigh, Minimal, Max] {
            assert!(matches!(
                build("gpt-oss", effort),
                Err(ProviderError::InvalidRequest { .. })
            ));
        }
    }

    #[test]
    fn json_mode_preserves_generation_options_messages_and_tools() {
        let provider = OllamaProvider::new(OllamaProviderConfig::default());
        let messages = vec![ChatMessage::text(MessageRole::User, "Return JSON.")];
        let options = GenerationOptions {
            temperature: Some(0.25),
            max_tokens: Some(512),
            top_p: Some(0.5),
            context_window: Some(8192),
            thinking: Some(false),
            json_mode: Some(true),
            ..Default::default()
        };
        let tools = vec![mlx_ollama_core::FunctionDef {
            name: "inspect_slide".into(),
            description: "Inspect one slide".into(),
            parameters: serde_json::json!({"type": "object"}),
        }];
        let body = provider
            .build_chat_request("local-model", &messages, &options, Some(tools))
            .unwrap();
        let payload = serde_json::to_value(body).unwrap();
        assert_eq!(payload["format"], "json");
        assert_eq!(payload["stream"], false);
        assert_eq!(payload["think"], false);
        assert_eq!(payload["messages"][0]["content"], "Return JSON.");
        assert_eq!(payload["tools"][0]["function"]["name"], "inspect_slide");
        assert_eq!(
            payload["options"],
            serde_json::json!({
                "temperature": 0.25,
                "num_predict": 512,
                "top_p": 0.5,
                "num_ctx": 8192
            })
        );
    }

    #[test]
    fn json_mode_is_omitted_unless_explicitly_enabled() {
        let provider = OllamaProvider::new(OllamaProviderConfig::default());
        let messages = vec![ChatMessage::text(MessageRole::User, "Hello")];
        for input in [
            serde_json::json!({}),
            serde_json::json!({"json_mode": false}),
        ] {
            let options: GenerationOptions = serde_json::from_value(input).unwrap();
            let body = provider
                .build_chat_request("local-model", &messages, &options, None)
                .unwrap();
            let payload = serde_json::to_value(body).unwrap();
            assert!(payload.get("format").is_none());
            assert!(payload.get("think").is_none());
            assert!(payload.get("tools").is_none());
            assert_eq!(payload["stream"], false);
            assert_eq!(payload["options"], serde_json::json!({}));
        }
    }

    #[tokio::test]
    async fn manual_endpoint_requires_compatible_version_and_keeps_auth_headers() {
        for version in ["0.16.2", "0.31.0", "0.30.7-rc1", "0.30.7"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut b = [0u8; 4096];
                let n = socket.read(&mut b).await.unwrap();
                let request = String::from_utf8_lossy(&b[..n]);
                assert!(request.starts_with("GET /api/version"));
                assert!(request
                    .to_ascii_lowercase()
                    .contains("authorization: bearer test-token"));
                let body = format!(r#"{{"version":"{version}"}}"#);
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            });
            let provider = OllamaProvider::new(OllamaProviderConfig {
                base_url: format!("http://{address}"),
                timeout: Duration::from_secs(2),
                startup_timeout: Duration::from_secs(2),
                auto_start: false,
                auto_install: false,
            });
            let runtime = RuntimeProviderConfig {
                base_url: Some(format!("http://{address}")),
                api_key: Some("test-token".into()),
                ..Default::default()
            };
            assert_eq!(
                provider.check_server_version(Some(&runtime)).await.is_ok(),
                version == "0.30.7"
            );
            server.await.unwrap();
        }
    }

    #[test]
    fn test_tool_serialization() {
        let tools = vec![OllamaTool {
            tool_type: "function".to_string(),
            function: OllamaFunction {
                name: "get_weather".to_string(),
                description: "Get the weather".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "location": { "type": "string" }
                    }
                }),
            },
        }];

        let json = serde_json::to_string(&tools).unwrap();
        assert!(json.contains("get_weather"));
        assert!(json.contains("Get the weather"));
        assert!(json.contains("location"));
    }

    #[test]
    fn test_tool_call_deserialization() {
        let response_json = r#"{
            "model": "llama3.1",
            "message": {
                "role": "assistant",
                "content": "",
                "tool_calls": [
                    {
                        "function": {
                            "name": "get_weather",
                            "arguments": {
                                "location": "San Francisco"
                            }
                        }
                    }
                ]
            },
            "done": true
        }"#;

        let payload: OllamaChatResponseBody = serde_json::from_str(response_json).unwrap();
        let message = payload.message.unwrap();
        let tool_calls = message.tool_calls.unwrap();

        assert_eq!(tool_calls.len(), 1);
        assert_eq!(tool_calls[0].function.name, "get_weather");
        assert_eq!(
            tool_calls[0].function.arguments["location"]
                .as_str()
                .unwrap(),
            "San Francisco"
        );
    }

    #[test]
    fn runtime_endpoint_override_uses_runtime_base_url() {
        let provider = OllamaProvider::new(OllamaProviderConfig::default());
        let runtime = RuntimeProviderConfig {
            base_url: Some("http://127.0.0.1:22445".to_string()),
            api_key: None,
            headers: Default::default(),
        };
        let endpoint = provider
            .endpoint_with_runtime("/api/chat", Some(&runtime))
            .unwrap();
        assert_eq!(endpoint, "http://127.0.0.1:22445/api/chat");
    }

    #[tokio::test]
    async fn delete_model_uses_ollama_delete_api_with_namespaced_id() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for index in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0_u8; 2048];
                loop {
                    let read = socket.read(&mut buffer).await.unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    let Some(headers_end) = request.windows(4).position(|part| part == b"\r\n\r\n")
                    else {
                        continue;
                    };
                    let headers = String::from_utf8_lossy(&request[..headers_end]);
                    let content_length = headers
                        .lines()
                        .find_map(|line| {
                            line.split_once(':').and_then(|(name, value)| {
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                        })
                        .unwrap_or(0);
                    if request.len() >= headers_end + 4 + content_length {
                        break;
                    }
                }
                requests.push(String::from_utf8_lossy(&request).to_string());
                let body = if index == 0 {
                    r#"{"version":"0.30.7"}"#
                } else {
                    "{}"
                };
                socket
                    .write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes())
                    .await
                    .unwrap();
            }
            requests
        });

        let provider = OllamaProvider::new(OllamaProviderConfig {
            base_url: format!("http://{address}"),
            timeout: Duration::from_secs(2),
            startup_timeout: Duration::from_secs(2),
            auto_start: false,
            auto_install: false,
        });

        provider
            .delete_model("dfebrero/Llama-3.2:latest")
            .await
            .unwrap();

        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET /api/version HTTP/1.1"));
        assert!(requests[1].starts_with("DELETE /api/delete HTTP/1.1"));
        assert!(requests[1].contains(r#"{"model":"dfebrero/Llama-3.2:latest"}"#));
    }
}
