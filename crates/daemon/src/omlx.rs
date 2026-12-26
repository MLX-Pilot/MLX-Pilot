//! Opt-in client for an already running oMLX server. The server owns models and drafting.
pub(crate) mod preview;

use super::{AppConfig, AppError, AppState, ChatStreamEvent};
use async_trait::async_trait;
use axum::{extract::State, Json};
use http_llm_provider::{HttpLlmProvider, HttpLlmProviderConfig};
use mlx_ollama_core::{
    ChatDeltaCallback, ChatRequest, ChatResponse, ChatToolsRequest, ModelDescriptor, ModelProvider,
    ProviderError, RuntimeProviderConfig,
};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

pub(super) fn default_endpoint() -> String {
    "http://127.0.0.1:8000/v1".into()
}

pub(super) fn qualified(model: &str) -> bool {
    let model = model.trim();
    model.starts_with("omlx::") || model.ends_with(" [oMLX]")
}

// Build the entire endpoint from an allowlist. A hostname must never trigger DNS.
fn endpoint(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let (host, port) = raw
        .strip_suffix('/')
        .unwrap_or(raw)
        .strip_prefix("http://")?
        .strip_suffix("/v1")?
        .rsplit_once(':')?;
    let ip = match host {
        "localhost" | "127.0.0.1" => "127.0.0.1",
        "[::1]" => "[::1]",
        _ => return None,
    };
    if !port.bytes().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let port = port.parse::<u16>().ok()?;
    (port != 0).then(|| format!("http://{ip}:{port}/v1"))
}

fn unavailable() -> ProviderError {
    ProviderError::Unavailable {
        details: "oMLX unavailable. Check the local server, address and OMLX_API_KEY.".into(),
    }
}

pub(super) struct Service {
    client: RwLock<Option<Arc<Client>>>,
    credential_origin: Option<String>,
}

impl Service {
    pub fn new(cfg: &AppConfig) -> Self {
        let credential_origin = endpoint(&cfg.omlx_base_url);
        let client = Self::configure(cfg, credential_origin.as_deref()).unwrap_or_else(|_| {
            tracing::warn!("Invalid oMLX configuration, provider disabled");
            None
        });
        Self {
            client: RwLock::new(client),
            credential_origin,
        }
    }

    fn configure(
        cfg: &AppConfig,
        credential_origin: Option<&str>,
    ) -> Result<Option<Arc<Client>>, ProviderError> {
        if !cfg.omlx_enabled {
            return Ok(None);
        }
        let url = endpoint(&cfg.omlx_base_url).ok_or_else(|| ProviderError::InvalidRequest {
            details: "oMLX requires http://127.0.0.1:PORT/v1 or http://[::1]:PORT/v1".into(),
        })?;
        // Never forward the process credential to a port chosen later over /config.
        let key = if credential_origin == Some(url.as_str()) {
            std::env::var("OMLX_API_KEY")
                .ok()
                .filter(|value| !value.trim().is_empty())
        } else {
            None
        };
        Client::new(url, key).map(|client| Some(Arc::new(client)))
    }

    pub fn save(&self, cfg: &mut AppConfig) -> Result<(), AppError> {
        let next = Self::configure(cfg, self.credential_origin.as_deref())?;
        if let Some(client) = &next {
            cfg.omlx_base_url.clone_from(&client.endpoint);
        }
        let mut current = self.client.write().map_err(|_| unavailable())?;
        cfg.save_settings()
            .map_err(|e| AppError::NotFound(format!("Falha ao salvar config: {e}")))?;
        *current = next;
        Ok(())
    }

    pub fn client(&self) -> Result<Arc<Client>, ProviderError> {
        self.client
            .read()
            .map_err(|_| unavailable())?
            .clone()
            .ok_or_else(|| ProviderError::Unavailable {
                details: "oMLX is disabled".into(),
            })
    }

    pub async fn catalog(&self) -> Vec<ModelDescriptor> {
        let Ok(client) = self.client() else {
            return vec![];
        };
        client.list_models().await.unwrap_or_default()
    }
}

pub(super) async fn status(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    let client = state.omlx.client().ok();
    let models = match &client {
        Some(c) => c.model_ids().await?,
        None => Vec::new(),
    };
    Ok(Json(
        serde_json::json!({"enabled":client.is_some(), "models":models}),
    ))
}

pub(super) struct Client {
    pub endpoint: String,
    http: HttpLlmProvider,
}

