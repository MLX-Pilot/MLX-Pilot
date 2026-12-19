use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub mod gguf;
#[cfg(windows)]
pub mod windows_job;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    /// Tool result message (contains the output of a tool call).
    Tool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ChatImage {
    pub mime: String,
    pub data: String,
}

impl std::fmt::Debug for ChatImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatImage")
            .field("mime", &self.mime)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: MessageRole,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_scope: Option<String>,
    #[serde(skip)]
    pub images: Vec<ChatImage>,
    /// Tool calls requested by the assistant (only set when role=Assistant).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCallRequest>,
    /// The tool_call_id this message is responding to (only set when role=Tool).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// Raciocínio separado do conteúdo, quando o modelo produz os dois.
    ///
    /// O Ollama devolve isso no campo `thinking` para modelos como a família Qwen3.
    /// Guardar separado importa por dois motivos: um turno com raciocínio e `content`
    /// vazio **não** é um turno vazio, e o raciocínio pode ser transmitido à UI sem
    /// virar a resposta final do usuário.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

impl ChatMessage {
    /// Create a simple text message (no tool calls).
    pub fn text(role: MessageRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            tool_calls: Vec::new(),
            attachments: Vec::new(),
            attachment_scope: None,
            images: Vec::new(),
            tool_call_id: None,
            reasoning: None,
        }
    }

    /// Create a tool result message.
    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::Tool,
            content: content.into(),
            tool_calls: Vec::new(),
            attachments: Vec::new(),
            attachment_scope: None,
            images: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
            reasoning: None,
        }
    }

    /// Se o turno não produziu conteúdo nem raciocínio nem chamada de ferramenta.
    ///
    /// Um turno só de raciocínio **não** conta como vazio: o modelo produziu trabalho,
    /// só não o escreveu como resposta.
    pub fn is_blank(&self) -> bool {
        self.content.trim().is_empty()
            && self.images.is_empty()
            && self.attachments.is_empty()
            && self.tool_calls.is_empty()
            && self
                .reasoning
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
    }

    pub fn openai_content(&self) -> serde_json::Value {
        use serde_json::json;
        if self.images.is_empty() {
            return json!(self.content);
        }
        let mut parts = Vec::with_capacity(self.images.len() + 1);
        if !self.content.is_empty() {
            parts.push(json!({"type": "text", "text": self.content}));
        }
        parts.extend(self.images.iter().map(|image| {
            json!({
                "type": "image_url",
                "image_url": {"url": format!("data:{};base64,{}", image.mime, image.data)}
            })
        }));
        json!(parts)
    }

    /// Se o turno raciocinou mas não escreveu resposta nem chamou ferramenta.
    pub fn is_reasoning_only(&self) -> bool {
        self.content.trim().is_empty()
            && self.tool_calls.is_empty()
            && self
                .reasoning
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
    }
}

// ── Tool-calling types ─────────────────────────────────────────────

/// A tool call requested by the LLM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallRequest {
    /// Unique ID for this call (used to correlate with ToolResult).
    pub id: String,
    /// Name of the tool/function to invoke.
    pub name: String,
    /// JSON-encoded arguments.
    pub arguments: String,
}

/// Function definition for LLM tool-calling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// A chat request that includes tool definitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatToolsRequest {
    pub model_id: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub tools: Vec<FunctionDef>,
    /// Internal, per-inference constraint. Never accept it from a client payload.
    #[serde(skip)]
    pub require_tool: bool,
    #[serde(default)]
    pub options: GenerationOptions,
}

/// Runtime overrides used by remote providers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuntimeProviderConfig {
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

// ── Generation options ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Off,
    On,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl ReasoningEffort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GenerationOptions {
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stop: Vec<String>,
    #[serde(default)]
    pub airllm_enabled: Option<bool>,
    #[serde(default)]
    pub context_window: Option<u32>,
    #[serde(default)]
    pub thinking: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Request constrained JSON output from providers that support JSON mode.
    #[serde(default)]
    pub json_mode: Option<bool>,
}

