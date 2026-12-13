//! Embedder implementation that uses the local LLM provider's embeddings endpoint.
//!
//! An explicit reindex activates semantic search. Until then the memory store uses FTS.

use mlx_agent_core::embeddings::Embedder;
use mlx_ollama_core::ModelDescriptor;
use ollama_provider::OllamaProvider;
use reqwest::Client;
use serde::Deserialize;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OnceCell;

pub struct ProviderEmbedder {
    client: Client,
    provider: Arc<OllamaProvider>,
    model: OnceCell<(String, usize)>,
}

#[derive(Debug, Deserialize)]
struct OllamaEmbedResponse {
    embedding: Vec<f32>,
}

impl ProviderEmbedder {
    pub fn new(provider: Arc<OllamaProvider>) -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
                .expect("Failed to build HTTP client"),
            provider,
            model: OnceCell::new(),
        }
    }

    pub async fn activate(&self, memory: &mlx_agent_core::MemoryStore) -> io::Result<()> {
        if !self.provider.runtime_status().await.provider_ready {
            return Err(io::Error::other(
                "Connect Ollama explicitly before reindexing memory",
            ));
        }
        self.model
            .get_or_try_init(|| async {
                let models = self.provider.cached_models().await;
                let model = embedding_model(&models)
                    .ok_or_else(|| io::Error::other("No installed Ollama embedding model"))?;
                let dim = self.request(model, "test").await?.len();
                memory
                    .bind_embedding_index(&format!("ollama::{model}"), dim)
                    .await?;
                Ok::<_, io::Error>((model.to_string(), dim))
            })
            .await?;
        Ok(())
    }

    async fn request(&self, model: &str, text: &str) -> io::Result<Vec<f32>> {
        self.provider
            .validate_server_version()
            .await
            .map_err(|e| io::Error::other(e.to_string()))?;
        let base = self.provider.config().base_url.trim_end_matches('/');
        let response = self
            .client
            .post(format!("{base}/api/embeddings"))
            .json(&serde_json::json!({"model": model, "prompt": text}))
            .send()
            .await
            .map_err(|e| io::Error::other(format!("Ollama embed request failed: {e}")))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(io::Error::other(format!(
                "Ollama embed returned HTTP {status}: {body}"
            )));
        }
        let result: OllamaEmbedResponse = response
            .json()
            .await
            .map_err(|e| io::Error::other(format!("Ollama embed parse error: {e}")))?;
        if result.embedding.is_empty() || result.embedding.iter().any(|v| !v.is_finite()) {
            return Err(io::Error::other("Invalid Ollama embedding"));
        }
        Ok(result.embedding)
    }
}

fn embedding_model(models: &[ModelDescriptor]) -> Option<&str> {
    [
        "nomic-embed-text",
        "mxbai-embed-large",
        "bge-m3",
        "all-minilm",
        "snowflake-arctic-embed",
    ]
    .into_iter()
    .find_map(|candidate| {
        models
            .iter()
            .map(|m| m.id.as_str())
            .find(|id| id.split(':').next() == Some(candidate))
    })
}

#[async_trait::async_trait]
impl Embedder for ProviderEmbedder {
    async fn embed(&self, texts: &[String]) -> io::Result<Vec<Vec<f32>>> {
        let (model, dim) = self
            .model
            .get()
            .ok_or_else(|| io::Error::other("Semantic memory is not active"))?;
        let mut results = Vec::with_capacity(texts.len());
        for text in texts {
            let embedding = self.request(model, text).await?;
            if embedding.len() != *dim {
                return Err(io::Error::other("Ollama embedding dimension changed"));
            }
            results.push(embedding);
        }
        Ok(results)
    }

    fn dim(&self) -> usize {
        self.model.get().map(|(_, dim)| *dim).unwrap_or_default()
    }

    fn is_ready(&self) -> bool {
        self.model.initialized()
    }

    fn name(&self) -> &str {
        if self.is_ready() {
            "ollama"
        } else {
            "none"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ollama_provider::OllamaProviderConfig;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[tokio::test]
    async fn constructing_an_embedder_never_contacts_ollama_or_picks_a_chat_model() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let provider = Arc::new(OllamaProvider::new(OllamaProviderConfig {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            ..Default::default()
        }));
        let embedder = ProviderEmbedder::new(provider.clone());
        assert!(!embedder.is_ready());
        assert_eq!(embedder.name(), "none");
        assert!(embedder.embed(&["hello".into()]).await.is_err());
        assert!(provider.cached_models().await.is_empty());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        let mut model = ModelDescriptor {
            id: "qwen3:0.6b".into(),
            provider: "ollama".into(),
            name: String::new(),
            path: String::new(),
            is_available: true,
            agent_tool_mode: None,
            agent_tool_reason: None,
            agent_recommended: false,
        };
        assert_eq!(embedding_model(std::slice::from_ref(&model)), None);
        model.id = "nomic-embed-text:latest".into();
        assert_eq!(
            embedding_model(std::slice::from_ref(&model)),
            Some(model.id.as_str())
        );
    }

    #[tokio::test]
    async fn ready_embedder_rejects_replacement_with_incompatible_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut bytes = [0u8; 4096];
            let count = stream.read(&mut bytes).await.unwrap();
            assert!(String::from_utf8_lossy(&bytes[..count]).starts_with("GET /api/version"));
            let body = r#"{"version":"0.16.2"}"#;
            stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        });
        let provider = Arc::new(OllamaProvider::new(OllamaProviderConfig {
            base_url: base_url.clone(),
            auto_install: false,
            auto_start: false,
            ..Default::default()
        }));
        let embedder = ProviderEmbedder::new(provider);
        embedder.model.set(("nomic-embed-text".into(), 3)).unwrap();
        let error = embedder.embed(&["hello".into()]).await.unwrap_err();
        assert!(error.to_string().contains("0.16.2"));
        assert!(error.to_string().contains("0.30.7"));
        server.await.unwrap();
    }
}