impl Client {
    fn new(endpoint: String, api_key: Option<String>) -> Result<Self, ProviderError> {
        let http = HttpLlmProvider::new_local(HttpLlmProviderConfig {
            provider_name: "omlx".into(),
            base_url: endpoint.clone(),
            api_key,
            timeout: Duration::from_secs(900),
            default_models: Vec::new(),
            ..Default::default()
        })
        .map_err(|_| unavailable())?;
        Ok(Self { endpoint, http })
    }

    pub async fn model_ids(&self) -> Result<Vec<String>, ProviderError> {
        tokio::time::timeout(Duration::from_millis(1500), self.fetch_models())
            .await
            .map_err(|_| unavailable())?
    }

    async fn fetch_models(&self) -> Result<Vec<String>, ProviderError> {
        #[derive(Deserialize)]
        struct Catalog {
            data: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            id: String,
            owned_by: Option<String>,
            #[serde(alias = "type")]
            model_type: Option<String>,
        }
        let mut response = self
            .http
            .openai_model_catalog()
            .await
            .map_err(|_| unavailable())?;
        if !response.status().is_success() {
            return Err(unavailable());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
            if bytes.len() + chunk.len() > 1024 * 1024 {
                return Err(unavailable());
            }
            bytes.extend_from_slice(&chunk);
        }
        let catalog: Catalog = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
        let mut seen = BTreeSet::new();
        Ok(catalog
            .data
            .into_iter()
            .filter(|entry| {
                entry.owned_by.as_deref() == Some("omlx")
                    && matches!(entry.model_type.as_deref(), Some("llm" | "vlm") | None)
            })
            .map(|entry| entry.id)
            .filter(|id| {
                id.trim() == id
                    && !id.is_empty()
                    && id.len() <= 512
                    && !id.contains("::")
                    && !id.chars().any(char::is_control)
                    && seen.insert(id.clone())
            })
            .collect())
    }

    async fn check_model(&self, id: &str) -> Result<(), ProviderError> {
        // oMLX may silently substitute its default model for an unknown alias.
        if self.model_ids().await?.iter().any(|item| item == id) {
            Ok(())
        } else {
            Err(ProviderError::ModelNotFound {
                model_id: format!("omlx::{id}"),
            })
        }
    }

    pub fn stream(self: Arc<Self>, request: ChatRequest) -> mpsc::Receiver<ChatStreamEvent> {
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            tokio::select! {
                _ = tx.closed() => {}
                outcome = self.forward(&tx, request) => {
                    if let Err(error) = outcome {
                        let _ = tx.send(ChatStreamEvent::error(error.to_string())).await;
                    }
                }
            }
        });
        rx
    }

    async fn forward(
        &self,
        tx: &mpsc::Sender<ChatStreamEvent>,
        request: ChatRequest,
    ) -> Result<(), ProviderError> {
        let started = Instant::now();
        if tx.send(ChatStreamEvent::status("waiting")).await.is_err() {
            return Ok(());
        }
        self.check_model(&request.model_id).await?;
        let request = ChatToolsRequest {
            model_id: request.model_id,
            messages: request.messages,
            options: request.options,
            tools: vec![],
            require_tool: false,
        };
        let mut incoming = self
            .http
            .openai_chat_stream(&request, Default::default())
            .await
            .map_err(|_| unavailable())?;
        crate::openai_stream::forward(&mut incoming, tx, started, false)
            .await
            .map_err(|_| unavailable())
    }
}

#[async_trait]
impl ModelProvider for Client {
    fn provider_id(&self) -> &'static str {
        "omlx"
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        Ok(self
            .model_ids()
            .await?
            .into_iter()
            .map(|id| ModelDescriptor {
                id: format!("omlx::{id}"),
                name: format!("{id} [oMLX]"),
                path: self.endpoint.clone(),
                provider: "omlx".into(),
                is_available: true,
                agent_tool_mode: Some("unknown".into()),
                agent_tool_reason: None,
                agent_recommended: false,
            })
            .collect())
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.check_model(&request.model_id).await?;
        self.http.chat(request).await.map_err(|_| unavailable())
    }

    async fn chat_with_tools(
        &self,
        request: ChatToolsRequest,
    ) -> Result<ChatResponse, ProviderError> {
        self.check_model(&request.model_id).await?;
        self.http
            .chat_with_tools(request)
            .await
            .map_err(|_| unavailable())
    }

    async fn chat_with_deltas(
        &self,
        request: ChatToolsRequest,
        _runtime: Option<RuntimeProviderConfig>,
        on_delta: ChatDeltaCallback<'_>,
    ) -> Result<ChatResponse, ProviderError> {
        self.check_model(&request.model_id).await?;
        self.http
            .chat_with_deltas(request, None, on_delta)
            .await
            .map_err(|_| unavailable())
    }
}

#[cfg(test)]
mod tests;