impl GenerationOptions {
    /// Template parameters shared by llama.cpp and mlx_lm.generate.
    pub fn chat_template_kwargs(&self) -> Option<serde_json::Value> {
        use serde_json::json;
        Some(match self.reasoning_effort {
            Some(ReasoningEffort::Off) => json!({"enable_thinking": false}),
            Some(ReasoningEffort::On) => json!({"enable_thinking": true}),
            Some(level) => json!({"enable_thinking": true, "reasoning_effort": level}),
            None => json!({"enable_thinking": self.thinking?}),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model_id: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub options: GenerationOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub total_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub model_id: String,
    pub provider: String,
    pub message: ChatMessage,
    pub usage: TokenUsage,
    pub latency_ms: u64,
    pub raw_output: Option<String>,
}

impl ChatResponse {
    pub fn timings(&self) -> InferenceTiming {
        let mut timing = InferenceTiming::default();
        if let Some(payload) = self
            .raw_output
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
        {
            timing.record_native(&payload);
            timing.record_elapsed(
                reported_completion_tokens(&payload),
                self.latency_ms as f64 / 1_000.0,
            );
        }
        timing
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InferenceTiming {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_tps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_to_first_token_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_to_first_answer_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_load_duration_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefill_duration_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decode_duration_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_to_end_tps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_prompt_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepted_draft_tokens: Option<u64>,
}

impl InferenceTiming {
    pub fn record_native(&mut self, payload: &serde_json::Value) {
        let ms = |path| {
            payload
                .pointer(path)
                .and_then(serde_json::Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0)
        };
        let native_rate = |path| ms(path).and_then(positive_rate);
        let count = |path| payload.pointer(path).and_then(serde_json::Value::as_u64);
        let ns_to_ms = |path| count(path).map(|n| n as f64 / 1_000_000.0);
        let ollama_rate = |tokens, duration| {
            positive_rate(count(tokens)? as f64 * 1_000_000_000.0 / count(duration)? as f64)
        };
        self.time_to_first_token_ms = ms("/time_to_first_token_ms").or(self.time_to_first_token_ms);
        self.time_to_first_answer_ms =
            ms("/time_to_first_answer_ms").or(self.time_to_first_answer_ms);
        self.prefill_duration_ms = ms("/timings/prompt_ms")
            .or_else(|| ns_to_ms("/prompt_eval_duration"))
            .or(self.prefill_duration_ms);
        self.decode_duration_ms = ms("/timings/predicted_ms")
            .or_else(|| ns_to_ms("/eval_duration"))
            .or(self.decode_duration_ms);
        self.prompt_tps = native_rate("/timings/prompt_per_second")
            .or_else(|| ollama_rate("/prompt_eval_count", "/prompt_eval_duration"))
            .or(self.prompt_tps);
        self.generation_tps = native_rate("/timings/predicted_per_second")
            .or_else(|| ollama_rate("/eval_count", "/eval_duration"))
            .or(self.generation_tps);
        self.reasoning_tokens =
            count("/usage/completion_tokens_details/reasoning_tokens").or(self.reasoning_tokens);
        self.model_load_duration_ms = ns_to_ms("/load_duration").or(self.model_load_duration_ms);
        self.cached_prompt_tokens = count("/timings/cache_n")
            .or_else(|| count("/usage/prompt_tokens_details/cached_tokens"))
            .or(self.cached_prompt_tokens);
        self.draft_tokens = count("/timings/draft_n").or(self.draft_tokens);
        self.accepted_draft_tokens =
            count("/timings/draft_n_accepted").or(self.accepted_draft_tokens);
    }

    pub fn record_elapsed(&mut self, completion_tokens: Option<usize>, seconds: f64) {
        self.end_to_end_tps = completion_tokens.and_then(|n| positive_rate(n as f64 / seconds));
    }
}

fn positive_rate(rate: f64) -> Option<f32> {
    let rate = rate as f32;
    (rate.is_finite() && rate > 0.0).then_some(rate)
}

pub fn reported_completion_tokens(payload: &serde_json::Value) -> Option<usize> {
    payload
        .pointer("/usage/completion_tokens")
        .or_else(|| payload.get("eval_count"))
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| value.try_into().ok())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub path: String,
    pub is_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_tool_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_tool_reason: Option<String>,
    #[serde(default)]
    pub agent_recommended: bool,
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("invalid request: {details}")]
    InvalidRequest { details: String },
    #[error("model not found: {model_id}")]
    ModelNotFound { model_id: String },
    #[error("i/o error in {context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
    #[error("provider command failed ({command}): {stderr}")]
    CommandFailed { command: String, stderr: String },
    #[error("provider timed out after {seconds}s")]
    Timeout { seconds: u64 },
    #[error("provider unavailable: {details}")]
    Unavailable { details: String },
}

pub enum ChatDelta {
    Text(String),
    Reasoning(String),
}

pub type ChatDeltaCallback<'a> = &'a (dyn Fn(ChatDelta) + Send + Sync);

// async-trait adds #[must_use] to generated future-returning methods.
// Newer Clippy considers that redundant; scope the allowance to this trait.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError>;
    async fn list_models_with_runtime(
        &self,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<Vec<ModelDescriptor>, ProviderError> {
        let _ = runtime;
        self.list_models().await
    }
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError>;
    async fn chat_with_runtime(
        &self,
        request: ChatRequest,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<ChatResponse, ProviderError> {
        let _ = runtime;
        self.chat(request).await
    }

    /// Chat with tool-calling support.
    ///
    /// Default implementation returns `Unavailable`. Providers that support
    /// tool-calling (e.g. Ollama with function calling) should override this.
    async fn chat_with_tools(
        &self,
        request: ChatToolsRequest,
    ) -> Result<ChatResponse, ProviderError> {
        let _ = request;
        Err(ProviderError::Unavailable {
            details: format!(
                "provider '{}' does not support tool-calling",
                self.provider_id()
            ),
        })
    }

    async fn chat_with_deltas(
        &self,
        request: ChatToolsRequest,
        runtime: Option<RuntimeProviderConfig>,
        _on_delta: ChatDeltaCallback<'_>,
    ) -> Result<ChatResponse, ProviderError> {
        if request.tools.is_empty() {
            self.chat_with_runtime(
                ChatRequest {
                    model_id: request.model_id,
                    messages: request.messages,
                    options: request.options,
                },
                runtime,
            )
            .await
        } else {
            self.chat_with_tools_with_runtime(request, runtime).await
        }
    }

    /// Chat with tool-calling support and runtime overrides.
    async fn chat_with_tools_with_runtime(
        &self,
        request: ChatToolsRequest,
        runtime: Option<RuntimeProviderConfig>,
    ) -> Result<ChatResponse, ProviderError> {
        let _ = runtime;
        self.chat_with_tools(request).await
    }
}

#[cfg(test)]
mod chat_message_tests {
    use super::*;

    #[test]
    fn reasoning_only_turn_is_not_blank() {
        // Regressao: um turno em que o modelo so raciocinou chegava ao agente como
        // conteudo vazio, e o usuario recebia "" como resposta.
        let message = ChatMessage {
            role: MessageRole::Assistant,
            content: String::new(),
            tool_calls: Vec::new(),
            attachments: Vec::new(),
            attachment_scope: None,
            images: Vec::new(),
            tool_call_id: None,
            reasoning: Some("O usuario quer a soma de 17 e 25.".to_string()),
        };

        assert!(!message.is_blank(), "raciocinio e trabalho, nao vazio");
        assert!(message.is_reasoning_only());
    }

    #[test]
    fn truly_empty_turn_is_blank() {
        let message = ChatMessage::text(MessageRole::Assistant, "   ");
        assert!(message.is_blank());
        assert!(!message.is_reasoning_only());
    }

    #[test]
    fn turn_with_content_is_neither_blank_nor_reasoning_only() {
        let mut message = ChatMessage::text(MessageRole::Assistant, "42");
        message.reasoning = Some("pensei bastante".to_string());
        assert!(!message.is_blank());
        assert!(!message.is_reasoning_only());
    }

    #[test]
    fn whitespace_reasoning_does_not_count() {
        let mut message = ChatMessage::text(MessageRole::Assistant, "");
        message.reasoning = Some("   \n ".to_string());
        assert!(message.is_blank());
        assert!(!message.is_reasoning_only());
    }

    #[test]
    fn reasoning_is_omitted_from_the_wire_when_absent() {
        let message = ChatMessage::text(MessageRole::User, "oi");
        let json = serde_json::to_string(&message).unwrap();
        assert!(!json.contains("reasoning"), "json: {json}");
    }
}
